use std::sync::Arc;

use anyrender::{
    AntiAliasing, BoxShadowKind, Filter, Glyph, MaskMode, NonUniformRoundedRect, NormalizedCoord,
    PaintRef, PaintScene, RenderContext,
};
use peniko::{
    BlendMode, Color, Compose, Fill, FontData, StyleRef,
    kurbo::{self, Affine, PathEl, Point, Rect, Shape, Stroke, StrokeOpts, Vec2},
};

use skrifa::{FontRef, GlyphId, MetadataProvider, instance::{LocationRef, Size}};

use crate::{
    display_list::{Batch, DisplayList, GlyphRun, Mesh, Op},
    geometry::{Convex, Triangle, blurred_box, bounds, contains, contours, overlaps, tessellate},
    paint::Brush,
};

const TOLERANCE: f64 = 0.1;
/// How many earlier operations to look through for one to merge with.
const MERGE_DISTANCE: usize = 512;

/// Receives paint commands from Blitz.
///
/// Boxes, borders, shadows and images become triangles that are already clipped and have layer
/// opacity in their colors, so they merge into a few big meshes. Only text needs Godot to clip.
#[derive(Default)]
pub struct SceneBuilder {
    list: DisplayList,
    layers: Vec<Layer>,
}

struct Layer {
    /// `None` if nothing inside is visible.
    clip: Option<Convex>,
    /// Includes the opacity of the layers around it.
    alpha: f32,
}

impl SceneBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn finish(self) -> DisplayList {
        self.list
    }

    fn alpha(&self) -> f32 {
        self.layers.last().map_or(1.0, |l| l.alpha)
    }

    fn hidden(&self) -> bool {
        self.layers.iter().any(|l| l.clip.is_none()) || self.alpha() <= 0.0
    }

    fn push(&mut self, transform: Affine, clip: &impl Shape, alpha: f32, visible: bool) {
        let outlines = contours(clip.path_elements(TOLERANCE), transform);
        // Godot cannot clip by a free-form shape: use its bounding box.
        let clip = match <[Vec<Point>; 1]>::try_from(outlines) {
            Ok([outline]) => Convex::new(outline.clone()).or_else(|| Convex::from_rect(bounds(outline))),
            Err(outlines) if outlines.is_empty() => None,
            Err(outlines) => Convex::from_rect(bounds(outlines.into_iter().flatten())),
        };
        self.layers.push(Layer { clip: clip.filter(|_| visible), alpha: self.alpha() * alpha });
    }

    fn clips(&self) -> impl Iterator<Item = &Convex> {
        self.layers.iter().filter_map(|l| l.clip.as_ref())
    }

    /// Clipping the shape before its edge is softened keeps the cut antialiased too.
    fn fill_convex(&mut self, mut shape: Convex, brush: Brush) {
        for clip in self.clips() {
            if !clip.contains_rect(shape.bounds) {
                match clip.intersect(&shape) {
                    Some(rest) => shape = rest,
                    None => return,
                }
            }
        }
        self.add_mesh(brush.shade(&shape.filled()));
    }

    fn fill_triangles(&mut self, mut triangles: Vec<Triangle>, brush: Brush) {
        for clip in self.clips() {
            if !clip.contains_rect(bounds(triangles.iter().flatten().map(|v| v.pos))) {
                triangles = clip.clip(triangles);
            }
        }
        self.add_mesh(brush.shade(&triangles));
    }

    /// Joins an earlier mesh if nothing painted since then overlaps the new one.
    fn add_mesh(&mut self, mesh: Mesh) {
        if mesh.positions.is_empty() {
            return;
        }
        let mut seen = 0;
        'search: for batch in self.list.batches.iter_mut().rev() {
            let fits = batch.clip.is_none_or(|c| contains(c, mesh.bounds));
            for op in batch.ops.iter_mut().rev() {
                if let Op::Mesh(m) = op
                    && fits
                    && m.same_texture(&mesh)
                {
                    m.append(mesh);
                    return;
                }
                seen += 1;
                if overlaps(op.bounds(), mesh.bounds) || seen > MERGE_DISTANCE {
                    break 'search;
                }
            }
        }
        match self.list.batches.last_mut() {
            Some(b) if b.clip.is_none_or(|c| contains(c, mesh.bounds)) => b.ops.push(Op::Mesh(mesh)),
            _ => self.list.batches.push(Batch { clip: None, ops: vec![Op::Mesh(mesh)] }),
        }
    }

    fn add_glyphs(&mut self, run: GlyphRun, clip: Option<Rect>) {
        for batch in self.list.batches.iter_mut().rev() {
            if batch.clip == clip {
                batch.ops.push(Op::Glyphs(run));
                return;
            }
            if batch.ops.iter().any(|op| overlaps(op.bounds(), run.bounds)) {
                break;
            }
        }
        self.list.batches.push(Batch { clip, ops: vec![Op::Glyphs(run)] });
    }
}

/// The box that a line of text takes up: from its first letter to the end of its last one.
fn text_bounds(font: &FontData, size: f32, glyphs: &[Glyph]) -> Rect {
    let metrics = FontRef::from_index(font.data.data(), font.index).map(|f| f.glyph_metrics(Size::new(size), LocationRef::default()));
    let width = |g: &Glyph| metrics.as_ref().ok().and_then(|m| m.advance_width(GlyphId::new(g.id))).unwrap_or(size);
    let points = glyphs.iter().flat_map(|g| [(g.x, g.y), (g.x + width(g), g.y)]);
    let r = bounds(points.map(|(x, y)| Point::new(x.into(), y.into())));
    let size = f64::from(size);
    Rect::new(r.x0, r.y0 - size * 0.95, r.x1, r.y1 + size * 0.3)
}

impl Op {
    fn bounds(&self) -> Rect {
        match self {
            Op::Mesh(m) => m.bounds,
            Op::Glyphs(g) => g.bounds,
        }
    }
}

impl Mesh {
    fn same_texture(&self, other: &Mesh) -> bool {
        match (&self.texture, &other.texture) {
            (None, None) => true,
            (Some(a), Some(b)) => a.repeat == b.repeat && a.image.data.id() == b.image.data.id(),
            _ => false,
        }
    }

    fn append(&mut self, other: Mesh) {
        self.positions.extend(other.positions);
        self.colors.extend(other.colors);
        self.uvs.extend(other.uvs);
        self.bounds = self.bounds.union(other.bounds);
    }
}

impl RenderContext for SceneBuilder {}

impl PaintScene for SceneBuilder {
    fn reset(&mut self) {
        *self = Self::default();
    }

    fn push_layer(
        &mut self,
        _fill: Fill,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        clip: &impl Shape,
        _filter: Option<Arc<Filter>>,
        _backdrop_filter: Option<Arc<Filter>>,
    ) {
        // Such a layer is a mask for what is under it, like text in `background-clip: text`.
        let is_mask = blend.into().compose == Compose::DestIn;
        self.push(transform, clip, alpha, !is_mask);
    }

    fn push_clip_layer(&mut self, _fill: Fill, transform: Affine, clip: &impl Shape) {
        self.push(transform, clip, 1.0, true);
    }

    fn push_mask_layer(&mut self, _fill: Fill, _mode: MaskMode, transform: Affine, clip: &impl Shape) {
        self.push(transform, clip, 1.0, false);
    }

    fn pop_layer(&mut self) {
        self.layers.pop();
    }

    fn stroke<'a>(
        &mut self,
        style: &Stroke,
        transform: Affine,
        brush: impl Into<PaintRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
        _anti_aliasing: AntiAliasing,
    ) {
        if self.hidden() {
            return;
        }
        let Some(brush) = Brush::new(brush.into(), transform * brush_transform.unwrap_or_default()) else { return };
        let brush = brush.with_alpha(self.alpha());
        let path: Vec<PathEl> = shape.path_elements(TOLERANCE).collect();
        let outlines = contours(path.iter().copied(), transform);
        let closed = path.last() == Some(&PathEl::ClosePath) && style.dash_pattern.is_empty();
        let triangles = match Some(&outlines).filter(|o| closed && o.len() == 1).and_then(|o| Convex::new(o[0].clone())) {
            Some(convex) => convex.outlined(style.width * transform.determinant().abs().sqrt()),
            None => {
                let outline = kurbo::stroke(path, style, &StrokeOpts::default(), TOLERANCE);
                tessellate(&contours(outline, transform), Fill::NonZero)
            }
        };
        self.fill_triangles(triangles, brush);
    }

    fn fill<'a>(
        &mut self,
        style: Fill,
        transform: Affine,
        brush: impl Into<PaintRef<'a>>,
        brush_transform: Option<Affine>,
        shape: &impl Shape,
        _anti_aliasing: AntiAliasing,
    ) {
        if self.hidden() {
            return;
        }
        let Some(brush) = Brush::new(brush.into(), transform * brush_transform.unwrap_or_default()) else { return };
        let brush = brush.with_alpha(self.alpha());
        let outlines = contours(shape.path_elements(TOLERANCE), transform);
        match Some(&outlines).filter(|o| o.len() == 1).and_then(|o| Convex::new(o[0].clone())) {
            Some(convex) => self.fill_convex(convex, brush),
            None => self.fill_triangles(tessellate(&outlines, style), brush),
        }
    }

    fn draw_glyphs<'a, 's: 'a>(
        &'s mut self,
        font: &'a FontData,
        font_size: f32,
        _hint: bool,
        _normalized_coords: &'a [NormalizedCoord],
        embolden: Vec2,
        _style: impl Into<StyleRef<'a>>,
        brush: impl Into<PaintRef<'a>>,
        brush_alpha: f32,
        transform: Affine,
        glyph_transform: Option<Affine>,
        glyphs: impl Iterator<Item = Glyph> + Clone,
        _anti_aliasing: AntiAliasing,
    ) {
        if self.hidden() {
            return;
        }
        let Some(brush) = Brush::new(brush.into(), transform) else { return };
        let glyphs: Vec<Glyph> = glyphs.collect();
        let bounds = transform.transform_rect_bbox(text_bounds(font, font_size, &glyphs));
        let mut clip: Option<Rect> = None;
        for layer in self.clips() {
            if !overlaps(layer.bounds, bounds) {
                return;
            }
            // Blitz rounds boxes to whole pixels, so text can stick out a little.
            if !contains(layer.bounds.inflate(1.0, 1.0), bounds) {
                clip = Some(clip.map_or(layer.bounds, |c| c.intersect(layer.bounds)));
            }
        }
        if glyphs.is_empty() || clip.is_some_and(|c| !overlaps(c, bounds)) {
            return;
        }
        let color = brush.with_alpha(brush_alpha * self.alpha()).flat_color();
        let embolden = embolden.x as f32;
        let run = GlyphRun { font: font.clone(), size: font_size, embolden, glyph_transform, transform, color, glyphs, bounds };
        self.add_glyphs(run, clip);
    }

    fn draw_box_shadow(
        &mut self,
        transform: Affine,
        box_shape: &NonUniformRoundedRect,
        offset: Vec2,
        spread: f64,
        std_dev: f64,
        color: Color,
        kind: BoxShadowKind,
    ) {
        if self.hidden() {
            return;
        }
        let inset = kind == BoxShadowKind::Inset;
        let mut shadow = box_shape.spread(if inset { -spread } else { spread });
        shadow.rect = shadow.rect + offset;
        let mut triangles = blurred_box(&shadow, std_dev, inset, transform);
        let outlines = contours(box_shape.path_elements(TOLERANCE), transform);
        if let Some(shape) = outlines.into_iter().next().and_then(Convex::new) {
            triangles = match kind {
                BoxShadowKind::Outset => shape.cut_out(triangles),
                BoxShadowKind::OutsetUnclipped => triangles,
                BoxShadowKind::Inset => shape.clip(triangles),
            };
        }
        self.fill_triangles(triangles, Brush::Solid(color.components).with_alpha(self.alpha()));
    }
}

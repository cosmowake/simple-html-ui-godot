use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::Arc,
};

use anyrender::{
    AntiAliasing, BoxShadowKind, Filter, Glyph, MaskMode, NonUniformRoundedRect, NormalizedCoord,
    PaintRef, PaintScene, RenderContext, filters::FilterEffect,
};
use peniko::{
    BlendMode, Color, Compose, Fill, FontData, ImageData, StyleRef,
    kurbo::{self, Affine, PathEl, Point, Rect, Shape, Stroke, StrokeOpts, Vec2},
};

use skrifa::{FontRef, GlyphId, MetadataProvider, instance::{LocationRef, Size}};

use crate::{
    display_list::{Batch, DisplayList, GlyphRun, Mesh, MeshOp, Op, Texture},
    geometry::{Convex, Triangle, blurred_box, bounds, contains, contours, overlaps, tessellate},
    paint::{Brush, Rgba},
    raster::{axes, location, picture, text_outlines},
};

const TOLERANCE: f64 = 0.1;
/// How many earlier operations to look through for one to merge with.
const MERGE_DISTANCE: usize = 512;

/// Receives paint commands from Blitz.
///
/// Boxes, borders, shadows and images become triangles that are already clipped and have layer
/// opacity in their colors, so they merge into a few big meshes. Only text needs Godot to clip.
///
/// Keep one builder for the life of a page: it remembers the shapes of the last frame.
#[derive(Default)]
pub struct SceneBuilder {
    list: DisplayList,
    layers: Vec<Layer>,
    cache: HashMap<u64, Remembered>,
}

struct Remembered {
    mesh: Rc<Mesh>,
    used: bool,
}

struct Layer {
    /// Stands for this clip and the ones around it.
    key: u64,
    /// `None` if nothing inside is visible.
    clip: Option<Convex>,
    /// Includes the opacity of the layers around it.
    alpha: f32,
    /// How much to blur text, as a standard deviation in pixels.
    blur: f64,
}

impl SceneBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// The finished frame.
    pub fn take(&mut self) -> DisplayList {
        self.layers.clear();
        self.cache.retain(|_, m| std::mem::take(&mut m.used));
        std::mem::take(&mut self.list)
    }

    pub fn cached_shapes(&self) -> usize {
        self.cache.len()
    }

    /// Starts a key. Whatever else decides how the shape looks must be hashed too.
    fn start_key(&self, kind: u8, path: &[PathEl], transform: Affine) -> DefaultHasher {
        let mut h = DefaultHasher::new();
        kind.hash(&mut h);
        self.layers.last().map(|l| l.key).hash(&mut h);
        hash_path(&mut h, path);
        hash_floats(&mut h, &transform.as_coeffs());
        h
    }

    fn add_shape(&mut self, key: u64, shape: impl FnOnce(&Self) -> Mesh) {
        let mesh = match self.cache.get_mut(&key) {
            Some(m) => {
                m.used = true;
                m.mesh.clone()
            }
            None => {
                let mesh = Rc::new(shape(self));
                self.cache.insert(key, Remembered { mesh: mesh.clone(), used: true });
                mesh
            }
        };
        self.add_mesh(key, mesh);
    }

    fn alpha(&self) -> f32 {
        self.layers.last().map_or(1.0, |l| l.alpha)
    }

    fn blur(&self) -> f64 {
        self.layers.last().map_or(0.0, |l| l.blur)
    }

    fn hidden(&self) -> bool {
        self.layers.iter().any(|l| l.clip.is_none()) || self.alpha() <= 0.0
    }

    fn push(&mut self, transform: Affine, clip: &impl Shape, alpha: f32, visible: bool, blur: f64) {
        let path: Vec<PathEl> = clip.path_elements(TOLERANCE).collect();
        let key = self.start_key(0, &path, transform).finish();
        let outlines = contours(path, transform);
        // Godot cannot clip by a free-form shape: use its bounding box.
        let clip = match <[Vec<Point>; 1]>::try_from(outlines) {
            Ok([outline]) => Convex::new(outline.clone()).or_else(|| Convex::from_rect(bounds(outline))),
            Err(outlines) if outlines.is_empty() => None,
            Err(outlines) => Convex::from_rect(bounds(outlines.into_iter().flatten())),
        };
        self.layers.push(Layer { key, clip: clip.filter(|_| visible), alpha: self.alpha() * alpha, blur: self.blur().max(blur) });
    }

    fn clips(&self) -> impl Iterator<Item = &Convex> {
        self.layers.iter().filter_map(|l| l.clip.as_ref())
    }

    /// Clipping the shape before its edge is softened keeps the cut antialiased too.
    fn fill_convex(&self, mut shape: Convex) -> Vec<Triangle> {
        for clip in self.clips() {
            if !clip.contains_rect(shape.bounds) {
                match clip.intersect(&shape) {
                    Some(rest) => shape = rest,
                    None => return vec![],
                }
            }
        }
        shape.filled()
    }

    fn clip_triangles(&self, mut triangles: Vec<Triangle>) -> Vec<Triangle> {
        for clip in self.clips() {
            if !clip.contains_rect(bounds(triangles.iter().flatten().map(|v| v.pos))) {
                triangles = clip.clip(triangles);
            }
        }
        triangles
    }

    /// Joins an earlier mesh if nothing painted since then overlaps the new one.
    fn add_mesh(&mut self, key: u64, mesh: Rc<Mesh>) {
        if mesh.positions.is_empty() {
            return;
        }
        let mut seen = 0;
        'search: for batch in self.list.batches.iter_mut().rev() {
            let fits = batch.clip.is_none_or(|c| contains(c, mesh.bounds));
            for op in batch.ops.iter_mut().rev() {
                if let Op::Mesh(m) = op
                    && fits
                    && same_texture(&m.texture, &mesh.texture)
                {
                    m.bounds = m.bounds.union(mesh.bounds);
                    m.parts.push(mesh);
                    m.key = hash_all(&(m.key, key));
                    return;
                }
                seen += 1;
                if overlaps(op.bounds(), mesh.bounds) || seen > MERGE_DISTANCE {
                    break 'search;
                }
            }
        }
        let bounds = mesh.bounds;
        let texture = mesh.texture.clone();
        let op = Op::Mesh(MeshOp { texture, parts: vec![mesh], bounds, key });
        match self.list.batches.last_mut() {
            Some(b) if b.clip.is_none_or(|c| contains(c, bounds)) => b.ops.push(op),
            _ => self.list.batches.push(Batch { clip: None, ops: vec![op] }),
        }
    }

    /// False if there is no picture.
    fn add_text_picture(&mut self, key: u64, color: Rgba, picture: impl FnOnce() -> Option<(ImageData, Rect)>) -> bool {
        if self.cache.contains_key(&key) {
            self.add_shape(key, |_| unreachable!());
            return true;
        }
        let Some((image, area)) = picture() else { return false };
        let Some(shape) = Convex::from_rect(area) else { return false };
        let to_uv = Affine::scale_non_uniform(1.0 / area.width(), 1.0 / area.height()) * Affine::translate(-area.origin().to_vec2());
        let brush = Brush::Image { texture: Texture { image, repeat: false, smooth: true }, to_uv, tint: color };
        self.add_shape(key, |this| brush.shade(&this.clip_triangles(shape.filled())));
        true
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
fn text_bounds(font: &FontData, size: f32, coords: &[NormalizedCoord], glyphs: &[Glyph]) -> Rect {
    let location = location(coords);
    let font = FontRef::from_index(font.data.data(), font.index);
    let metrics = font.map(|f| f.glyph_metrics(Size::new(size), LocationRef::new(&location)));
    let width = |g: &Glyph| metrics.as_ref().ok().and_then(|m| m.advance_width(GlyphId::new(g.id))).unwrap_or(size);
    let points = glyphs.iter().flat_map(|g| [(g.x, g.y), (g.x + width(g), g.y)]);
    let r = bounds(points.map(|(x, y)| Point::new(x.into(), y.into())));
    let size = f64::from(size);
    Rect::new(r.x0, r.y0 - size * 0.95, r.x1, r.y1 + size * 0.3)
}

fn hash_all(x: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

pub(crate) fn hash_floats(h: &mut impl Hasher, floats: &[f64]) {
    floats.iter().for_each(|f| f.to_bits().hash(h));
}

fn hash_path(h: &mut impl Hasher, path: &[PathEl]) {
    path.len().hash(h);
    for el in path {
        std::mem::discriminant(el).hash(h);
        let mut point = |p: Point| hash_floats(h, &[p.x, p.y]);
        match *el {
            PathEl::MoveTo(a) | PathEl::LineTo(a) => point(a),
            PathEl::QuadTo(a, b) => [a, b].into_iter().for_each(point),
            PathEl::CurveTo(a, b, c) => [a, b, c].into_iter().for_each(point),
            PathEl::ClosePath => {}
        }
    }
}

fn same_texture(a: &Option<Texture>, b: &Option<Texture>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.repeat == b.repeat && a.smooth == b.smooth && a.image.data.id() == b.image.data.id(),
        _ => false,
    }
}

impl RenderContext for SceneBuilder {}

impl PaintScene for SceneBuilder {
    fn reset(&mut self) {
        self.take();
    }

    fn push_layer(
        &mut self,
        _fill: Fill,
        blend: impl Into<BlendMode>,
        alpha: f32,
        transform: Affine,
        clip: &impl Shape,
        filter: Option<Arc<Filter>>,
        _backdrop_filter: Option<Arc<Filter>>,
    ) {
        // Such a layer is a mask for what is under it, like text in `background-clip: text`.
        let is_mask = blend.into().compose == Compose::DestIn;
        // Other filters are not supported, and this one only blurs text: `text-shadow` needs it.
        let blur = match filter.as_ref().map(|f| f.nodes()) {
            Some([node]) => match &node.effect {
                FilterEffect::GaussianBlur(b) => f64::from(b.std_deviation_x) * transform.determinant().abs().sqrt(),
                _ => 0.0,
            },
            _ => 0.0,
        };
        self.push(transform, clip, alpha, !is_mask, blur);
    }

    fn push_clip_layer(&mut self, _fill: Fill, transform: Affine, clip: &impl Shape) {
        self.push(transform, clip, 1.0, true, 0.0);
    }

    fn push_mask_layer(&mut self, _fill: Fill, _mode: MaskMode, transform: Affine, clip: &impl Shape) {
        self.push(transform, clip, 1.0, false, 0.0);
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
        let mut key = self.start_key(1, &path, transform);
        brush.hash(&mut key);
        hash_floats(&mut key, &[style.width, style.miter_limit, style.dash_offset]);
        hash_floats(&mut key, &style.dash_pattern);
        (style.join as u8, style.start_cap as u8, style.end_cap as u8).hash(&mut key);
        self.add_shape(key.finish(), |this| {
            let outlines = contours(path.iter().copied(), transform);
            let closed = path.last() == Some(&PathEl::ClosePath) && style.dash_pattern.is_empty();
            let triangles = match Some(&outlines).filter(|o| closed && o.len() == 1).and_then(|o| Convex::new(o[0].clone())) {
                Some(convex) => convex.outlined(style.width * transform.determinant().abs().sqrt()),
                None => {
                    let outline = kurbo::stroke(path, style, &StrokeOpts::default(), TOLERANCE);
                    tessellate(&contours(outline, transform), Fill::NonZero)
                }
            };
            brush.shade(&this.clip_triangles(triangles))
        });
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
        let path: Vec<PathEl> = shape.path_elements(TOLERANCE).collect();
        let mut key = self.start_key(2, &path, transform);
        brush.hash(&mut key);
        (style as u8).hash(&mut key);
        self.add_shape(key.finish(), |this| {
            let outlines = contours(path, transform);
            let triangles = match Some(&outlines).filter(|o| o.len() == 1).and_then(|o| Convex::new(o[0].clone())) {
                Some(convex) => this.fill_convex(convex),
                None => this.clip_triangles(tessellate(&outlines, style)),
            };
            brush.shade(&triangles)
        });
    }

    fn draw_glyphs<'a, 's: 'a>(
        &'s mut self,
        font: &'a FontData,
        font_size: f32,
        _hint: bool,
        normalized_coords: &'a [NormalizedCoord],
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
        let bounds = transform.transform_rect_bbox(text_bounds(font, font_size, normalized_coords, &glyphs));
        let blur = self.blur();
        let [a, b, c, d, ..] = transform.as_coeffs();
        // Such text becomes a picture.
        let mut special = blur > 0.0 || b.abs() > 1e-4 || c.abs() > 1e-4 || (a - d).abs() > 1e-4 || a <= 0.0;
        let mut clip: Option<Rect> = None;
        for layer in self.clips() {
            if !overlaps(layer.bounds, bounds.inflate(blur * 3.0, blur * 3.0)) {
                return;
            }
            // Blitz rounds boxes to whole pixels, so text can stick out a little.
            special |= !layer.is_rect() && !layer.contains_rect(bounds.inflate(-1.0, -1.0));
            if !contains(layer.bounds.inflate(1.0, 1.0), bounds) {
                clip = Some(clip.map_or(layer.bounds, |c| c.intersect(layer.bounds)));
            }
        }
        if glyphs.is_empty() || (!special && clip.is_some_and(|c| !overlaps(c, bounds))) {
            return;
        }
        let color = brush.with_alpha(brush_alpha * self.alpha()).flat_color();
        let embolden = embolden.x as f32;
        let mut key = DefaultHasher::new();
        (font.data.id(), font.index, font_size.to_bits(), embolden.to_bits(), color.map(f32::to_bits)).hash(&mut key);
        hash_floats(&mut key, &transform.as_coeffs());
        glyph_transform.map(|t| t.as_coeffs().map(f64::to_bits)).hash(&mut key);
        glyphs.iter().for_each(|g| (g.id, g.x.to_bits(), g.y.to_bits()).hash(&mut key));
        normalized_coords.hash(&mut key);
        let key = key.finish();
        if special {
            let mut picture_key = self.start_key(4, &[], transform);
            (key, blur.to_bits()).hash(&mut picture_key);
            let drawn = self.add_text_picture(picture_key.finish(), color, || {
                let outlines = text_outlines(font, font_size, normalized_coords, transform, glyph_transform, &glyphs);
                if outlines.is_empty() { None } else { picture(&outlines, blur) }
            });
            if drawn {
                return;
            }
        }
        let run = GlyphRun { font: font.clone(), size: font_size, embolden, axes: axes(font, normalized_coords), glyph_transform, transform, color, glyphs, bounds, key };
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
        let brush = Brush::Solid(color.components).with_alpha(self.alpha());
        let path: Vec<PathEl> = box_shape.path_elements(TOLERANCE).collect();
        let mut key = self.start_key(3, &path, transform);
        brush.hash(&mut key);
        hash_floats(&mut key, &[offset.x, offset.y, spread, std_dev]);
        (kind as u8).hash(&mut key);
        self.add_shape(key.finish(), |this| {
            let inset = kind == BoxShadowKind::Inset;
            let mut shadow = box_shape.spread(if inset { -spread } else { spread });
            shadow.rect = shadow.rect + offset;
            let mut triangles = blurred_box(&shadow, std_dev, inset, transform);
            if let Some(shape) = contours(path, transform).into_iter().next().and_then(Convex::new) {
                triangles = match kind {
                    BoxShadowKind::Outset => shape.cut_out(triangles),
                    BoxShadowKind::OutsetUnclipped => triangles,
                    BoxShadowKind::Inset => shape.clip(triangles),
                };
            }
            brush.shade(&this.clip_triangles(triangles))
        });
    }
}

//! Checks what ends up on screen: each test paints something, then samples pixels of the result.

use std::sync::{Arc, LazyLock};

use anyrender::{AntiAliasing, BoxShadowKind, Filter, Glyph, MaskMode, NonUniformRoundedRect, PaintRef, PaintScene, filters::FilterEffect};
use hudml_core::{SceneBuilder, display_list::{DisplayList, Mesh, Op}};
use peniko::{
    BlendMode, Blob, Color, Extend, Fill, FontData, Gradient, ImageAlphaType, ImageBrush, ImageData, ImageFormat, ImageQuality,
    kurbo::{Affine, BezPath, Rect, RoundedRect, Shape, Stroke, Vec2},
};
use skrifa::{FontRef, MetadataProvider};

const RED: Color = Color::from_rgb8(255, 0, 0);
const BLUE: Color = Color::from_rgb8(0, 0, 255);
const NOTHING: [f32; 4] = [0.0; 4];

// ---- helpers: a tiny software rasterizer for meshes ----

fn meshes(list: &DisplayList) -> impl Iterator<Item = Mesh> {
    list.batches.iter().flat_map(|b| &b.ops).filter_map(|op| match op { Op::Mesh(m) => Some(m.merge()), _ => None })
}

/// Colors (or UVs, via `attr`) of every triangle covering the center of pixel (x, y), back to front.
fn hits<const N: usize>(mesh: &Mesh, attr: &[[f32; N]], x: u32, y: u32) -> Vec<[f32; N]> {
    // Slightly off center, so that no sample lies exactly on an edge shared by two triangles.
    let (px, py) = (x as f32 + 0.5113, y as f32 + 0.5071);
    let mut out = vec![];
    for (p, a) in mesh.positions.chunks(3).zip(attr.chunks(3)) {
        let edge = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if area.abs() < 1e-6 { continue }
        let w = [edge(p[1], p[2]) / area, edge(p[2], p[0]) / area, edge(p[0], p[1]) / area];
        if w.iter().all(|w| *w >= 0.0) {
            out.push(std::array::from_fn(|i| (0..3).map(|v| w[v] * a[v][i]).sum()));
        }
    }
    out
}

fn pixel(list: &DisplayList, x: u32, y: u32) -> [f32; 4] {
    let mut dst = [0.0f32; 4]; // premultiplied
    for m in meshes(list) {
        let uvs = hits(&m, &m.uvs, x, y);
        for (i, mut c) in hits(&m, &m.colors, x, y).into_iter().enumerate() {
            if let Some(t) = &m.texture {
                let at = |uv: f32, size: u32| ((uv * size as f32) as u32).min(size - 1);
                let px = (at(uvs[i][1], t.image.height) * t.image.width + at(uvs[i][0], t.image.width)) as usize * 4;
                (0..4).for_each(|k| c[k] *= f32::from(t.image.data.data()[px + k]) / 255.0);
            }
            for i in 0..3 { dst[i] = c[i] * c[3] + dst[i] * (1.0 - c[3]) }
            dst[3] = c[3] + dst[3] * (1.0 - c[3]);
        }
    }
    if dst[3] < 0.02 { return NOTHING }
    [dst[0] / dst[3], dst[1] / dst[3], dst[2] / dst[3], dst[3]]
}

#[track_caller]
fn assert_pixel(list: &DisplayList, x: u32, y: u32, want: [f32; 4]) {
    let got = pixel(list, x, y);
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.06), "pixel ({x}, {y}) is {got:.2?}, want {want:?}");
}

fn rgba(c: Color, alpha: f32) -> [f32; 4] {
    let [r, g, b, a] = c.components;
    [r, g, b, a * alpha]
}

fn paint(f: impl FnOnce(&mut SceneBuilder)) -> DisplayList {
    let mut s = SceneBuilder::new();
    f(&mut s);
    s.take()
}

fn fill<'a>(s: &mut SceneBuilder, shape: &impl Shape, brush: impl Into<PaintRef<'a>>) {
    s.fill(Fill::NonZero, Affine::IDENTITY, brush, None, shape, AntiAliasing::Enabled);
}

fn text(s: &mut SceneBuilder, x: f32, y: f32) {
    static FONT: LazyLock<FontData> = LazyLock::new(|| FontData::new(Blob::new(Arc::new(vec![0u8])), 0));
    s.draw_glyphs(&FONT, 10.0, false, &[], Vec2::ZERO, Fill::NonZero, RED, 1.0, Affine::IDENTITY, None, [Glyph { id: 1, x, y }].into_iter(), AntiAliasing::Enabled);
}

fn clip(s: &mut SceneBuilder, shape: &impl Shape) {
    s.push_clip_layer(Fill::NonZero, Affine::IDENTITY, shape);
}

// ---- fills ----

#[test]
fn aligned_rect_is_crisp() {
    let l = paint(|s| fill(s, &Rect::new(10., 10., 20., 20.), RED));
    assert_pixel(&l, 10, 10, rgba(RED, 1.0));
    assert_pixel(&l, 19, 19, rgba(RED, 1.0));
    assert_pixel(&l, 9, 10, NOTHING);
    assert_pixel(&l, 20, 19, NOTHING);
}

#[test]
fn half_covered_pixel_is_half_transparent() {
    let l = paint(|s| fill(s, &Rect::new(10.5, 10., 20., 20.), RED));
    assert_pixel(&l, 10, 15, rgba(RED, 0.5));
}

#[test]
fn rounded_rect_has_no_corners() {
    let l = paint(|s| fill(s, &RoundedRect::new(0., 0., 40., 40., 12.), RED));
    assert_pixel(&l, 0, 0, NOTHING);
    assert_pixel(&l, 39, 39, NOTHING);
    assert_pixel(&l, 20, 0, rgba(RED, 1.0));
    assert_pixel(&l, 20, 20, rgba(RED, 1.0));
}

#[test]
fn transform_moves_the_shape() {
    let l = paint(|s| s.fill(Fill::NonZero, Affine::translate((100., 0.)) * Affine::scale(2.0), RED, None, &Rect::new(0., 0., 10., 10.), AntiAliasing::Enabled));
    assert_pixel(&l, 119, 19, rgba(RED, 1.0));
    assert_pixel(&l, 99, 10, NOTHING);
}

#[test]
fn even_odd_path_keeps_its_hole() {
    let mut path = Rect::new(0., 0., 30., 30.).to_path(0.1);
    path.extend(Rect::new(10., 10., 20., 20.).to_path(0.1));
    let l = paint(|s| s.fill(Fill::EvenOdd, Affine::IDENTITY, RED, None, &path, AntiAliasing::Enabled));
    assert_pixel(&l, 5, 5, rgba(RED, 1.0));
    assert_pixel(&l, 15, 15, NOTHING);
}

#[test]
fn concave_path_is_filled_exactly() {
    let path = BezPath::from_svg("M0 0 L30 0 L30 10 L10 10 L10 30 L0 30 Z").unwrap();
    let l = paint(|s| fill(s, &path, RED));
    assert_pixel(&l, 5, 25, rgba(RED, 1.0));
    assert_pixel(&l, 20, 20, NOTHING);
}

#[test]
fn one_pixel_border_is_crisp() {
    let l = paint(|s| s.stroke(&Stroke::new(1.0), Affine::IDENTITY, RED, None, &RoundedRect::new(0.5, 0.5, 39.5, 39.5, 8.), AntiAliasing::Enabled));
    assert_pixel(&l, 20, 0, rgba(RED, 1.0));
    assert_pixel(&l, 20, 1, NOTHING);
    assert_pixel(&l, 20, 20, NOTHING);
    assert_pixel(&l, 0, 0, NOTHING);
}

// ---- layers ----

#[test]
fn layer_opacity_ends_with_the_layer() {
    let r = Rect::new(0., 0., 10., 10.);
    let l = paint(|s| {
        s.push_layer(Fill::NonZero, BlendMode::default(), 0.5, Affine::IDENTITY, &Rect::new(0., 0., 100., 100.), None, None);
        fill(s, &r, RED);
        s.pop_layer();
        fill(s, &(r + Vec2::new(20., 0.)), RED);
    });
    assert_pixel(&l, 5, 5, rgba(RED, 0.5));
    assert_pixel(&l, 25, 5, rgba(RED, 1.0));
}

#[test]
fn clip_cuts_fills_until_popped() {
    let l = paint(|s| {
        clip(s, &Rect::new(0., 0., 10., 10.));
        fill(s, &Rect::new(0., 0., 30., 10.), RED);
        s.pop_layer();
        fill(s, &Rect::new(0., 20., 30., 30.), RED);
    });
    assert_pixel(&l, 9, 5, rgba(RED, 1.0));
    assert_pixel(&l, 10, 5, NOTHING);
    assert_pixel(&l, 25, 25, rgba(RED, 1.0));
}

#[test]
fn nested_clips_intersect() {
    let l = paint(|s| {
        clip(s, &Rect::new(0., 0., 20., 20.));
        clip(s, &Rect::new(10., 0., 40., 20.));
        fill(s, &Rect::new(0., 0., 40., 20.), RED);
    });
    assert_pixel(&l, 5, 5, NOTHING);
    assert_pixel(&l, 15, 5, rgba(RED, 1.0));
    assert_pixel(&l, 25, 5, NOTHING);
}

/// A progress bar: a square fill inside a rounded box with `overflow: hidden`.
#[test]
fn rounded_clip_rounds_its_content() {
    let l = paint(|s| {
        clip(s, &RoundedRect::new(0., 0., 100., 20., 10.));
        fill(s, &Rect::new(0., 0., 50., 20.), RED);
    });
    assert_pixel(&l, 0, 0, NOTHING);
    assert_pixel(&l, 25, 0, rgba(RED, 1.0));
    assert_pixel(&l, 49, 19, rgba(RED, 1.0));
    assert_pixel(&l, 50, 10, NOTHING);
}

#[test]
fn mask_content_is_not_painted() {
    let r = Rect::new(0., 0., 10., 10.);
    let l = paint(|s| {
        fill(s, &r, RED);
        s.push_mask_layer(Fill::NonZero, MaskMode::Alpha, Affine::IDENTITY, &r);
        fill(s, &r, BLUE);
        s.pop_layer();
    });
    assert_pixel(&l, 5, 5, rgba(RED, 1.0));
}

// ---- text ----

#[test]
fn text_inside_a_clip_needs_no_hardware_clip() {
    let l = paint(|s| { clip(s, &Rect::new(0., 0., 100., 100.)); text(s, 50., 50.) });
    assert_eq!(l.batches.len(), 1);
    assert_eq!(l.batches[0].clip, None);
}

#[test]
fn text_crossing_a_clip_gets_a_hardware_clip() {
    let r = Rect::new(0., 0., 52., 100.);
    let l = paint(|s| { clip(s, &r); text(s, 50., 50.) });
    assert_eq!(l.batches.len(), 1);
    assert_eq!(l.batches[0].clip, Some(r));
}

#[test]
fn text_outside_a_clip_is_dropped() {
    let l = paint(|s| { clip(s, &Rect::new(0., 0., 10., 10.)); text(s, 500., 500.) });
    assert!(l.batches.is_empty());
}

// ---- merging ----

#[test]
fn separate_boxes_with_text_share_one_mesh() {
    let l = paint(|s| for i in 0..40 {
        let x = i as f64 * 50.;
        fill(s, &Rect::new(x, 0., x + 40., 40.), RED);
        text(s, x as f32 + 10., 20.);
    });
    assert_eq!(meshes(&l).count(), 1);
    assert_pixel(&l, 39 * 50 + 5, 5, rgba(RED, 1.0));
}

#[test]
fn box_over_text_stays_above_it() {
    let l = paint(|s| {
        fill(s, &Rect::new(0., 0., 40., 40.), RED);
        text(s, 10., 20.);
        fill(s, &Rect::new(0., 0., 40., 40.), BLUE);
    });
    let order: Vec<_> = l.batches.iter().flat_map(|b| &b.ops).map(|o| matches!(o, Op::Glyphs(_))).collect();
    assert_eq!(order, [false, true, false]);
}

#[test]
fn unclipped_box_does_not_inherit_the_clip_of_earlier_text() {
    let l = paint(|s| {
        clip(s, &Rect::new(0., 0., 12., 100.));
        text(s, 10., 50.);
        s.pop_layer();
        fill(s, &Rect::new(0., 0., 200., 100.), RED);
    });
    assert_eq!(l.batches.iter().map(|b| b.clip.is_some()).collect::<Vec<_>>(), [true, false]);
}

// ---- gradients and images ----

#[test]
fn gradient_hits_every_stop() {
    let g = Gradient::new_linear((0., 0.), (100., 0.)).with_stops([(0.0, RED), (0.5, BLUE), (1.0, RED)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 100., 10.), &g));
    assert_pixel(&l, 0, 5, rgba(RED, 1.0));
    assert_pixel(&l, 50, 5, rgba(BLUE, 1.0));
    assert_pixel(&l, 25, 5, [0.5, 0.0, 0.5, 1.0]);
    assert_pixel(&l, 99, 5, rgba(RED, 1.0));
}

#[test]
fn gradient_to_transparent_keeps_its_color() {
    let g = Gradient::new_linear((0., 0.), (100., 0.)).with_stops([(0.0, RED), (1.0, Color::TRANSPARENT)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 100., 10.), &g));
    assert_pixel(&l, 50, 5, rgba(RED, 0.5));
}

#[test]
fn repeating_gradient_repeats() {
    let g = Gradient::new_linear((0., 0.), (10., 0.)).with_extend(Extend::Repeat)
        .with_stops([(0.0, RED), (0.5, RED), (0.5, BLUE), (1.0, BLUE)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 40., 10.), &g));
    assert_pixel(&l, 2, 5, rgba(RED, 1.0));
    assert_pixel(&l, 7, 5, rgba(BLUE, 1.0));
    assert_pixel(&l, 32, 5, rgba(RED, 1.0));
    assert_pixel(&l, 37, 5, rgba(BLUE, 1.0));
}

#[test]
fn image_is_stretched_by_the_transform() {
    let image = ImageData { data: Blob::new(Arc::new(vec![255u8; 16])), format: ImageFormat::Rgba8, alpha_type: ImageAlphaType::Alpha, width: 2, height: 2 };
    let brush = ImageBrush::new(image);
    let l = paint(|s| s.fill(Fill::NonZero, Affine::translate((10., 0.)) * Affine::scale(20.), brush.as_ref(), None, &Rect::new(0., 0., 2., 2.), AntiAliasing::Enabled));
    let m = meshes(&l).next().expect("a mesh");
    assert!(m.texture.is_some());
    let [u, v] = hits(&m, &m.uvs, 10, 39)[0];
    assert!(u < 0.03 && v > 0.97, "uv at the bottom left is {u}, {v}");
}

// ---- shadows ----

fn shadow(kind: BoxShadowKind) -> DisplayList {
    let b = NonUniformRoundedRect::from(Rect::new(100., 100., 200., 200.));
    paint(|s| s.draw_box_shadow(Affine::IDENTITY, &b, Vec2::ZERO, 0.0, 10.0, RED, kind))
}

#[test]
fn outer_shadow_fades_outside_and_skips_the_box() {
    let l = shadow(BoxShadowKind::Outset);
    assert_pixel(&l, 150, 150, NOTHING);
    assert_pixel(&l, 101, 150, NOTHING);
    assert_pixel(&l, 99, 150, rgba(RED, 0.48));
    assert_pixel(&l, 90, 150, rgba(RED, 0.17));
    assert_pixel(&l, 60, 150, NOTHING);
}

#[test]
fn inner_shadow_fades_inside_and_stays_in_the_box() {
    let l = shadow(BoxShadowKind::Inset);
    assert_pixel(&l, 99, 150, NOTHING);
    assert_pixel(&l, 100, 150, rgba(RED, 0.48));
    assert_pixel(&l, 110, 150, rgba(RED, 0.15));
    assert_pixel(&l, 150, 150, NOTHING);
}

#[test]
fn shadow_is_clipped() {
    let b = NonUniformRoundedRect::from(Rect::new(100., 100., 200., 200.));
    let l = paint(|s| {
        clip(s, &Rect::new(0., 0., 300., 150.));
        s.draw_box_shadow(Affine::IDENTITY, &b, Vec2::ZERO, 0.0, 10.0, RED, BoxShadowKind::Outset);
    });
    assert_pixel(&l, 99, 140, rgba(RED, 0.48));
    assert_pixel(&l, 99, 160, NOTHING);
}

/// Labels are usually exactly as wide as their box.
#[test]
fn text_that_fits_its_box_needs_no_hardware_clip() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/addons/hudml/fonts/NotoSans-Regular.ttf");
    let font = FontData::new(Blob::new(Arc::new(std::fs::read(path).unwrap())), 0);
    // Blitz rounds boxes to whole pixels: up to one missing pixel is not a reason to clip.
    const ONE: u32 = 20; // the digit 1, 5.72 px wide at 10 px
    let draw = |right: f64| paint(|s| {
        clip(s, &Rect::new(50., 0., right, 100.));
        s.draw_glyphs(&font, 10.0, false, &[], Vec2::ZERO, Fill::NonZero, RED, 1.0, Affine::IDENTITY, None, [Glyph { id: ONE, x: 50., y: 50. }].into_iter(), AntiAliasing::Enabled);
    });
    assert_eq!(draw(55.0).batches[0].clip, None);
    assert!(draw(53.0).batches[0].clip.is_some());
}

// ---- cost ----

fn area(t: &[[f32; 2]]) -> f32 {
    ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0])).abs() / 2.0
}

#[test]
fn thin_border_has_no_invisible_triangles() {
    let l = paint(|s| s.stroke(&Stroke::new(1.0), Affine::IDENTITY, RED, None, &RoundedRect::new(0.5, 0.5, 39.5, 39.5, 8.), AntiAliasing::Enabled));
    let m = meshes(&l).next().unwrap();
    let empty = m.positions.chunks(3).filter(|t| area(t) < 1e-6).count();
    assert_eq!(empty, 0, "of {} triangles", m.positions.len() / 3);
}

/// A slot in an inventory at 2x: there are many of these on a page.
#[test]
fn small_rounded_box_is_cheap() {
    let l = paint(|s| fill(s, &RoundedRect::new(0., 0., 80., 80., 12.), RED));
    let n = meshes(&l).next().unwrap().positions.len() / 3;
    assert!(n <= 75, "{n} triangles");
}

// ---- drawing the next frame ----

fn keys(l: &DisplayList) -> Vec<u64> {
    l.batches.iter().flat_map(|b| &b.ops).map(Op::key).collect()
}

fn hud(s: &mut SceneBuilder, bar: f64, label: f32) {
    fill(s, &RoundedRect::new(0., 0., 300., 100., 10.), BLUE);
    fill(s, &Rect::new(10., 10., bar, 30.), RED);
    text(s, label, 80.);
}

#[test]
fn unchanged_page_keeps_its_keys() {
    let mut s = SceneBuilder::new();
    hud(&mut s, 100., 20.);
    let first = s.take();
    hud(&mut s, 100., 20.);
    assert_eq!(keys(&first), keys(&s.take()));
}

#[test]
fn changed_text_keeps_the_key_of_the_boxes() {
    let mut s = SceneBuilder::new();
    hud(&mut s, 100., 20.);
    let a = keys(&s.take());
    hud(&mut s, 100., 25.);
    let b = keys(&s.take());
    assert_eq!(a[0], b[0]);
    assert_ne!(a[1], b[1]);
}

#[test]
fn changed_box_changes_the_key_of_the_mesh_it_is_in() {
    let mut s = SceneBuilder::new();
    hud(&mut s, 100., 20.);
    let a = keys(&s.take());
    hud(&mut s, 150., 20.);
    let b = keys(&s.take());
    assert_ne!(a[0], b[0]);
    assert_eq!(a[1], b[1]);
}

#[test]
fn unchanged_shape_is_not_computed_again() {
    let mut s = SceneBuilder::new();
    hud(&mut s, 100., 20.);
    let a = s.take();
    hud(&mut s, 150., 20.);
    let b = s.take();
    let parts = |l: &DisplayList| match &l.batches[0].ops[0] { Op::Mesh(m) => m.parts.clone(), _ => panic!() };
    assert!(std::rc::Rc::ptr_eq(&parts(&a)[0], &parts(&b)[0]), "the panel did not change");
    assert!(!std::rc::Rc::ptr_eq(&parts(&a)[1], &parts(&b)[1]), "the bar did");
}

#[test]
fn shapes_that_are_gone_are_forgotten() {
    let mut s = SceneBuilder::new();
    for i in 0..100 {
        hud(&mut s, 50. + f64::from(i), 20.);
        s.take();
    }
    assert!(s.cached_shapes() <= 2, "{}", s.cached_shapes());
}

/// Each variation differs from the first in one thing only. A builder that remembers earlier
/// frames must paint exactly what a new one does.
#[test]
fn remembered_shapes_never_replace_different_ones() {
    type Frame = Box<dyn Fn(&mut SceneBuilder)>;
    let frame = |at: f64, radius: f64, color: Color, alpha: f32, clip_to: f64, outline: f64| -> Frame {
        Box::new(move |s| {
            s.push_layer(Fill::NonZero, BlendMode::default(), alpha, Affine::IDENTITY, &Rect::new(0., 0., clip_to, 100.), None, None);
            s.fill(Fill::NonZero, Affine::translate((at, 0.)), color, None, &RoundedRect::new(0., 0., 60., 60., radius), AntiAliasing::Enabled);
            s.stroke(&Stroke::new(outline), Affine::translate((at, 0.)), BLUE, None, &RoundedRect::new(5., 5., 55., 55., radius), AntiAliasing::Enabled);
            s.draw_box_shadow(Affine::translate((at, 0.)), &Rect::new(0., 0., 60., 60.).into(), Vec2::new(outline, 0.), 0.0, 4.0, color, BoxShadowKind::Outset);
            s.pop_layer();
        })
    };
    let gradient = |end: f64, last: Color, rule: Fill| -> Frame {
        Box::new(move |s| {
            let g = Gradient::new_linear((0., 0.), (end, 0.)).with_stops([(0.0, RED), (1.0, last)]);
            let mut path = Rect::new(0., 0., 60., 60.).to_path(0.1);
            path.extend(Rect::new(20., 20., 40., 40.).to_path(0.1));
            s.fill(rule, Affine::IDENTITY, &g, None, &path, AntiAliasing::Enabled);
        })
    };
    let frames = [
        frame(0., 8., RED, 1.0, 100., 2.),
        frame(5., 8., RED, 1.0, 100., 2.),
        frame(0., 20., RED, 1.0, 100., 2.),
        frame(0., 8., Color::from_rgb8(0, 200, 0), 1.0, 100., 2.),
        frame(0., 8., RED, 0.5, 100., 2.),
        frame(0., 8., RED, 1.0, 30., 2.),
        frame(0., 8., RED, 1.0, 100., 6.),
        gradient(60., BLUE, Fill::NonZero),
        gradient(30., BLUE, Fill::NonZero),
        gradient(60., RED, Fill::NonZero),
        gradient(60., BLUE, Fill::EvenOdd),
    ];
    let mut warm = SceneBuilder::new();
    // Two frames at a time, so that everything from the previous one is still remembered.
    for (i, a) in frames.iter().enumerate() {
        for (k, b) in frames.iter().enumerate() {
            a(&mut warm);
            warm.take();
            b(&mut warm);
            let (got, want) = (warm.take(), paint(|s| b(s)));
            for y in (0..70).step_by(3) {
                for x in (0..80).step_by(3) {
                    assert_eq!(pixel(&got, x, y), pixel(&want, x, y), "frame {k} after {i}, pixel ({x}, {y})");
                }
            }
        }
    }
}

// ---- smooth edges of free-form shapes ----

const NOTCH: &str = "M0 0 L40 40 L80 0 L80 60 L0 60 Z";

#[test]
fn slanted_edge_of_a_concave_path_is_smooth() {
    let l = paint(|s| fill(s, &BezPath::from_svg(NOTCH).unwrap(), RED));
    assert_pixel(&l, 10, 10, rgba(RED, 0.5));
    assert_pixel(&l, 20, 50, rgba(RED, 1.0));
    assert_pixel(&l, 40, 20, NOTHING);
}

#[test]
fn edge_of_a_hole_is_smooth() {
    let mut path = Rect::new(0., 0., 60., 60.).to_path(0.1);
    path.extend(BezPath::from_svg("M30 10 L50 30 L30 50 L10 30 Z").unwrap());
    let l = paint(|s| s.fill(Fill::EvenOdd, Affine::IDENTITY, RED, None, &path, AntiAliasing::Enabled));
    assert_pixel(&l, 30, 30, NOTHING);
    assert_pixel(&l, 5, 5, rgba(RED, 1.0));
    let edge = pixel(&l, 20, 19)[3];
    assert!((0.2..0.8).contains(&edge), "{edge}");
}

#[test]
fn smooth_edge_does_not_darken_a_see_through_shape() {
    let l = paint(|s| fill(s, &BezPath::from_svg(NOTCH).unwrap(), RED.with_alpha(0.5)));
    for y in 0..60 {
        for x in 0..80 {
            let a = pixel(&l, x, y)[3];
            assert!(a < 0.53, "pixel ({x}, {y}) has alpha {a}");
        }
    }
}

#[test]
fn straight_edges_of_a_concave_path_stay_crisp() {
    let l = paint(|s| fill(s, &BezPath::from_svg("M0 0 L30 0 L30 10 L10 10 L10 30 L0 30 Z").unwrap(), RED));
    assert_pixel(&l, 9, 20, rgba(RED, 1.0));
    assert_pixel(&l, 10, 20, NOTHING);
    assert_pixel(&l, 20, 9, rgba(RED, 1.0));
}

// ---- radial and conic gradients ----

#[test]
fn radial_gradient_goes_from_the_center_out() {
    let g = Gradient::new_radial((50., 50.), 40.).with_stops([(0.0, RED), (1.0, BLUE)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 100., 100.), &g));
    assert_pixel(&l, 50, 50, rgba(RED, 1.0));
    assert_pixel(&l, 70, 50, [0.5, 0.0, 0.5, 1.0]);
    assert_pixel(&l, 50, 30, [0.5, 0.0, 0.5, 1.0]);
    assert_pixel(&l, 2, 2, rgba(BLUE, 1.0));
}

#[test]
fn conic_gradient_goes_clockwise() {
    let g = Gradient::new_sweep((50., 50.), 0.0, std::f32::consts::TAU).with_stops([(0.0, RED), (1.0, BLUE)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 100., 100.), &g));
    assert_pixel(&l, 95, 52, rgba(RED, 1.0));
    assert_pixel(&l, 50, 95, [0.75, 0.0, 0.25, 1.0]);
    assert_pixel(&l, 5, 50, [0.5, 0.0, 0.5, 1.0]);
    assert_pixel(&l, 95, 47, rgba(BLUE, 1.0));
}

#[test]
fn radial_gradient_to_transparent_keeps_its_color() {
    let g = Gradient::new_radial((50., 50.), 50.).with_stops([(0.0, RED), (1.0, Color::TRANSPARENT)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 100., 100.), &g));
    assert_pixel(&l, 75, 50, rgba(RED, 0.5));
}

#[test]
fn repeating_radial_gradient_repeats() {
    let g = Gradient::new_radial((50., 50.), 10.).with_extend(Extend::Repeat)
        .with_stops([(0.0, RED), (0.5, RED), (0.5, BLUE), (1.0, BLUE)]);
    let l = paint(|s| fill(s, &Rect::new(0., 0., 100., 100.), &g));
    assert_pixel(&l, 72, 50, rgba(RED, 1.0));
    assert_pixel(&l, 77, 50, rgba(BLUE, 1.0));
}

#[test]
fn radial_gradient_follows_its_brush_transform() {
    let g = Gradient::new_radial((0., 0.), 1.).with_stops([(0.0, RED), (1.0, BLUE)]);
    let at = Affine::translate((50., 50.)) * Affine::scale_non_uniform(40., 20.);
    let l = paint(|s| s.fill(Fill::NonZero, Affine::IDENTITY, &g, Some(at), &Rect::new(0., 0., 100., 100.), AntiAliasing::Enabled));
    assert_pixel(&l, 50, 50, rgba(RED, 1.0));
    assert_pixel(&l, 70, 50, [0.5, 0.0, 0.5, 1.0]);
    assert_pixel(&l, 50, 60, [0.5, 0.0, 0.5, 1.0]);
}

// ---- soft cuts ----

#[test]
fn shadow_is_smooth_where_the_box_cuts_it() {
    let shape = RoundedRect::new(0., 0., 100., 100., 50.);
    let l = paint(|s| s.draw_box_shadow(Affine::IDENTITY, &shape.into(), Vec2::ZERO, 10.0, 0.0, RED, BoxShadowKind::Outset));
    let edge = pixel(&l, 85, 85)[3];
    assert!((0.2..0.9).contains(&edge), "{edge}");
    assert_pixel(&l, 88, 88, rgba(RED, 1.0));
    assert_pixel(&l, 83, 83, NOTHING);
    assert_pixel(&l, 50, 50, NOTHING);
}

#[test]
fn free_form_shape_is_smooth_where_a_round_clip_cuts_it() {
    let mut path = Rect::new(0., 0., 100., 100.).to_path(0.1);
    path.extend(Rect::new(45., 45., 55., 55.).to_path(0.1));
    let l = paint(|s| {
        clip(s, &RoundedRect::new(0., 0., 100., 100., 50.));
        s.fill(Fill::EvenOdd, Affine::IDENTITY, RED, None, &path, AntiAliasing::Enabled);
    });
    let edge = pixel(&l, 85, 85)[3];
    assert!((0.1..0.7).contains(&edge), "{edge}");
    assert_pixel(&l, 80, 80, rgba(RED, 1.0));
    assert_pixel(&l, 88, 88, NOTHING);
    assert_pixel(&l, 50, 50, NOTHING);
}

// ---- pictures ----

fn picture(quality: ImageQuality, width: f64) -> DisplayList {
    let data = ImageData {
        data: Blob::new(Arc::new(vec![255u8; 16])),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: 2,
        height: 2,
    };
    // Blitz asks for repetition even if the picture fits exactly.
    let brush = ImageBrush::new(data).with_extend(Extend::Repeat).with_quality(quality);
    paint(|s| fill(s, &RoundedRect::new(0., 0., width, 2., 0.3), brush.as_ref()))
}

fn texture(list: &DisplayList) -> hudml_core::display_list::Texture {
    meshes(list).next().unwrap().texture.unwrap()
}

#[test]
fn picture_shown_once_does_not_bleed_over_its_edge() {
    assert!(!texture(&picture(ImageQuality::Medium, 2.)).repeat);
    assert!(texture(&picture(ImageQuality::Medium, 6.)).repeat);
}

#[test]
fn pixelated_picture_is_not_smoothed() {
    assert!(texture(&picture(ImageQuality::Medium, 2.)).smooth);
    assert!(!texture(&picture(ImageQuality::Low, 2.)).smooth);
}

// ---- text that Godot cannot draw by itself ----

/// The letter H, 100 px tall font: stems at x 10..19 and 55..64, from y -71 to 0.
fn letter(s: &mut SceneBuilder, transform: Affine) {
    static FONT: LazyLock<FontData> = LazyLock::new(|| {
        FontData::new(Blob::new(Arc::new(include_bytes!("../../../demo/addons/hudml/fonts/NotoSans-Regular.ttf"))), 0)
    });
    let id = FontRef::new(FONT.data.data()).unwrap().charmap().map('H').unwrap().to_u32();
    let glyphs = [Glyph { id, x: 0., y: 0. }].into_iter();
    s.draw_glyphs(&FONT, 100.0, false, &[], Vec2::ZERO, Fill::NonZero, RED, 1.0, transform, None, glyphs, AntiAliasing::Enabled);
}

fn is_drawn_by_godot(l: &DisplayList) -> bool {
    l.batches.iter().flat_map(|b| &b.ops).any(|op| matches!(op, Op::Glyphs(_)))
}

#[test]
fn plain_text_is_drawn_by_godot() {
    assert!(is_drawn_by_godot(&paint(|s| letter(s, Affine::translate((0., 100.)) * Affine::scale(2.0)))));
    let in_round_box = paint(|s| {
        clip(s, &RoundedRect::new(-50., 0., 150., 150., 20.));
        letter(s, Affine::translate((0., 100.)));
    });
    assert!(is_drawn_by_godot(&in_round_box));
}

#[test]
fn text_is_cut_by_round_corners() {
    let l = paint(|s| {
        clip(s, &RoundedRect::new(0., 20., 100., 120., 50.));
        letter(s, Affine::translate((0., 100.)));
    });
    assert!(!is_drawn_by_godot(&l));
    assert_pixel(&l, 14, 31, NOTHING); // the stem, outside the circle
    assert_pixel(&l, 14, 70, rgba(RED, 1.0)); // the same stem, inside
    assert_pixel(&l, 35, 50, NOTHING); // between the stems
}

#[test]
fn rotated_text_is_sharp() {
    let l = paint(|s| letter(s, Affine::translate((100., 0.)) * Affine::rotate(std::f64::consts::FRAC_PI_2)));
    assert!(!is_drawn_by_godot(&l));
    assert_pixel(&l, 130, 14, rgba(RED, 1.0));
    assert_pixel(&l, 130, 7, NOTHING);
    assert_pixel(&l, 115, 30, NOTHING);
}

#[test]
fn blurred_text_shadow_is_soft() {
    let blur = |sigma: f32| {
        paint(|s| {
            let area = Rect::new(-20., 0., 100., 140.);
            let filter = Arc::new(Filter::single(FilterEffect::blur(sigma), area));
            s.push_layer(Fill::NonZero, BlendMode::default(), 1.0, Affine::IDENTITY, &area, Some(filter), None);
            letter(s, Affine::translate((0., 100.)));
            s.pop_layer();
        })
    };
    for sigma in [3.0, 9.0] {
        let l = blur(sigma);
        let alpha = |x| pixel(&l, x, 90)[3];
        assert!(!is_drawn_by_godot(&l));
        assert!((0.3..0.95).contains(&alpha(14)), "on the stem {}", alpha(14));
        assert!((0.04..0.5).contains(&alpha(23)), "next to it {}", alpha(23));
        assert!(alpha(14) > alpha(19) && alpha(19) > alpha(23));
    }
    assert!(pixel(&blur(9.0), 28, 90)[3] > pixel(&blur(3.0), 28, 90)[3]);
}

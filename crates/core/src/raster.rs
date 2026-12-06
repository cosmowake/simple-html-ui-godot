//! Text as pictures, for what Godot's own text cannot do: blur, rotation, being cut by a curve.

use std::sync::Arc;

use anyrender::{Glyph, NormalizedCoord};
use peniko::{
    Blob, FontData, ImageAlphaType, ImageData, ImageFormat,
    kurbo::{Affine, BezPath, Point, Rect},
};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
    raw::types::F2Dot14,
};

use crate::geometry::{bounds, contours};

/// Pictures bigger than this are not drawn.
const MAX_SIZE: f64 = 4096.0;

pub fn location(coords: &[NormalizedCoord]) -> Vec<F2Dot14> {
    coords.iter().map(|c| F2Dot14::from_bits(*c)).collect()
}

/// Values for the axes of a variable font, such as ("wght", 650), from normalized coordinates.
pub fn axes(font: &FontData, coords: &[NormalizedCoord]) -> Vec<(u32, f32)> {
    if coords.iter().all(|c| *c == 0) {
        return vec![];
    }
    let Ok(font) = FontRef::from_index(font.data.data(), font.index) else { return vec![] };
    let axes = font.axes();
    let value = |(i, axis): (usize, skrifa::Axis)| {
        let target = F2Dot14::from_bits(*coords.get(i)?).to_f32();
        let normalize = |v| axes.location([(axis.tag(), v)]).coords()[i].to_f32();
        let range = (axis.min_value(), axis.default_value(), axis.max_value());
        Some((u32::from_be_bytes(axis.tag().to_be_bytes()), axis_value(range, target, normalize)))
    };
    axes.iter().enumerate().filter_map(value).collect()
}

/// Fonts only say how to normalize a value, so try values until one fits.
fn axis_value((min, default, max): (f32, f32, f32), target: f32, normalize: impl Fn(f32) -> f32) -> f32 {
    if target == 0.0 {
        return default;
    }
    let (mut low, mut high) = if target < 0.0 { (min, default) } else { (default, max) };
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        if normalize(middle) < target { low = middle } else { high = middle }
    }
    // Most are whole numbers.
    let whole = high.round();
    if (normalize(whole) - target).abs() < 1e-3 { whole } else { high }
}

/// Empty if the font has no outlines, as fonts with color emoji do not.
pub fn text_outlines(
    font: &FontData,
    size: f32,
    coords: &[NormalizedCoord],
    transform: Affine,
    glyph_transform: Option<Affine>,
    glyphs: &[Glyph],
) -> Vec<Vec<Point>> {
    let Ok(font) = FontRef::from_index(font.data.data(), font.index) else { return vec![] };
    let location = location(coords);
    let outlines = font.outline_glyphs();
    let mut out = vec![];
    for g in glyphs {
        let Some(outline) = outlines.get(GlyphId::new(g.id)) else { continue };
        let mut pen = Pen(BezPath::new());
        if outline.draw(DrawSettings::unhinted(Size::new(size), LocationRef::new(&location)), &mut pen).is_ok() {
            // In fonts y points up.
            let place = Affine::translate((g.x.into(), g.y.into())) * Affine::FLIP_Y * glyph_transform.unwrap_or_default();
            out.extend(contours(pen.0, transform * place));
        }
    }
    out
}

struct Pen(BezPath);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.quad_to((cx, cy), (x, y));
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0.curve_to((ax, ay), (bx, by), (x, y));
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

/// A white picture of the outlines, and where it goes.
pub fn picture(outlines: &[Vec<Point>], sigma: f64) -> Option<(ImageData, Rect)> {
    // What is blurred needs no detail.
    let scale = if sigma > 2.0 { 2.0 / sigma } else { 1.0 };
    let sigma = sigma * scale;
    let points = outlines.iter().flatten().map(|p| Point::new(p.x * scale, p.y * scale));
    let margin = (sigma * 3.0).ceil() + 1.0;
    let area = bounds(points).inflate(margin, margin).expand();
    if !(area.width() <= MAX_SIZE && area.height() <= MAX_SIZE) {
        return None;
    }
    let (w, h) = (area.width() as usize, area.height() as usize);
    let mut coverage = fill(outlines, scale, area.origin(), w, h);
    if sigma > 0.0 {
        blur(&mut coverage, w, h, sigma);
    }
    let data: Vec<u8> = coverage.iter().flat_map(|c| [255, 255, 255, (c * 255.0).round() as u8]).collect();
    let image = ImageData {
        data: Blob::new(Arc::new(data)),
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width: w as u32,
        height: h as u32,
    };
    Some((image, Affine::scale(1.0 / scale).transform_rect_bbox(area)))
}

/// How much of each pixel the outlines cover. They must stay inside the picture.
fn fill(outlines: &[Vec<Point>], scale: f64, origin: Point, w: usize, h: usize) -> Vec<f32> {
    // Each edge notes how coverage changes from one pixel to the next; adding that up along a row
    // gives the coverage itself.
    let mut change = vec![0.0f64; w * h];
    for c in outlines {
        for (i, &a) in c.iter().enumerate() {
            let place = |p: Point| Point::new(p.x * scale - origin.x, p.y * scale - origin.y);
            edge(&mut change, w, place(a), place(c[(i + 1) % c.len()]));
        }
    }
    let mut out = Vec::with_capacity(w * h);
    for row in change.chunks_exact(w) {
        let mut sum = 0.0;
        out.extend(row.iter().map(|d| {
            sum += d;
            f64::abs(sum).min(1.0) as f32
        }));
    }
    out
}

fn edge(change: &mut [f64], w: usize, a: Point, b: Point) {
    if a.y == b.y {
        return;
    }
    let (sign, a, b) = if a.y < b.y { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b.x - a.x) / (b.y - a.y);
    let mut x = a.x;
    for y in a.y.floor() as usize..b.y.ceil() as usize {
        let height = b.y.min(y as f64 + 1.0) - a.y.max(y as f64);
        let next = x + slope * height;
        let (left, right) = (x.min(next), x.max(next));
        x = next;
        let row = &mut change[y * w..(y + 1) * w];
        // The edge crosses these pixels; each gets a share, half of which spills to the right.
        let first = left.floor() as usize;
        let last = (right.ceil() as usize).max(first + 1);
        for px in first..last {
            let (l, r) = (left.max(px as f64), right.min(px as f64 + 1.0));
            let share = if right > left { (r - l) / (right - left) } else { 1.0 } * height * sign;
            let spill = (l + r) / 2.0 - px as f64;
            row[px] += share * (1.0 - spill);
            row[px + 1] += share * spill;
        }
    }
}

fn blur(pixels: &mut [f32], w: usize, h: usize, sigma: f64) {
    let reach = (sigma * 3.0).ceil() as usize;
    let mut kernel: Vec<f32> = (0..=2 * reach).map(|i| (-((i as f64 - reach as f64) / sigma).powi(2) / 2.0).exp() as f32).collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= total);
    let mut line = vec![];
    let mut pass = |start: usize, step: usize, len: usize| {
        line.clear();
        line.resize(len + 2 * reach, 0.0);
        (0..len).for_each(|i| line[i + reach] = pixels[start + i * step]);
        for i in 0..len {
            pixels[start + i * step] = kernel.iter().zip(&line[i..]).map(|(k, p)| k * p).sum();
        }
    };
    (0..h).for_each(|y| pass(y * w, 1, w));
    (0..w).for_each(|x| pass(x, w, h));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_of_a_variable_font_is_found_from_its_coordinate() {
        // Like a real font: 100..400..900, and "avar" bends the scale.
        let bend = |v: f32| if v < 400.0 { (v - 400.0) / 300.0 } else { ((v - 400.0) / 500.0).powf(1.5) };
        for weight in [100.0, 250.0, 400.0, 550.0, 700.0, 900.0] {
            let found = axis_value((100.0, 400.0, 900.0), bend(weight), bend);
            assert!((found - weight).abs() < 1.0, "{found} instead of {weight}");
        }
    }
}

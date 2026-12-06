//! Brushes: give triangles their colors.

use std::{
    f64::consts::TAU,
    hash::{Hash, Hasher},
    sync::Arc,
};

use anyrender::{Paint, PaintRef};
use peniko::{
    Blob, Extend, Gradient, GradientKind, ImageAlphaType, ImageData, ImageFormat, ImageQuality,
    color::Srgb,
    kurbo::{Affine, Point, Rect},
};

use crate::{
    display_list::{Mesh, Texture},
    geometry::{Triangle, bounds, fan, slice},
};

pub type Rgba = [f32; 4];

pub enum Brush {
    Solid(Rgba),
    Linear(Linear),
    Field(Field),
    Image { texture: Texture, to_uv: Affine, tint: Rgba },
}

pub struct Linear {
    stops: Vec<(f64, Rgba)>,
    repeat: bool,
    /// Pixel to position along the gradient, as `x * a + y * b + c`.
    along: [f64; 3],
}

/// A radial or conic gradient.
pub struct Field {
    shape: FieldShape,
    stops: Vec<(f64, Rgba)>,
    repeat: bool,
    to_local: Affine,
}

enum FieldShape {
    /// Center, inner radius, outer radius.
    Radial(Point, f64, f64),
    /// Center, first angle, last angle.
    Sweep(Point, f64, f64),
}

impl Hash for Brush {
    fn hash<H: Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        match self {
            Self::Solid(c) => c.map(f32::to_bits).hash(h),
            Self::Linear(l) => {
                l.repeat.hash(h);
                l.along.map(f64::to_bits).hash(h);
                l.stops.iter().for_each(|(at, c)| (at.to_bits(), c.map(f32::to_bits)).hash(h));
            }
            Self::Field(f) => {
                f.repeat.hash(h);
                f.to_local.as_coeffs().map(f64::to_bits).hash(h);
                std::mem::discriminant(&f.shape).hash(h);
                let (FieldShape::Radial(c, a, b) | FieldShape::Sweep(c, a, b)) = f.shape;
                [c.x, c.y, a, b].map(f64::to_bits).hash(h);
                f.stops.iter().for_each(|(at, c)| (at.to_bits(), c.map(f32::to_bits)).hash(h));
            }
            Self::Image { texture, to_uv, tint } => {
                (texture.image.data.id(), texture.repeat, texture.smooth, tint.map(f32::to_bits)).hash(h);
                to_uv.as_coeffs().map(f64::to_bits).hash(h);
            }
        }
    }
}

impl Brush {
    /// `None` if there is nothing to paint.
    pub fn new(paint: PaintRef<'_>, transform: Affine) -> Option<Self> {
        match paint {
            Paint::Solid(c) => Some(Self::Solid(c.components)),
            Paint::Gradient(g) => Self::gradient(g, transform),
            Paint::Image(brush) => {
                let image = brush.image;
                let scale = Affine::scale_non_uniform(1.0 / f64::from(image.width), 1.0 / f64::from(image.height));
                let repeat = [brush.sampler.x_extend, brush.sampler.y_extend].contains(&Extend::Repeat);
                Some(Self::Image {
                    texture: Texture { image: image.clone(), repeat, smooth: brush.sampler.quality != ImageQuality::Low },
                    to_uv: scale * transform.inverse(),
                    tint: [1.0, 1.0, 1.0, brush.sampler.alpha],
                })
            }
            Paint::Resource(_) | Paint::Custom(_) | Paint::Pattern(_) => None,
        }
    }

    fn gradient(g: &Gradient, transform: Affine) -> Option<Self> {
        let stops: Vec<(f64, Rgba)> =
            g.stops.iter().map(|s| (f64::from(s.offset), s.color.to_alpha_color::<Srgb>().components)).collect();
        if stops.len() < 2 {
            return stops.last().map(|s| Self::Solid(s.1));
        }
        let repeat = g.extend == Extend::Repeat;
        let field = |shape, stops| Some(Self::Field(Field { shape, stops, repeat, to_local: transform.inverse() }));
        let line = match &g.kind {
            GradientKind::Linear(line) => line,
            GradientKind::Radial(r) => {
                return field(FieldShape::Radial(r.end_center, r.start_radius.into(), r.end_radius.into()), stops);
            }
            GradientKind::Sweep(s) => {
                return field(FieldShape::Sweep(s.center, s.start_angle.into(), s.end_angle.into()), stops);
            }
        };
        let d = line.end - line.start;
        if d.hypot2() < 1e-9 {
            return stops.last().map(|s| Self::Solid(s.1));
        }
        let [a, b, c, e, x, y] = transform.inverse().as_coeffs();
        let d = d / d.hypot2();
        let along = [a * d.x + b * d.y, c * d.x + e * d.y, (x - line.start.x) * d.x + (y - line.start.y) * d.y];
        Some(Self::Linear(Linear { stops, repeat, along }))
    }

    pub fn with_alpha(mut self, alpha: f32) -> Self {
        match &mut self {
            Self::Solid(c) => c[3] *= alpha,
            Self::Linear(Linear { stops, .. }) | Self::Field(Field { stops, .. }) => {
                stops.iter_mut().for_each(|s| s.1[3] *= alpha);
            }
            Self::Image { tint, .. } => tint[3] *= alpha,
        }
        self
    }

    /// One color that stands for the whole brush, for text.
    pub fn flat_color(&self) -> Rgba {
        match self {
            Self::Solid(c) => *c,
            Self::Linear(Linear { stops, .. }) | Self::Field(Field { stops, .. }) => stops[0].1,
            Self::Image { tint, .. } => *tint,
        }
    }

    pub fn shade(self, triangles: &[Triangle]) -> Mesh {
        let room = triangles.len() * 3;
        let (positions, colors) = (Vec::with_capacity(room), Vec::with_capacity(room));
        let bounds = bounds(triangles.iter().flatten().map(|v| v.pos));
        let mut mesh = Mesh { texture: None, positions, colors, uvs: vec![], bounds };
        match self {
            Self::Solid(color) => triangles.iter().for_each(|t| push(&mut mesh, t, |_| color)),
            Self::Linear(linear) => linear.shade(triangles, &mut mesh),
            Self::Field(field) if !triangles.is_empty() => {
                let image = field.render(bounds);
                let to_uv = Affine::scale_non_uniform(1.0 / bounds.width(), 1.0 / bounds.height())
                    * Affine::translate(-bounds.origin().to_vec2());
                push_image(&mut mesh, triangles, Texture { image, repeat: false, smooth: true }, to_uv, [1.0; 4]);
            }
            Self::Field(_) => {}
            Self::Image { texture, to_uv, tint } => push_image(&mut mesh, triangles, texture, to_uv, tint),
        }
        mesh
    }
}

fn push(mesh: &mut Mesh, triangle: &Triangle, color: impl Fn(Point) -> Rgba) {
    for v in triangle {
        let [r, g, b, a] = color(v.pos);
        mesh.positions.push([v.pos.x as f32, v.pos.y as f32]);
        mesh.colors.push([r, g, b, a * v.coverage as f32]);
    }
}

fn push_image(mesh: &mut Mesh, triangles: &[Triangle], mut texture: Texture, to_uv: Affine, tint: Rgba) {
    let mut fits = true;
    for t in triangles {
        push(mesh, t, |_| tint);
        mesh.uvs.extend(t.map(|v| {
            let uv = to_uv * v.pos;
            let is_in = |x: f64| (-0.01..=1.01).contains(&x);
            fits &= v.coverage <= 0.0 || (is_in(uv.x) && is_in(uv.y));
            [uv.x as f32, uv.y as f32]
        }));
    }
    // Otherwise its edge would blend with the opposite one.
    texture.repeat &= !fits;
    mesh.texture = Some(texture);
}

impl Field {
    /// A picture of the part of the gradient inside `area`.
    fn render(&self, area: Rect) -> ImageData {
        // Gradients are smooth, so a small picture can be stretched over a big box.
        const MAX_SIZE: f64 = 256.0;
        let (w, h) = (area.width().ceil().clamp(1.0, MAX_SIZE), area.height().ceil().clamp(1.0, MAX_SIZE));
        let mut data = Vec::with_capacity((w * h) as usize * 4);
        for y in 0..h as u32 {
            for x in 0..w as u32 {
                let p = Point::new(
                    area.x0 + (f64::from(x) + 0.5) / w * area.width(),
                    area.y0 + (f64::from(y) + 0.5) / h * area.height(),
                );
                data.extend(self.color(self.along(self.to_local * p)).map(|c| (c * 255.0).round() as u8));
            }
        }
        ImageData {
            data: Blob::new(Arc::new(data)),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: w as u32,
            height: h as u32,
        }
    }

    fn along(&self, p: Point) -> f64 {
        match self.shape {
            FieldShape::Radial(center, r0, r1) => ((p - center).hypot() - r0) / (r1 - r0).max(1e-9),
            FieldShape::Sweep(center, a, b) => ((p - center).atan2() - a).rem_euclid(TAU) / (b - a).max(1e-9),
        }
    }

    fn color(&self, mut t: f64) -> Rgba {
        let (first, last) = (self.stops[0], self.stops[self.stops.len() - 1]);
        if self.repeat && last.0 - first.0 > 1e-6 {
            t = first.0 + (t - first.0).rem_euclid(last.0 - first.0);
        }
        let i = self.stops.partition_point(|s| s.0 <= t);
        if i == 0 {
            return first.1;
        }
        let Some(&(end, to)) = self.stops.get(i) else { return last.1 };
        let (start, from) = self.stops[i - 1];
        let k = ((t - start) / (end - start)) as f32;
        // CSS blends premultiplied colors.
        let alpha = from[3] + (to[3] - from[3]) * k;
        let blend = |i: usize| (from[i] * from[3] * (1.0 - k) + to[i] * to[3] * k) / alpha;
        if alpha > 0.0 { [blend(0), blend(1), blend(2), alpha] } else { [0.0; 4] }
    }
}

impl Linear {
    /// Splits triangles at the color stops, so that colors between vertices come out exact.
    fn shade(&self, triangles: &[Triangle], mesh: &mut Mesh) {
        let [a, b, c] = self.along;
        let at = |p: Point| p.x * a + p.y * b + c;
        let range = |t: &Triangle| t.iter().map(|v| at(v.pos)).fold((f64::MAX, f64::MIN), |r, x| (r.0.min(x), r.1.max(x)));
        let (lo, hi) = triangles.iter().map(range).fold((f64::MAX, f64::MIN), |r, x| (r.0.min(x.0), r.1.max(x.1)));
        let bands = self.bands(lo, hi);
        let mut pieces = vec![];
        for t in triangles {
            let (lo, hi) = range(t);
            for &(start, end, from, to) in &bands {
                let touches = if hi - lo < 1e-9 { start <= lo && lo < end } else { start < hi && lo < end };
                if !touches {
                    continue;
                }
                pieces.clear();
                let cut_lo = if start > lo { start } else { f64::NEG_INFINITY };
                let cut_hi = if end < hi { end } else { f64::INFINITY };
                fan(&slice(t, at, cut_lo, cut_hi), &mut pieces);
                let color = |p: Point| {
                    if !(end - start).is_finite() {
                        return from;
                    }
                    let k = ((at(p) - start) / (end - start)).clamp(0.0, 1.0) as f32;
                    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k)
                };
                pieces.iter().for_each(|t| push(mesh, t, color));
            }
        }
    }

    /// Intervals along the gradient with the colors at both ends.
    fn bands(&self, lo: f64, hi: f64) -> Vec<(f64, f64, Rgba, Rgba)> {
        let (first, last) = (self.stops[0].0, self.stops[self.stops.len() - 1].0);
        let period = last - first;
        let mut stops = self.stops.clone();
        if self.repeat && period > 1e-4 {
            let from = ((lo - first) / period).floor();
            let count = (((hi - first) / period).ceil() - from).clamp(1.0, 256.0) as usize;
            stops = (0..count)
                .flat_map(|k| self.stops.iter().map(move |s| (s.0 + (from + k as f64) * period, s.1)))
                .collect();
        }
        let (head, tail) = (stops[0], stops[stops.len() - 1]);
        let mut bands = vec![(f64::NEG_INFINITY, head.0, head.1, head.1)];
        for pair in stops.windows(2) {
            let ((start, mut from), (end, mut to)) = (pair[0], pair[1]);
            // CSS blends premultiplied colors: a transparent end takes the hue of the other one.
            if from[3] == 0.0 {
                from = [to[0], to[1], to[2], 0.0];
            } else if to[3] == 0.0 {
                to = [from[0], from[1], from[2], 0.0];
            }
            if end > start {
                bands.push((start, end, from, to));
            }
        }
        bands.push((tail.0, f64::INFINITY, tail.1, tail.1));
        bands
    }
}

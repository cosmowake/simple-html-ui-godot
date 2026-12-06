//! Polygons and triangles in physical pixels. Polygons are wound so that their area is positive.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use anyrender::NonUniformRoundedRect;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
    math::point, path::Path,
};
use peniko::{
    Fill,
    kurbo::{Affine, PathEl, Point, Rect, Vec2, flatten},
};

/// How far a straight line may stray from the curve it replaces, in pixels.
const TOLERANCE: f64 = 0.2;

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub pos: Point,
    /// 1 inside the shape, fading to 0 across its antialiased edge.
    pub coverage: f64,
}

pub type Triangle = [Vertex; 3];

fn solid(pos: Point) -> Vertex {
    Vertex { pos, coverage: 1.0 }
}

pub fn bounds(points: impl IntoIterator<Item = Point>) -> Rect {
    let mut r = Rect::new(f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in points {
        // Plain comparisons: `Rect::union_pt` shows up in profiles.
        if p.x < r.x0 { r.x0 = p.x }
        if p.x > r.x1 { r.x1 = p.x }
        if p.y < r.y0 { r.y0 = p.y }
        if p.y > r.y1 { r.y1 = p.y }
    }
    r
}

pub fn contains(outer: Rect, inner: Rect) -> bool {
    const E: f64 = 0.01;
    inner.x0 >= outer.x0 - E && inner.y0 >= outer.y0 - E && inner.x1 <= outer.x1 + E && inner.y1 <= outer.y1 + E
}

pub fn overlaps(a: Rect, b: Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// The outlines of a path, with curves turned into lines.
pub fn contours(path: impl IntoIterator<Item = PathEl>, transform: Affine) -> Vec<Vec<Point>> {
    let mut out: Vec<Vec<Point>> = vec![];
    flatten(path.into_iter().map(|el| transform * el), TOLERANCE, |el| match el {
        PathEl::MoveTo(p) => out.push(vec![p]),
        PathEl::LineTo(p) => out.last_mut().into_iter().for_each(|c| c.push(p)),
        _ => {}
    });
    out.iter_mut().for_each(remove_duplicates);
    out.retain(|c| c.len() >= 3);
    out
}

fn remove_duplicates(points: &mut Vec<Point>) {
    let same = |a: Point, b: Point| (a - b).hypot() < 0.01;
    points.dedup_by(|a, b| same(*a, *b));
    while points.len() > 1 && same(points[0], points[points.len() - 1]) {
        points.pop();
    }
}

/// The part of a polygon where `distance` is not positive.
fn cut(poly: &[Vertex], distance: impl Fn(Point) -> f64) -> Vec<Vertex> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (da, db) = (distance(a.pos), distance(b.pos));
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            out.push(Vertex { pos: a.pos.lerp(b.pos, t), coverage: a.coverage + (b.coverage - a.coverage) * t });
        }
    }
    if out.len() < 3 { vec![] } else { out }
}

/// The part of a polygon where `value` lies between `lo` and `hi`.
pub fn slice(poly: &[Vertex], value: impl Fn(Point) -> f64, lo: f64, hi: f64) -> Vec<Vertex> {
    let upper = if lo.is_finite() { cut(poly, |p| lo - value(p)) } else { poly.to_vec() };
    if hi.is_finite() { cut(&upper, |p| value(p) - hi) } else { upper }
}

pub fn fan(poly: &[Vertex], out: &mut Vec<Triangle>) {
    for i in 2..poly.len() {
        out.push([poly[0], poly[i - 1], poly[i]]);
    }
}

#[derive(Clone, Debug)]
pub struct Convex {
    points: Vec<Point>,
    /// Outward normal of the edge that starts at each point.
    normals: Vec<Vec2>,
    pub bounds: Rect,
}

impl Convex {
    /// `None` if the polygon is concave or has no area.
    pub fn new(mut points: Vec<Point>) -> Option<Self> {
        remove_duplicates(&mut points);
        let n = points.len();
        if n < 3 {
            return None;
        }
        let area: f64 = (0..n).map(|i| points[i].to_vec2().cross(points[(i + 1) % n].to_vec2())).sum();
        if area.abs() < 1e-3 {
            return None;
        }
        if area < 0.0 {
            points.reverse();
        }
        let mut turned = 0.0;
        for i in 0..n {
            let a = points[(i + 1) % n] - points[i];
            let b = points[(i + 2) % n] - points[(i + 1) % n];
            let angle = a.cross(b).atan2(a.dot(b));
            if angle < -0.02 {
                return None;
            }
            turned += angle;
        }
        if (turned - TAU).abs() > 0.5 {
            return None;
        }
        let normals = normals(&points, 1.0);
        let bounds = bounds(points.iter().copied());
        Some(Self { points, normals, bounds })
    }

    pub fn from_rect(r: Rect) -> Option<Self> {
        Self::new(vec![(r.x0, r.y0).into(), (r.x1, r.y0).into(), (r.x1, r.y1).into(), (r.x0, r.y1).into()])
    }

    /// Distance outside the edge `i`, negative inside.
    fn distance(&self, i: usize, p: Point) -> f64 {
        (p - self.points[i]).dot(self.normals[i])
    }

    pub fn contains_rect(&self, r: Rect) -> bool {
        contains(self.bounds, r)
            && [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)]
                .into_iter()
                .all(|p| (0..self.points.len()).all(|i| self.distance(i, p.into()) < 0.01))
    }

    fn keep_inside(&self, mut poly: Vec<Vertex>) -> Vec<Vertex> {
        for i in 0..self.points.len() {
            if poly.iter().any(|v| self.distance(i, v.pos) > 0.0) {
                poly = cut(&poly, |p| self.distance(i, p));
            }
        }
        poly
    }

    pub fn intersect(&self, other: &Convex) -> Option<Convex> {
        let poly = self.keep_inside(other.points.iter().copied().map(solid).collect());
        Convex::new(poly.into_iter().map(|v| v.pos).collect())
    }

    /// The part of the triangles inside this polygon.
    pub fn clip(&self, triangles: Vec<Triangle>) -> Vec<Triangle> {
        self.mask(triangles, true)
    }

    /// The part of the triangles outside this polygon.
    pub fn cut_out(&self, triangles: Vec<Triangle>) -> Vec<Triangle> {
        self.mask(triangles, false)
    }

    fn mask(&self, triangles: Vec<Triangle>, keep_inside: bool) -> Vec<Triangle> {
        // A cut between two pixels is sharp, any other fades over one pixel.
        let soft = if self.is_pixel_aligned_rect() { 0.0 } else { 0.5 };
        let reach = self.bounds.inflate(soft, soft);
        let mut out = Vec::with_capacity(triangles.len());
        for t in triangles {
            let apart = !overlaps(bounds(t.iter().map(|v| v.pos)), reach)
                || (0..self.points.len()).any(|i| t.iter().all(|v| self.distance(i, v.pos) >= soft));
            if apart {
                if !keep_inside {
                    out.push(t);
                }
                continue;
            }
            let mut outside = vec![];
            let mut inside = self.split(t.to_vec(), soft, &mut outside);
            if !keep_inside {
                outside.iter().for_each(|p| fan(p, &mut out));
            }
            if soft > 0.0 {
                let mut edge = vec![];
                inside = self.split(inside, -soft, &mut edge);
                for piece in &mut edge {
                    for v in piece.iter_mut() {
                        let out_by = (0..self.points.len()).map(|i| self.distance(i, v.pos)).fold(f64::MIN, f64::max);
                        let fade = (0.5 + out_by).clamp(0.0, 1.0);
                        v.coverage *= if keep_inside { 1.0 - fade } else { fade };
                    }
                    fan(piece, &mut out);
                }
            }
            if keep_inside {
                fan(&inside, &mut out);
            }
        }
        out
    }

    /// Cuts a polygon along the edges of this one, moved outward by `offset`. Returns the part inside.
    fn split(&self, mut poly: Vec<Vertex>, offset: f64, outside: &mut Vec<Vec<Vertex>>) -> Vec<Vertex> {
        for i in 0..self.points.len() {
            if poly.iter().any(|v| self.distance(i, v.pos) > offset) {
                outside.push(cut(&poly, |p| offset - self.distance(i, p)));
                poly = cut(&poly, |p| self.distance(i, p) - offset);
            }
        }
        poly
    }

    pub fn is_rect(&self) -> bool {
        self.points.len() == 4 && self.normals.iter().all(|n| n.x.abs() < 1e-3 || n.y.abs() < 1e-3)
    }

    fn is_pixel_aligned_rect(&self) -> bool {
        self.is_rect()
            && self.points.iter().all(|p| (p.x - p.x.round()).abs() < 0.01 && (p.y - p.y.round()).abs() < 0.01)
    }

    /// Outlines at several distances from the edge, joined by bands of triangles.
    fn bands(&self, steps: &[(f64, f64)]) -> Vec<Triangle> {
        let miters = miters(&self.normals);
        let rings: Vec<Vec<Vertex>> = steps
            .iter()
            .map(|&(d, coverage)| {
                self.points.iter().zip(&miters).map(|(p, m)| Vertex { pos: *p + *m * d, coverage }).collect()
            })
            .collect();
        join(&rings)
    }

    /// The filled shape with a soft edge one pixel wide.
    pub fn filled(&self) -> Vec<Triangle> {
        let mut out = vec![];
        if self.is_pixel_aligned_rect() {
            fan(&self.points.iter().copied().map(solid).collect::<Vec<_>>(), &mut out);
            return out;
        }
        let inset = (self.bounds.width().min(self.bounds.height()) / 2.0).min(0.5);
        let coverage = inset * 2.0;
        let inner: Vec<Vertex> =
            self.points.iter().zip(miters(&self.normals)).map(|(p, m)| Vertex { pos: *p - m * inset, coverage }).collect();
        fan(&inner, &mut out);
        out.extend(self.bands(&[(-inset, coverage), (0.5, 0.0)]));
        out
    }

    /// A line along the edge of the shape.
    pub fn outlined(&self, width: f64) -> Vec<Triangle> {
        let half = width / 2.0;
        let (core, coverage) = ((half - 0.5).max(0.0), width.min(1.0));
        let edge = half.max(0.5) + 0.5;
        if core == 0.0 {
            return self.bands(&[(edge, 0.0), (0.0, coverage), (-edge, 0.0)]);
        }
        self.bands(&[(edge, 0.0), (core, coverage), (-core, coverage), (-edge, 0.0)])
    }
}

/// Bands of triangles between outlines that have the same number of points.
fn join(rings: &[Vec<Vertex>]) -> Vec<Triangle> {
    let mut out = Vec::with_capacity(rings.iter().map(|r| r.len() * 2).sum());
    for pair in rings.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            out.push([a[i], a[j], b[j]]);
            out.push([a[i], b[j], b[i]]);
        }
    }
    out
}

/// Fills any path, with a soft edge one pixel wide.
pub fn tessellate(contours: &[Vec<Point>], rule: Fill) -> Vec<Triangle> {
    let mut inner = Vec::with_capacity(contours.len());
    let mut out = vec![];
    for c in contours {
        let Some(outward) = outward_side(c, contours, rule) else {
            inner.push(c.clone());
            continue;
        };
        let size = bounds(c.iter().copied());
        let inset = (size.width().min(size.height()) / 2.0).min(0.5);
        let miters = miters(&normals(c, outward));
        let ring = |d: f64, coverage: f64| -> Vec<Vertex> {
            c.iter().zip(&miters).map(|(p, m)| Vertex { pos: *p + *m * d, coverage }).collect()
        };
        let edge = ring(-inset, 1.0);
        inner.push(edge.iter().map(|v| v.pos).collect());
        out.extend(join(&[edge, ring(0.5, 0.0)]));
    }
    out.extend(tessellate_hard(&inner, rule));
    out
}

/// Outward normal of the edge that starts at each point.
fn normals(points: &[Point], outward: f64) -> Vec<Vec2> {
    (0..points.len())
        .map(|i| {
            let d = (points[(i + 1) % points.len()] - points[i]).normalize();
            Vec2::new(d.y, -d.x) * outward
        })
        .collect()
}

/// Where each point moves when the edges move outward by one pixel.
fn miters(normals: &[Vec2]) -> Vec<Vec2> {
    let n = normals.len();
    (0..n)
        .map(|i| {
            let (a, b) = (normals[(i + n - 1) % n], normals[i]);
            (a + b) / (1.0 + a.dot(b)).max(0.25)
        })
        .collect()
}

/// 1 if the shape is left empty on the outer side of a clockwise outline, -1 if on the inner side
/// (as around a hole), `None` if both sides look the same.
fn outward_side(outline: &[Point], contours: &[Vec<Point>], rule: Fill) -> Option<f64> {
    let edges = (0..outline.len()).map(|i| (outline[i], outline[(i + 1) % outline.len()]));
    let (a, b) = edges.max_by(|x, y| (x.1 - x.0).hypot2().total_cmp(&(y.1 - y.0).hypot2()))?;
    let d = (b - a).normalize() * 0.05;
    let step = Vec2::new(d.y, -d.x);
    let inside = |p: Point| {
        let w = winding(p, contours);
        match rule {
            Fill::NonZero => w != 0,
            Fill::EvenOdd => w % 2 != 0,
        }
    };
    let middle = a.midpoint(b);
    match (inside(middle + step), inside(middle - step)) {
        (false, true) => Some(1.0),
        (true, false) => Some(-1.0),
        _ => None,
    }
}

fn winding(p: Point, contours: &[Vec<Point>]) -> i32 {
    let mut w = 0;
    for c in contours {
        for (i, &a) in c.iter().enumerate() {
            let b = c[(i + 1) % c.len()];
            let side = (b - a).cross(p - a);
            if a.y <= p.y && b.y > p.y && side > 0.0 {
                w += 1;
            } else if a.y > p.y && b.y <= p.y && side < 0.0 {
                w -= 1;
            }
        }
    }
    w
}

fn tessellate_hard(contours: &[Vec<Point>], rule: Fill) -> Vec<Triangle> {
    let mut path = Path::builder();
    for c in contours {
        path.begin(point(c[0].x as f32, c[0].y as f32));
        for p in &c[1..] {
            path.line_to(point(p.x as f32, p.y as f32));
        }
        path.end(true);
    }
    let rule = match rule {
        Fill::NonZero => FillRule::NonZero,
        Fill::EvenOdd => FillRule::EvenOdd,
    };
    let mut mesh: VertexBuffers<Point, u32> = VertexBuffers::new();
    let mut sink = BuffersBuilder::new(&mut mesh, |v: FillVertex| Point::new(v.position().x as f64, v.position().y as f64));
    let options = FillOptions::default().with_fill_rule(rule).with_tolerance(TOLERANCE as f32);
    if FillTessellator::new().tessellate_path(&path.build(), &options, &mut sink).is_err() {
        return vec![];
    }
    mesh.indices.chunks_exact(3).map(|t| std::array::from_fn(|i| solid(mesh.vertices[t[i] as usize]))).collect()
}

/// A blurred box. `inset` inverts it: the outside of the box is painted, up to far away.
pub fn blurred_box(shape: &NonUniformRoundedRect, std_dev: f64, inset: bool, transform: Affine) -> Vec<Triangle> {
    let sigma = std_dev.max(0.2);
    let r = &shape.radii;
    // Blurring rounds the corners off.
    let radii = [r.top_left, r.top_right, r.bottom_right, r.bottom_left].map(|r| r.x.max(r.y).max(sigma * 1.2));
    let limit = -shape.rect.width().min(shape.rect.height()) / 2.0;
    const STEPS: i32 = 12;
    let mut distances: Vec<f64> =
        (0..=STEPS).map(|i| (sigma * 2.5 * (f64::from(2 * i) / f64::from(STEPS) - 1.0)).max(limit)).collect();
    distances.dedup();
    let mut rings: Vec<Vec<Vertex>> = distances
        .iter()
        .map(|&d| {
            let x = d / sigma;
            let coverage = normal_cdf(if inset { x } else { -x });
            rounded_outline(shape.rect, radii, d).into_iter().map(|p| Vertex { pos: transform * p, coverage }).collect()
        })
        .collect();
    if inset {
        let far = shape.rect.width() + shape.rect.height() + sigma * 10.0 + 1000.0;
        rings.push(rounded_outline(shape.rect, radii, far).into_iter().map(|p| solid(transform * p)).collect());
    }
    let mut out = vec![];
    fan(&rings[0], &mut out);
    out.extend(join(&rings));
    out
}

/// The outline of a box grown by `d`, always with the same number of points.
fn rounded_outline(rect: Rect, radii: [f64; 4], d: f64) -> Vec<Point> {
    const SEGMENTS: i32 = 8;
    let rect = rect.inflate(d, d);
    let max = (rect.width().min(rect.height()) / 2.0).max(0.0);
    let corners = [(rect.x0, rect.y0, 1.0, 1.0), (rect.x1, rect.y0, -1.0, 1.0), (rect.x1, rect.y1, -1.0, -1.0), (rect.x0, rect.y1, 1.0, -1.0)];
    let mut out = vec![];
    for (i, (x, y, sx, sy)) in corners.into_iter().enumerate() {
        let r = (radii[i] + d).clamp(0.0, max);
        let center = Point::new(x + sx * r, y + sy * r);
        for k in 0..=SEGMENTS {
            let angle = PI + FRAC_PI_2 * (i as f64 + f64::from(k) / f64::from(SEGMENTS));
            out.push(center + Vec2::from_angle(angle) * r);
        }
    }
    out
}

/// The share of a normal distribution below `x` (Abramowitz and Stegun, 26.2.17).
fn normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * x.abs());
    let poly = t * (0.319381530 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    let tail = (-x * x / 2.0).exp() / TAU.sqrt() * poly;
    if x > 0.0 { 1.0 - tail } else { tail }
}

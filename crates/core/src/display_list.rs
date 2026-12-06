use std::rc::Rc;

use anyrender::Glyph;
use peniko::{
    FontData, ImageData,
    kurbo::{Affine, Rect},
};

/// What to draw, back to front. All coordinates are physical pixels.
#[derive(Debug, Default)]
pub struct DisplayList {
    pub batches: Vec<Batch>,
}

/// Operations that share one hardware clip: one canvas item in Godot.
#[derive(Debug)]
pub struct Batch {
    pub clip: Option<Rect>,
    pub ops: Vec<Op>,
}

#[derive(Debug)]
pub enum Op {
    Mesh(MeshOp),
    Glyphs(GlyphRun),
}

impl Op {
    /// Equal keys mean that the operations look the same.
    pub fn key(&self) -> u64 {
        match self {
            Op::Mesh(m) => m.key,
            Op::Glyphs(g) => g.key,
        }
    }

    pub(crate) fn bounds(&self) -> Rect {
        match self {
            Op::Mesh(m) => m.bounds,
            Op::Glyphs(g) => g.bounds,
        }
    }
}

/// Shapes drawn together.
#[derive(Debug)]
pub struct MeshOp {
    pub texture: Option<Texture>,
    pub parts: Vec<Rc<Mesh>>,
    pub bounds: Rect,
    pub key: u64,
}

impl MeshOp {
    pub fn merge(&self) -> Mesh {
        let count = |f: fn(&Mesh) -> usize| self.parts.iter().map(|p| f(p)).sum();
        let mut mesh = Mesh {
            texture: self.texture.clone(),
            positions: Vec::with_capacity(count(|p| p.positions.len())),
            colors: Vec::with_capacity(count(|p| p.colors.len())),
            uvs: Vec::with_capacity(count(|p| p.uvs.len())),
            bounds: self.bounds,
        };
        for p in &self.parts {
            mesh.positions.extend_from_slice(&p.positions);
            mesh.colors.extend_from_slice(&p.colors);
            mesh.uvs.extend_from_slice(&p.uvs);
        }
        mesh
    }
}

/// A triangle list: every three vertices are one triangle.
#[derive(Debug)]
pub struct Mesh {
    pub texture: Option<Texture>,
    pub positions: Vec<[f32; 2]>,
    /// sRGB, alpha not premultiplied.
    pub colors: Vec<[f32; 4]>,
    /// Empty without a texture.
    pub uvs: Vec<[f32; 2]>,
    pub bounds: Rect,
}

#[derive(Debug, Clone)]
pub struct Texture {
    pub image: ImageData,
    pub repeat: bool,
    /// Blend neighboring pixels when the picture is stretched.
    pub smooth: bool,
}

#[derive(Debug)]
pub struct GlyphRun {
    pub font: FontData,
    pub size: f32,
    pub embolden: f32,
    /// Axes of a variable font: tag and value.
    pub axes: Vec<(u32, f32)>,
    pub glyph_transform: Option<Affine>,
    pub transform: Affine,
    pub color: [f32; 4],
    pub glyphs: Vec<Glyph>,
    pub bounds: Rect,
    pub key: u64,
}

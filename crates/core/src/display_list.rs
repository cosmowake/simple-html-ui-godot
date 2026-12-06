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
    Mesh(Mesh),
    Glyphs(GlyphRun),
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
}

#[derive(Debug)]
pub struct GlyphRun {
    pub font: FontData,
    pub size: f32,
    pub embolden: f32,
    pub glyph_transform: Option<Affine>,
    pub transform: Affine,
    pub color: [f32; 4],
    pub glyphs: Vec<Glyph>,
    pub bounds: Rect,
}

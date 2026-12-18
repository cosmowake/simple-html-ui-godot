//! Sends a display list to Godot's renderer.

use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
};

use godot::{
    classes::{
        Image, ImageTexture, RenderingServer, TextServer, TextServerManager,
        image::Format,
        rendering_server::{CanvasItemTextureFilter, CanvasItemTextureRepeat},
        text_server::{FontAntialiasing, Hinting, SubpixelPositioning},
    },
    prelude::*,
};
use simple_html_ui_core::display_list::{DisplayList, GlyphRun, MeshOp, Op, Texture};
use peniko::{FontData, ImageAlphaType, ImageFormat, kurbo::{Affine, Point, Rect}};

/// Font sizes are rounded to a quarter of a pixel, or animating one would fill the cache.
const SIZES_PER_PIXEL: f64 = 4.0;

#[derive(PartialEq, Eq, Hash)]
struct FontKey {
    data: u64,
    index: u32,
    quarters: i64,
    slant: i64,
    bold: bool,
    axes: Vec<(u32, u32)>,
}

struct Item {
    rid: Rid,
    /// What is drawn in it, see [`Op::key`].
    key: Option<u64>,
}

pub struct Emitter {
    root: Rid,
    items: Vec<Item>,
    fonts: HashMap<FontKey, Rid>,
    textures: HashMap<u64, Gd<ImageTexture>>,
    text: Gd<TextServer>,
}

impl Emitter {
    pub fn new(parent: Rid) -> Option<Self> {
        let text = TextServerManager::singleton().get_primary_interface()?;
        let mut rs = RenderingServer::singleton();
        let root = rs.canvas_item_create();
        rs.canvas_item_set_parent(root, parent);
        // Below the child nodes of the panel.
        rs.canvas_item_set_draw_index(root, -1);
        Some(Self { root, items: vec![], fonts: HashMap::new(), textures: HashMap::new(), text })
    }

    /// `scale` is the number of physical pixels per unit of the parent canvas item.
    pub fn draw(&mut self, list: &DisplayList, scale: f32) {
        let mut rs = RenderingServer::singleton();
        rs.canvas_item_set_transform(self.root, Transform2D::IDENTITY.scaled(Vector2::splat(1.0 / scale)));
        let mut count = 0;
        for batch in &list.batches {
            for ops in batch.ops.chunk_by(|a, b| matches!((a, b), (Op::Glyphs(_), Op::Glyphs(_)))) {
                self.draw_item(&mut rs, count, batch.clip, ops);
                count += 1;
            }
        }
        for item in &mut self.items[count..] {
            if item.key.take().is_some() {
                rs.canvas_item_clear(item.rid);
            }
        }
        let textures = list.batches.iter().flat_map(|b| &b.ops).filter_map(|op| match op {
            Op::Mesh(m) => m.texture.as_ref(),
            Op::Glyphs(_) => None,
        });
        let used: HashSet<u64> = textures.map(|t| t.image.data.id()).collect();
        self.textures.retain(|id, _| used.contains(id));
    }

    /// Draws the operations into one canvas item, unless they are already there.
    fn draw_item(&mut self, rs: &mut Gd<RenderingServer>, index: usize, clip: Option<Rect>, ops: &[Op]) {
        if index == self.items.len() {
            let rid = rs.canvas_item_create();
            rs.canvas_item_set_parent(rid, self.root);
            rs.canvas_item_set_draw_index(rid, index as i32);
            self.items.push(Item { rid, key: None });
        }
        // Meshes are clipped already.
        let clip = clip.filter(|_| matches!(ops[0], Op::Glyphs(_)));
        let mut key = DefaultHasher::new();
        clip.map(|c| [c.x0, c.y0, c.x1, c.y1].map(f64::to_bits)).hash(&mut key);
        ops.iter().for_each(|op| op.key().hash(&mut key));
        let key = Some(key.finish());
        let rid = self.items[index].rid;
        if self.items[index].key == key {
            return;
        }
        self.items[index].key = key;
        rs.canvas_item_clear(rid);
        rs.canvas_item_set_clip(rid, clip.is_some());
        match clip {
            Some(c) => {
                let rect = Rect2::new(vec2(c.origin()), Vector2::new(c.width() as f32, c.height() as f32));
                rs.canvas_item_set_custom_rect_ex(rid, true).rect(rect).done();
            }
            None => rs.canvas_item_set_custom_rect(rid, false),
        }
        for op in ops {
            match op {
                Op::Mesh(mesh) => self.draw_mesh(rs, rid, mesh),
                Op::Glyphs(run) => self.draw_glyphs(rs, rid, run),
            }
        }
    }

    fn draw_mesh(&mut self, rs: &mut Gd<RenderingServer>, item: Rid, op: &MeshOp) {
        let mesh = op.merge();
        let points: PackedVector2Array = mesh.positions.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        let colors: PackedColorArray = mesh.colors.iter().copied().map(color).collect();
        let indices: PackedInt32Array = (0..mesh.positions.len() as i32).collect();
        let Some(texture) = &mesh.texture else {
            rs.canvas_item_add_triangle_array(item, &indices, &points, &colors);
            return;
        };
        let Some(rid) = self.texture(texture) else { return };
        let repeat = if texture.repeat { CanvasItemTextureRepeat::ENABLED } else { CanvasItemTextureRepeat::DISABLED };
        rs.canvas_item_set_default_texture_repeat(item, repeat);
        let filter = if texture.smooth { CanvasItemTextureFilter::LINEAR } else { CanvasItemTextureFilter::NEAREST };
        rs.canvas_item_set_default_texture_filter(item, filter);
        let uvs: PackedVector2Array = mesh.uvs.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        rs.canvas_item_add_triangle_array_ex(item, &indices, &points, &colors).uvs(&uvs).texture(rid).done();
    }

    fn texture(&mut self, texture: &Texture) -> Option<Rid> {
        let image = &texture.image;
        let id = image.data.id();
        if !self.textures.contains_key(&id) {
            let mut bytes = image.data.data().to_vec();
            for px in bytes.chunks_exact_mut(4) {
                if image.format == ImageFormat::Bgra8 {
                    px.swap(0, 2);
                }
                if image.alpha_type == ImageAlphaType::AlphaPremultiplied && px[3] > 0 {
                    let alpha = u16::from(px[3]);
                    px[..3].iter_mut().for_each(|c| *c = (u16::from(*c) * 255 / alpha).min(255) as u8);
                }
            }
            let data = PackedByteArray::from(bytes);
            let image = Image::create_from_data(image.width as i32, image.height as i32, false, Format::RGBA8, &data)?;
            self.textures.insert(id, ImageTexture::create_from_image(&image)?);
        }
        Some(self.textures[&id].get_rid())
    }

    fn draw_glyphs(&mut self, rs: &mut Gd<RenderingServer>, item: Rid, run: &GlyphRun) {
        let [a, b, c, d, e, f] = run.transform.as_coeffs();
        // Plain scaling goes into the font size, where it stays sharp.
        let upright = b.abs() < 1e-4 && c.abs() < 1e-4 && (a - d).abs() < 1e-4 && a > 0.0;
        let (px, place) = if upright {
            (f64::from(run.size) * a, run.transform)
        } else {
            let t = Transform2D::from_cols(vec2((a, b).into()), vec2((c, d).into()), vec2((e, f).into()));
            rs.canvas_item_add_set_transform(item, t);
            (f64::from(run.size), Affine::IDENTITY)
        };
        let quarters = (px * SIZES_PER_PIXEL).round().max(1.0);
        let size = (quarters / SIZES_PER_PIXEL).ceil();
        let font = self.font(run, quarters, size);
        for g in &run.glyphs {
            let mut p = place * Point::new(g.x.into(), g.y.into());
            if upright {
                p.y = p.y.round();
            }
            self.text
                .font_draw_glyph_ex(font, item, size as i64, vec2(p), g.id.into())
                .color(color(run.color))
                .oversampling(1.0)
                .done();
        }
        if !upright {
            rs.canvas_item_add_set_transform(item, Transform2D::IDENTITY);
        }
    }

    /// Godot only takes whole font sizes: the fraction becomes a transform of the font itself.
    fn font(&mut self, run: &GlyphRun, quarters: f64, size: f64) -> Rid {
        let FontData { data, index } = &run.font;
        let slant = run.glyph_transform.map_or(0.0, |t| t.as_coeffs()[2]);
        let key = FontKey {
            data: data.id(),
            index: *index,
            quarters: quarters as i64,
            slant: (slant * 1000.0).round() as i64,
            bold: run.embolden > 0.0,
            axes: run.axes.iter().map(|(tag, value)| (*tag, value.to_bits())).collect(),
        };
        if let Some(&font) = self.fonts.get(&key) {
            return font;
        }
        let ts = &mut self.text;
        let font = ts.create_font();
        ts.font_set_data(font, &PackedByteArray::from(data.data()));
        ts.font_set_face_index(font, (*index).into());
        ts.font_set_antialiasing(font, FontAntialiasing::GRAY);
        // Blitz measures text without hinting.
        ts.font_set_hinting(font, Hinting::NONE);
        ts.font_set_subpixel_positioning(font, SubpixelPositioning::ONE_QUARTER);
        let k = (quarters / SIZES_PER_PIXEL / size) as f32;
        let slant = slant as f32;
        ts.font_set_transform(font, Transform2D::from_cols(Vector2::new(k, -slant * k), Vector2::new(0.0, k), Vector2::ZERO));
        if !run.axes.is_empty() {
            let mut axes = VarDictionary::new();
            run.axes.iter().for_each(|&(tag, value)| axes.set(tag, value));
            ts.font_set_variation_coordinates(font, &axes);
        }
        if key.bold {
            ts.font_set_embolden(font, 0.6);
        }
        self.fonts.insert(key, font);
        font
    }
}

impl Drop for Emitter {
    fn drop(&mut self) {
        let mut rs = RenderingServer::singleton();
        for rid in self.items.drain(..).map(|i| i.rid).chain([self.root]) {
            rs.free_rid(rid);
        }
        for (_, font) in self.fonts.drain() {
            self.text.free_rid(font);
        }
    }
}

fn vec2(p: Point) -> Vector2 {
    Vector2::new(p.x as f32, p.y as f32)
}

fn color([r, g, b, a]: [f32; 4]) -> Color {
    Color::from_rgba(r, g, b, a)
}

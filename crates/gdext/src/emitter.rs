//! Sends a display list to Godot's renderer.

use std::collections::{HashMap, HashSet};

use godot::{
    classes::{
        Image, ImageTexture, RenderingServer, TextServer, TextServerManager,
        image::Format,
        rendering_server::CanvasItemTextureRepeat,
        text_server::{FontAntialiasing, Hinting, SubpixelPositioning},
    },
    prelude::*,
};
use hudml_core::display_list::{DisplayList, GlyphRun, Mesh, Op, Texture};
use peniko::{FontData, ImageAlphaType, ImageFormat, kurbo::{Affine, Point}};

/// Font sizes are rounded to a quarter of a pixel, or animating one would fill the cache.
const SIZES_PER_PIXEL: f64 = 4.0;

#[derive(PartialEq, Eq, Hash)]
struct FontKey {
    data: u64,
    index: u32,
    quarters: i64,
    slant: i64,
    bold: bool,
}

pub struct Emitter {
    root: Rid,
    items: Vec<Rid>,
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
        while self.items.len() < list.batches.len() {
            let item = rs.canvas_item_create();
            rs.canvas_item_set_parent(item, self.root);
            rs.canvas_item_set_draw_index(item, self.items.len() as i32);
            self.items.push(item);
        }
        for &item in &self.items {
            rs.canvas_item_clear(item);
        }
        let mut used = HashSet::new();
        for (i, batch) in list.batches.iter().enumerate() {
            let item = self.items[i];
            rs.canvas_item_set_clip(item, batch.clip.is_some());
            match batch.clip {
                Some(c) => {
                    let rect = Rect2::new(vec2(c.origin()), Vector2::new(c.width() as f32, c.height() as f32));
                    rs.canvas_item_set_custom_rect_ex(item, true).rect(rect).done();
                }
                None => rs.canvas_item_set_custom_rect(item, false),
            }
            let repeat = batch.ops.iter().any(|op| matches!(op, Op::Mesh(Mesh { texture: Some(t), .. }) if t.repeat));
            rs.canvas_item_set_default_texture_repeat(
                item,
                if repeat { CanvasItemTextureRepeat::ENABLED } else { CanvasItemTextureRepeat::DISABLED },
            );
            for op in &batch.ops {
                match op {
                    Op::Mesh(mesh) => self.draw_mesh(&mut rs, item, mesh, &mut used),
                    Op::Glyphs(run) => self.draw_glyphs(&mut rs, item, run),
                }
            }
        }
        self.textures.retain(|id, _| used.contains(id));
    }

    fn draw_mesh(&mut self, rs: &mut Gd<RenderingServer>, item: Rid, mesh: &Mesh, used: &mut HashSet<u64>) {
        let points: PackedVector2Array = mesh.positions.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        let colors: PackedColorArray = mesh.colors.iter().copied().map(color).collect();
        let indices: PackedInt32Array = (0..mesh.positions.len() as i32).collect();
        let Some(texture) = &mesh.texture else {
            rs.canvas_item_add_triangle_array(item, &indices, &points, &colors);
            return;
        };
        used.insert(texture.image.data.id());
        let Some(rid) = self.texture(texture) else { return };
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
        for rid in self.items.drain(..).chain([self.root]) {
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

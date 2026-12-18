//! Experiments that answer the plan's open questions without Godot.
//!
//!   probe bench  <page.html> <font.ttf>...   timings and paint-command counts
//!   probe glyphs <font.ttf>                  glyph ids and positions as JSON, for demo/tests/glyphs.gd

use std::{sync::Arc, time::Instant};

use anyrender::{Scene, recording::RenderCommand};
use blitz_dom::{BaseDocument, DocumentConfig, FontContext, NodeId, qual_name};
use blitz_html::{HtmlDocument, HtmlProvider};
use blitz_traits::shell::{ColorScheme, Viewport};
use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use peniko::kurbo::PathEl;

fn font_ctx(paths: &[String]) -> FontContext {
    let mut ctx = FontContext {
        source_cache: SourceCache::new_shared(),
        collection: Collection::new(CollectionOptions { shared: false, system_fonts: false }),
    };
    let mut families = Vec::new();
    for path in paths {
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        for (id, _) in ctx.collection.register_fonts(Blob::new(Arc::new(bytes) as _), None) {
            if !families.contains(&id) {
                families.push(id);
            }
        }
    }
    for generic in [GenericFamily::SansSerif, GenericFamily::Serif, GenericFamily::Monospace, GenericFamily::SystemUi] {
        ctx.collection.append_generic_families(generic, families.iter().copied());
    }
    ctx
}

fn load(html: &str, fonts: &[String], w: u32, h: u32, scale: f32) -> HtmlDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(w, h, scale, ColorScheme::Dark)),
        font_ctx: Some(font_ctx(fonts)),
        html_parser_provider: Some(Arc::new(HtmlProvider)),
        ..Default::default()
    };
    HtmlDocument::from_html(html, config)
}

fn paint(doc: &mut BaseDocument, w: u32, h: u32, scale: f32) -> Scene {
    let mut scene = Scene::new();
    blitz_paint::paint_scene(&mut scene, doc, scale as f64, w, h, 0, 0);
    scene
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1e3
}

struct Stats(Vec<f64>);
impl Stats {
    fn line(mut self) -> String {
        self.0.sort_by(f64::total_cmp);
        let at = |q: f64| self.0[((self.0.len() - 1) as f64 * q) as usize];
        format!("median {:.3} ms   p95 {:.3} ms   max {:.3} ms", at(0.5), at(0.95), at(1.0))
    }
}

fn first_text_child(doc: &BaseDocument, id: NodeId) -> NodeId {
    doc.get_node(id).unwrap().children[0]
}

fn bench(page: &str, fonts: &[String]) {
    let html = std::fs::read_to_string(page).unwrap();
    let (w, h, scale) = (2560, 1440, 2.0); // 1280x720 CSS px on a 2x display

    let t = Instant::now();
    let ctx = font_ctx(fonts);
    let t_fonts = ms(t);
    drop(ctx);
    let t = Instant::now();
    let mut doc = load(&html, fonts, w, h, scale);
    let t_parse = ms(t);
    let t = Instant::now();
    doc.resolve(0.0);
    let t_first = ms(t);
    let t = Instant::now();
    let scene = paint(&mut doc, w, h, scale);
    let t_paint = ms(t);
    println!("cold load: fonts {t_fonts:.2} + parse(incl. fonts) {t_parse:.2} + first resolve {t_first:.2} + first paint {t_paint:.2} ms");
    println!("elements: {}", doc.query_selector_all("*").unwrap().len());
    count(&scene);
    let bottom = scene.commands.iter().filter_map(|c| match c { RenderCommand::GlyphRun(r) => Some(r.transform.translation().y), _ => None }).fold(0.0, f64::max);
    println!("lowest text run at y={bottom:.0} of {h}");

    let mut builder = simple_html_ui_core::SceneBuilder::new();
    let mut build = |doc: &mut HtmlDocument| {
        blitz_paint::paint_scene(&mut builder, doc, scale as f64, w, h, 0, 0);
        builder.take()
    };
    let list = build(&mut doc);
    for (i, b) in list.batches.iter().enumerate() {
        let (mut m, mut tris, mut g) = (0, 0, 0);
        for op in &b.ops {
            match op {
                simple_html_ui_core::display_list::Op::Mesh(x) => { m += 1; tris += x.merge().positions.len() / 3 }
                simple_html_ui_core::display_list::Op::Glyphs(_) => g += 1,
            }
        }
        println!("canvas item {i}: clip {:?}  meshes {m} ({tris} triangles)  glyph runs {g}", b.clip);
    }
    let mut kinds = std::collections::BTreeMap::<&str, (usize, usize)>::new();
    for c in &scene.commands {
        let kind = match c {
            RenderCommand::Fill(_) => "fill",
            RenderCommand::Stroke(_) => "stroke",
            RenderCommand::BoxShadow(_) => "shadow",
            _ => continue,
        };
        let mut b = simple_html_ui_core::SceneBuilder::new();
        Scene { commands: vec![c.clone()], ..Scene::new() }.replay(&mut b, Default::default());
        let n: usize = b.take().batches.iter().flat_map(|b| &b.ops).map(|o| match o { simple_html_ui_core::display_list::Op::Mesh(m) => m.merge().positions.len() / 3, _ => 0 }).sum();
        let e = kinds.entry(kind).or_default();
        e.0 += 1;
        e.1 += n;
    }
    println!("triangles by command (count, triangles): {kinds:?}");
    let t: Vec<f64> = (0..200).map(|_| { let t = Instant::now(); std::hint::black_box(build(&mut doc)); ms(t) }).collect();
    println!("paint into the Godot draw list: {}", Stats(t).line());

    if std::env::var_os("SPIN").is_some() {
        loop { std::hint::black_box(build(&mut doc)); }
    }
    let mut time = 1.0;
    let mut run = |name: &str, doc: &mut HtmlDocument, change: &mut dyn FnMut(&mut HtmlDocument, usize)| {
        let (mut resolve, mut painted) = (vec![], vec![]);
        let (mut last, mut changed) = (Scene::new(), 0);
        for i in 0..330 {
            time += 1.0 / 60.0;
            let t = Instant::now();
            change(doc, i);
            doc.resolve(time);
            let r = ms(t);
            let t = Instant::now();
            let scene = paint(doc, w, h, scale);
            let p = ms(t);
            // Proof that the change reached the picture, not just the DOM.
            if i >= 30 {
                resolve.push(r);
                painted.push(p);
                changed += usize::from(scene != last);
            }
            last = scene;
        }
        println!("{name:28} picture changed in {changed}/300 frames\n{:28} resolve: {}\n{:28} paint:   {}", "", Stats(resolve).line(), "", Stats(painted).line());
    };

    let hp_text = first_text_child(&doc, doc.get_element_by_id("hp-val").unwrap());
    let hp_fill = doc.get_element_by_id("hp-fill").unwrap();
    let slot = doc.query_selector(".slot").unwrap().unwrap();
    let skill = doc.query_selector(".skill").unwrap().unwrap();
    let msg = first_text_child(&doc, doc.query_selector(".qt").unwrap().unwrap());

    run("nothing changed", &mut doc, &mut |_, _| {});
    run("one label text", &mut doc, &mut |d, i| d.mutate().set_node_text(hp_text, &format!("{} / 100", i % 100)));
    run("one flex item text", &mut doc, &mut |d, i| d.mutate().set_node_text(msg, &format!("Задание {i}")));
    run("one bar width (transition)", &mut doc, &mut |d, i| {
        if i % 20 == 0 {
            d.mutate().set_style_property(hp_fill, "width", &format!("{}%", (i * 7) % 100));
        }
    });
    run("one class toggle", &mut doc, &mut |d, i| {
        d.mutate().set_attribute(slot, qual_name!("class"), if i % 2 == 0 { "slot sel" } else { "slot" })
    });
    run("one transform", &mut doc, &mut |d, i| {
        d.mutate().set_style_property(skill, "transform", &format!("translateY({}px)", i % 10))
    });
    let quantities: Vec<_> = doc.query_selector_all(".qty").unwrap().iter().map(|&q| first_text_child(&doc, q)).collect();
    run("40 labels at once", &mut doc, &mut |d, i| {
        let mut m = d.mutate();
        for (n, &q) in quantities.iter().enumerate() {
            m.set_node_text(q, &((i + n) % 100).to_string());
        }
    });
}

fn count(scene: &Scene) {
    let (mut layers, mut clips, mut strokes, mut runs, mut glyphs, mut shadows) = (0, 0, 0, 0, 0, 0);
    let (mut rects, mut paths) = (0, 0);
    let (mut solid, mut gradient, mut image) = (0, 0, 0);
    let (mut depth, mut max_depth) = (0, 0);
    let mut masks = 0;
    for c in &scene.commands {
        match c {
            RenderCommand::PushLayer(_) => { layers += 1; depth += 1 }
            RenderCommand::PushClipLayer(_) => { clips += 1; depth += 1 }
            RenderCommand::PushMaskLayer(_) => { masks += 1; depth += 1 }
            RenderCommand::PopLayer => depth -= 1,
            RenderCommand::Stroke(_) => strokes += 1,
            RenderCommand::GlyphRun(r) => { runs += 1; glyphs += r.glyphs.len() }
            RenderCommand::BoxShadow(_) => shadows += 1,
            RenderCommand::Fill(f) => {
                let els = f.shape.elements();
                let straight = els.iter().all(|e| !matches!(e, PathEl::CurveTo(..) | PathEl::QuadTo(..)));
                if straight && els.len() <= 6 { rects += 1 } else { paths += 1 }
                match f.brush {
                    anyrender::Paint::Solid(_) => solid += 1,
                    anyrender::Paint::Gradient(_) => gradient += 1,
                    _ => image += 1,
                }
            }
        }
        max_depth = max_depth.max(depth);
    }
    println!("commands: {}  layers: {layers}  clips: {clips}  masks: {masks}  max depth: {max_depth}", scene.commands.len());
    println!("fills: {rects} rect + {paths} path ({solid} solid, {gradient} gradient, {image} other)  strokes: {strokes}  shadows: {shadows}  glyph runs: {runs} ({glyphs} glyphs)");
}

/// Lines of text at several sizes. Positions are baseline pen positions in physical pixels.
fn glyphs(font: &str) {
    let sizes = [13.0, 13.5, 16.0, 24.0];
    let mut out = Vec::new();
    for scale in [1.0f32, 2.0] {
        let body: String = sizes.iter().map(|s| format!("<p style='font-size:{s}px'>Здоровье 72/100 — AVATAR fi Wave, съешь ещё</p>")).collect();
        let html = format!("<!DOCTYPE html><style>*{{margin:0}}body{{font-family:'Noto Sans';padding:10px}}p{{line-height:40px}}</style>{body}");
        let (w, h) = ((600.0 * scale) as u32, (200.0 * scale) as u32);
        let mut doc = load(&html, &[font.to_string()], w, h, scale);
        doc.resolve(0.0);
        for c in paint(&mut doc, w, h, scale).commands {
            let RenderCommand::GlyphRun(r) = c else { continue };
            let g: Vec<_> = r.glyphs.iter().map(|g| {
                let p = r.transform * peniko::kurbo::Point::new(g.x as f64, g.y as f64);
                format!("[{},{},{}]", g.id, p.x, p.y)
            }).collect();
            out.push(format!(r#"{{"scale":{scale},"size":{},"skew":{},"glyphs":[{}]}}"#, r.font_size, r.glyph_transform.is_some(), g.join(",")));
        }
    }
    println!("[{}]", out.join(",\n"));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("bench") if args.len() >= 3 => bench(&args[1], &args[2..]),
        Some("glyphs") if args.len() == 2 => glyphs(&args[1]),
        _ => {
            eprintln!("usage: probe bench <page.html> <font.ttf>... | probe glyphs <font.ttf>");
            std::process::exit(2);
        }
    }
}

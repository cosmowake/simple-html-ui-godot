//! Lets pages load stylesheets, images and fonts from the game's files.

use std::sync::{Arc, Mutex};

use blitz_dom::FontContext;
use blitz_traits::net::{NetHandler, NetProvider, Request, Url};
use data_url::DataUrl;
use godot::{classes::{FileAccess, FontFile, Os, ResourceLoader, Texture2D}, prelude::*};
use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use percent_encoding::percent_decode_str;

/// What text looks like if the page does not say. Part of the library, so that they cannot be left
/// out of a game by mistake.
pub const FONTS: [&[u8]; 2] = [include_bytes!("../fonts/NotoSans-Regular.ttf"), include_bytes!("../fonts/NotoSans-Bold.ttf")];

/// `res://ui/hud.html` to `res:///ui/hud.html`. With two slashes a URL parser takes the first
/// folder for a host name, and links like `../x.css` go wrong.
pub fn path_to_url(path: &str) -> Option<Url> {
    let (scheme, rest) = path.split_once("://")?;
    let mut url = Url::parse(&format!("{scheme}:///")).ok()?;
    url.set_path(&format!("/{rest}"));
    Some(url)
}

/// Accepts links like `res://ui/x.png` as well, which is how everybody writes them.
pub fn url_to_path(url: &Url) -> Result<String, String> {
    if !matches!(url.scheme(), "res" | "user") {
        return Err("only res:// and user:// files can be loaded".into());
    }
    let path = format!("{}{}", url.host_str().unwrap_or_default(), url.path());
    let path = percent_decode_str(&path).decode_utf8().map_err(|e| e.to_string())?;
    Ok(format!("{}://{}", url.scheme(), path.trim_start_matches('/')))
}

pub fn read(path: &str) -> Result<Vec<u8>, String> {
    if FileAccess::file_exists(path) {
        return Ok(FileAccess::get_file_as_bytes(path).to_vec());
    }
    // In an exported game, images and fonts that no page names are there only as Godot's resources.
    read_resource(path).ok_or("file not found".into())
}

fn read_resource(path: &str) -> Option<Vec<u8>> {
    if !ResourceLoader::singleton().exists(path) {
        return None;
    }
    let resource = try_load::<Resource>(path).ok()?;
    match resource.try_cast::<Texture2D>() {
        Ok(texture) => {
            let mut image = texture.get_image()?;
            if image.is_compressed() {
                image.decompress();
            }
            Some(image.save_png_to_buffer().to_vec())
        }
        Err(resource) => Some(resource.try_cast::<FontFile>().ok()?.get_data().to_vec()),
    }
}

fn fetch(url: &Url) -> Result<Vec<u8>, String> {
    if url.scheme() == "data" {
        let data = DataUrl::process(url.as_str()).map_err(|e| format!("{e:?}"))?;
        return data.decode_to_vec().map(|(bytes, _)| bytes).map_err(|e| format!("{e:?}"));
    }
    read(&url_to_path(url)?)
}

pub struct FileProvider {
    pub page: String,
    pub files: Arc<Mutex<Vec<String>>>,
}

impl NetProvider for FileProvider {
    fn fetch(&self, _doc_id: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url = request.url;
        let path = url_to_path(&url).unwrap_or_default();
        if !path.is_empty() {
            let mut files = self.files.lock().unwrap();
            if !files.contains(&path) {
                files.push(path.clone());
            }
        }
        match fetch(&url) {
            Ok(bytes) => {
                if path.ends_with(".css") && is_checking() {
                    warn_about_css(&String::from_utf8_lossy(&bytes), &path, 0);
                }
                handler.bytes(url.to_string(), bytes.into());
            }
            Err(e) => {
                let shown: String = url.as_str().chars().take(120).collect();
                let shown = if path.is_empty() { &shown } else { &path };
                godot_error!("HtmlPanel: cannot load {shown}: {e} (used by {})", self.page);
                handler.error(url.to_string(), e);
            }
        }
    }
}

/// Whether to look for mistakes: only while a game is being made.
pub fn is_checking() -> bool {
    Os::singleton().is_debug_build()
}

/// `before` is the number of lines in the file before the stylesheet.
pub fn warn_about_css(css: &str, path: &str, before: u32) {
    for p in simple_html_ui_core::css::problems(css) {
        godot_warn!("{path}:{}: {}", p.line + before, p.message);
    }
}

/// Of dots.
const PASSWORD_FONT: &[u8] = include_bytes!("../fonts/password.ttf");

/// Only fonts that ship with the game, so that pages look the same on every machine.
pub fn font_context() -> FontContext {
    let mut ctx = FontContext {
        source_cache: SourceCache::new_shared(),
        collection: Collection::new(CollectionOptions { shared: false, system_fonts: false }),
    };
    let mut families = vec![];
    for font in FONTS {
        for (id, _) in ctx.collection.register_fonts(Blob::new(Arc::new(font) as _), None) {
            if !families.contains(&id) {
                families.push(id);
            }
        }
    }
    ctx.collection.register_fonts(Blob::new(Arc::new(PASSWORD_FONT) as _), None);
    for generic in [GenericFamily::SansSerif, GenericFamily::Serif, GenericFamily::Monospace, GenericFamily::SystemUi] {
        ctx.collection.append_generic_families(generic, families.iter().copied());
    }
    ctx
}

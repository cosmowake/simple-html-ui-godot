//! Lets pages load stylesheets, images and fonts from the game's files.

use std::sync::Arc;

use blitz_dom::FontContext;
use blitz_traits::net::{NetHandler, NetProvider, Request, Url};
use data_url::DataUrl;
use godot::{classes::FileAccess, prelude::*};
use parley::fontique::{Blob, Collection, CollectionOptions, GenericFamily, SourceCache};
use percent_encoding::percent_decode_str;

const BUNDLED_FONTS: [&str; 2] =
    ["res://addons/hudml/fonts/NotoSans-Regular.ttf", "res://addons/hudml/fonts/NotoSans-Bold.ttf"];

/// `res://ui/hud.html` to `res:///ui/hud.html`. With two slashes a URL parser takes the first
/// folder for a host name, and links like `../x.css` go wrong.
pub fn path_to_url(path: &str) -> Option<Url> {
    let (scheme, rest) = path.split_once("://")?;
    let mut url = Url::parse(&format!("{scheme}:///")).ok()?;
    url.set_path(&format!("/{rest}"));
    Some(url)
}

fn url_to_path(url: &Url) -> Result<String, String> {
    if !matches!(url.scheme(), "res" | "user") || url.host().is_some_and(|h| !h.to_string().is_empty()) {
        return Err("only res:// and user:// files can be loaded".into());
    }
    let path = percent_decode_str(url.path()).decode_utf8().map_err(|e| e.to_string())?;
    Ok(format!("{}://{}", url.scheme(), path.trim_start_matches('/')))
}

pub fn read(path: &str) -> Result<Vec<u8>, String> {
    if !FileAccess::file_exists(path) {
        return Err("file not found".into());
    }
    Ok(FileAccess::get_file_as_bytes(path).to_vec())
}

fn fetch(url: &Url) -> Result<Vec<u8>, String> {
    if url.scheme() == "data" {
        let data = DataUrl::process(url.as_str()).map_err(|e| format!("{e:?}"))?;
        return data.decode_to_vec().map(|(bytes, _)| bytes).map_err(|e| format!("{e:?}"));
    }
    read(&url_to_path(url)?)
}

pub struct FileProvider;

impl NetProvider for FileProvider {
    fn fetch(&self, _doc_id: usize, request: Request, handler: Box<dyn NetHandler>) {
        let url = request.url;
        match fetch(&url) {
            Ok(bytes) => handler.bytes(url.to_string(), bytes.into()),
            Err(e) => {
                let shown: String = url.as_str().chars().take(120).collect();
                godot_error!("HtmlPanel: cannot load {shown}: {e}");
                handler.error(url.to_string(), e);
            }
        }
    }
}

/// Only fonts that ship with the game, so that pages look the same on every machine.
pub fn font_context() -> FontContext {
    let mut ctx = FontContext {
        source_cache: SourceCache::new_shared(),
        collection: Collection::new(CollectionOptions { shared: false, system_fonts: false }),
    };
    let mut families = vec![];
    for path in BUNDLED_FONTS {
        match read(path) {
            Ok(bytes) => {
                for (id, _) in ctx.collection.register_fonts(Blob::new(Arc::new(bytes) as _), None) {
                    if !families.contains(&id) {
                        families.push(id);
                    }
                }
            }
            Err(e) => godot_error!("HtmlPanel: cannot load the font {path}: {e}"),
        }
    }
    for generic in [GenericFamily::SansSerif, GenericFamily::Serif, GenericFamily::Monospace, GenericFamily::SystemUi] {
        ctx.collection.append_generic_families(generic, families.iter().copied());
    }
    ctx
}

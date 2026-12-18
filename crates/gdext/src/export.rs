//! Puts pages into exported games: Godot leaves out files that it does not know, and keeps images
//! and fonts only in a form of its own.

use std::collections::BTreeSet;

use godot::{
    classes::{editor_export_preset::ExportFilter, DirAccess, EditorExportPlugin, EditorPlugin, FileAccess, IEditorExportPlugin, IEditorPlugin},
    prelude::*,
};
use simple_html_ui_core::refs::refs;

use crate::files;

/// Godot turns this on by itself.
#[derive(GodotClass)]
#[class(tool, init, base = EditorPlugin, internal)]
struct SimpleHtmlUiEditorPlugin {
    export: Option<Gd<SimpleHtmlUiExportPlugin>>,
    base: Base<EditorPlugin>,
}

#[godot_api]
impl IEditorPlugin for SimpleHtmlUiEditorPlugin {
    fn enter_tree(&mut self) {
        let plugin = SimpleHtmlUiExportPlugin::new_gd();
        self.base_mut().add_export_plugin(&plugin);
        self.export = Some(plugin);
    }

    fn exit_tree(&mut self) {
        if let Some(plugin) = self.export.take() {
            self.base_mut().remove_export_plugin(&plugin);
        }
    }
}

#[derive(GodotClass)]
#[class(tool, init, base = EditorExportPlugin, internal)]
struct SimpleHtmlUiExportPlugin {
    base: Base<EditorExportPlugin>,
}

#[godot_api]
impl IEditorExportPlugin for SimpleHtmlUiExportPlugin {
    fn get_name(&self) -> GString {
        "Simple HTML UI".into()
    }

    // Required, but never called: this plugin customizes nothing.
    fn customize_resource(&mut self, _resource: Gd<Resource>, _path: GString) -> Option<Gd<Resource>> {
        None
    }

    fn customize_scene(&mut self, _scene: Gd<Node>, _path: GString) -> Option<Gd<Node>> {
        None
    }

    fn get_customization_configuration_hash(&self) -> u64 {
        0
    }

    fn export_begin(&mut self, features: PackedStringArray, _is_debug: bool, _path: GString, _flags: u32) {
        let preset = self.base().get_export_preset();
        if preset.as_ref().is_some_and(|p| p.get_export_filter() == ExportFilter::EXPORT_SELECTED_SCENES) {
            godot_error!("Simple HTML UI: the game will not work, because Godot leaves all GDExtensions out of games \
                exported with \"Export selected scenes\". Choose another Export Mode.");
        }
        let mut pages = vec![];
        find_pages("res://", &mut pages);
        let excluded = preset.map(|p| p.get_exclude_filter().to_string()).unwrap_or_default();
        let is_excluded = |path: &str| {
            let path = GString::from(path.trim_start_matches("res://"));
            excluded.split(',').any(|f| !f.trim().is_empty() && path.matchn_glob(f.trim()))
        };
        let mut all = BTreeSet::new();
        for page in pages.into_iter().filter(|p| !is_excluded(p)) {
            let (Ok(bytes), Some(url)) = (files::read(&page), files::path_to_url(&page)) else { continue };
            let named = refs(&String::from_utf8_lossy(&bytes));
            all.extend(named.iter().filter_map(|name| files::url_to_path(&url.join(name).ok()?).ok()));
            all.insert(page);
        }
        for path in all {
            if FileAccess::file_exists(&path) && !is_excluded(&path) {
                self.base_mut().add_file(&path, &FileAccess::get_file_as_bytes(&path), false);
            }
        }
        if features.contains("web") {
            // Games for the web have no native code: there a browser shows the pages.
            let script = FileAccess::get_file_as_bytes("res://addons/simple_html_ui/web/simple_html_ui.js");
            let forms = PackedByteArray::from(include_bytes!("forms.css").as_slice());
            let [regular, bold] = files::FONTS.map(PackedByteArray::from);
            for (name, bytes) in [("simple_html_ui.js", script), ("forms.css", forms), ("NotoSans-Regular.ttf", regular), ("NotoSans-Bold.ttf", bold)] {
                self.base_mut().add_file(&format!("res://addons/simple_html_ui/web/{name}"), &bytes, false);
            }
        }
    }
}

fn find_pages(folder: &str, found: &mut Vec<String>) {
    if FileAccess::file_exists(&format!("{folder}.gdignore")) {
        return;
    }
    for name in DirAccess::get_files_at(folder).as_slice() {
        let name = name.to_string();
        if [".html", ".htm", ".css"].iter().any(|end| name.ends_with(end)) {
            found.push(format!("{folder}{name}"));
        }
    }
    for name in DirAccess::get_directories_at(folder).as_slice() {
        if !name.to_string().starts_with('.') {
            find_pages(&format!("{folder}{name}/"), found);
        }
    }
}

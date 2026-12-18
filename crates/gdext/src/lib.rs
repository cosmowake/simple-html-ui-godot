use godot::prelude::*;

mod element;
mod emitter;
mod export;
mod files;
mod focus;
mod forms;
mod input;
mod keys;
mod panel;
mod shell;

struct SimpleHtmlUiExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SimpleHtmlUiExtension {}

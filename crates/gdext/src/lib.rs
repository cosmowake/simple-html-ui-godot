use godot::prelude::*;

mod element;
mod emitter;
mod export;
mod files;
mod focus;
mod input;
mod keys;
mod panel;
mod shell;

struct HudmlExtension;

#[gdextension]
unsafe impl ExtensionLibrary for HudmlExtension {}

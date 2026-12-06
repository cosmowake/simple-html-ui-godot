use godot::prelude::*;

mod element;
mod emitter;
mod files;
mod panel;

struct HudmlExtension;

#[gdextension]
unsafe impl ExtensionLibrary for HudmlExtension {}

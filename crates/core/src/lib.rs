//! Turns Blitz paint commands into a short list of draw operations for Godot.
//! Knows nothing about Godot itself, so it can be tested without it.

pub mod css;
pub mod display_list;
mod geometry;
mod paint;
mod raster;
pub mod refs;
mod scene_builder;

pub use scene_builder::SceneBuilder;

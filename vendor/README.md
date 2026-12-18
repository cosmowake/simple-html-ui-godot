# vendor

`blitz-dom` is [blitz-dom](https://crates.io/crates/blitz-dom) 0.3.0-beta.6 (MIT or Apache-2.0) with a few changes, all
marked `Simple HTML UI`:

- `src/node/node.rs`: parts of a list that are scrolled out of sight do not catch clicks;
- `src/document.rs`: scrolling a box does not move its own rectangle;
- `src/stylo/dom.rs`: `:focus-visible` works;
- `src/layout/ellipsis.rs`, `src/node/text.rs`, `src/layout/inline/build.rs`: `text-overflow: ellipsis` works;
- `src/url.rs`: links can be full Godot paths, like `res://ui/x.png`.

When Blitz is updated: check which of these it still needs. If none, remove this folder and `[patch.crates-io]` in
`Cargo.toml`.

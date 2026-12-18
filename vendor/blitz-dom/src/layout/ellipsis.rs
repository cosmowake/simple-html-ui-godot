//! Simple HTML UI: `text-overflow: ellipsis`, for lines that only have text in them.

use blitz_traits::node_id::NodeId;
use parley::{Layout, WhiteSpaceCollapse};
use style::values::{computed::Overflow, specified::text::TextOverflowSide};
use stylo_taffy::CopyStyleGetters;

use crate::{BaseDocument, node::TextBrush, stylo_to_parley};

const ELLIPSIS: &str = "\u{2026}";

impl BaseDocument {
    /// Shortens lines that are too long. To be called before painting. Returns what to give to
    /// `restore_lines` afterwards: everything else needs to know the real text.
    pub fn shorten_lines(&mut self) -> Vec<NodeId> {
        let wanted: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, node)| node.flags.is_inline_root() && node.flags.is_in_document())
            .filter(|(_, node)| {
                node.element_data().is_some_and(|el| el.inline_layout_data.is_some())
                    && node.primary_styles().is_some_and(|s| {
                        s.clone_overflow_x() != Overflow::Visible
                            && s.slow_clone_text_overflow().second == TextOverflowSide::Ellipsis
                    })
            })
            .map(|(id, _)| id)
            .collect();
        wanted.into_iter().filter(|&id| self.shorten_line(id)).collect()
    }

    pub fn restore_lines(&mut self, shortened: Vec<NodeId>) {
        for id in shortened {
            self.swap_line(id);
        }
    }

    fn swap_line(&mut self, id: NodeId) {
        if let Some(text) = self.nodes[id].element_data_mut().and_then(|el| el.inline_layout_data.as_mut())
            && let Some((_, Some(short))) = &mut text.shortened
        {
            std::mem::swap(&mut text.layout, short);
        }
    }

    /// False if it does not need to be.
    fn shorten_line(&mut self, id: NodeId) -> bool {
        let width = self.nodes[id].final_layout().content_box_width() * self.viewport.scale();
        let text = self.nodes[id].element_data().and_then(|el| el.inline_layout_data.as_ref());
        let known = text.and_then(|t| t.shortened.as_ref()).filter(|(at, _)| *at == width);
        let is_short = match known {
            Some((_, short)) => short.is_some(),
            None => {
                let short = self.shortened(id, width);
                let is_short = short.is_some();
                if let Some(text) = self.nodes[id].element_data_mut().and_then(|el| el.inline_layout_data.as_mut()) {
                    text.shortened = Some((width, short));
                }
                is_short
            }
        };
        if is_short {
            self.swap_line(id);
        }
        is_short
    }

    fn shortened(&mut self, id: NodeId, width: f32) -> Option<Layout<TextBrush>> {
        let nodes = &self.nodes;
        let text = nodes[id].element_data()?.inline_layout_data.as_ref()?;
        let line = text.layout.get(0)?;
        let is_long = text.layout.width() > width + 0.5;
        if !is_long || text.layout.len() > 1 || text.layout.is_rtl() || text.layout.inline_boxes().next().is_some() {
            return None;
        }
        let style = |node: NodeId| {
            let styles = nodes[node].primary_styles()?;
            let mut style = stylo_to_parley::style(node, &styles);
            style.white_space_collapse = WhiteSpaceCollapse::Preserve;
            Some(style)
        };
        let mut font_ctx = self.font_ctx.lock().unwrap();
        let scale = self.viewport.scale();
        let mut dots = self.layout_ctx.tree_builder(&mut font_ctx, scale, true, &style(id)?);
        dots.push_text(ELLIPSIS);
        let (mut dots, _) = dots.build();
        dots.break_all_lines(None);
        let room = width - dots.full_width();

        // Which element each piece of text that fits belongs to.
        let mut pieces: Vec<(NodeId, String)> = vec![];
        let mut end = 0.0;
        'line: for run in line.runs() {
            for cluster in run.clusters() {
                end += cluster.advance();
                // As in browsers, the first character always stays.
                if end > room && !pieces.is_empty() {
                    break 'line;
                }
                let node = cluster.style().brush.id;
                let characters = &text.text[cluster.text_range()];
                match pieces.last_mut() {
                    Some((last, piece)) if *last == node => piece.push_str(characters),
                    _ => pieces.push((node, characters.into())),
                }
            }
        }
        let mut builder = self.layout_ctx.tree_builder(&mut font_ctx, scale, true, &style(id)?);
        for (node, piece) in &pieces {
            builder.push_style_span(style(*node)?);
            builder.push_text(piece);
            builder.pop_style_span();
        }
        builder.push_text(ELLIPSIS);
        let (mut layout, _) = builder.build();
        layout.break_all_lines(None);
        Some(layout)
    }
}

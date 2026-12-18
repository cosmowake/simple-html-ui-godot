//! Which elements can have the focus, and which is next.

use blitz_dom::{BaseDocument, BoundingRect, CopyStyleGetters, LocalName, NodeId};
use style::{computed_values::visibility, values::computed::Overflow};

#[derive(Clone, Copy)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

pub fn outward(doc: &BaseDocument, node: NodeId) -> impl Iterator<Item = NodeId> {
    std::iter::successors(Some(node), |&n| doc.get_node(n)?.parent)
}

fn has_attr(doc: &BaseDocument, node: NodeId, name: &str) -> bool {
    doc.get_node(node).is_some_and(|n| n.attr(LocalName::from(name)).is_some())
}

/// Whether it is something like a button that is switched off.
pub fn is_disabled(doc: &BaseDocument, node: NodeId) -> bool {
    let tag = doc.get_node(node).and_then(|n| n.element_data()).map(|e| &*e.name.local);
    matches!(tag, Some("button" | "input" | "option" | "select" | "textarea")) && has_attr(doc, node, "disabled")
}

/// False if nobody can see it, even after scrolling.
pub fn is_shown(doc: &BaseDocument, node: NodeId) -> bool {
    let visible = doc
        .get_node(node)
        .and_then(|n| n.primary_styles().map(|s| s.clone_visibility() == visibility::T::Visible));
    // Inside `display: none` there are no styles, or old ones.
    visible == Some(true)
        && outward(doc, node)
            .filter_map(|n| doc.get_node(n))
            .all(|n| !n.is_element() || n.primary_styles().is_some_and(|s| !s.clone_display().is_none()))
}

/// Everything that can have the focus, in the order of the Tab key.
pub fn focusable(doc: &BaseDocument) -> Vec<NodeId> {
    let all = doc.query_selector_all("a[href], button, input, select, textarea, summary, [tabindex]").unwrap_or_default();
    let mut found: Vec<(i32, NodeId)> = all
        .into_iter()
        .filter(|&n| {
            let hidden = doc.get_node(n).and_then(|n| n.attr(LocalName::from("type"))) == Some("hidden");
            !hidden && !is_disabled(doc, n) && !outward(doc, n).any(|n| has_attr(doc, n, "inert")) && is_shown(doc, n)
        })
        .map(|n| (doc.get_node(n).and_then(|n| n.attr(LocalName::from("tabindex"))?.trim().parse().ok()).unwrap_or(0), n))
        .filter(|&(index, _)| index >= 0)
        .collect();
    found.sort_by_key(|&(index, _)| if index == 0 { i32::MAX } else { index });
    found.into_iter().map(|(_, n)| n).collect()
}

/// Turned so that the direction is along the first axis: where it starts and ends there, and then
/// on the other one.
fn turned(r: BoundingRect, direction: Direction) -> [f64; 4] {
    let (x, y, right, bottom) = (r.x, r.y, r.x + r.width, r.y + r.height);
    match direction {
        Direction::Right => [x, right, y, bottom],
        Direction::Left => [-right, -x, y, bottom],
        Direction::Down => [y, bottom, x, right],
        Direction::Up => [-bottom, -y, x, right],
    }
}

/// Whether all of it is scrolled out of sight, or cut off, in a box that `from` is not in.
fn is_cut_off(doc: &BaseDocument, node: NodeId, rect: BoundingRect, from: NodeId) -> bool {
    let around: Vec<NodeId> = outward(doc, from).collect();
    outward(doc, node).skip(1).filter(|n| !around.contains(n)).any(|n| {
        let clips = doc
            .get_node(n)
            .and_then(|n| n.primary_styles().map(|s| s.clone_overflow_x() != Overflow::Visible || s.clone_overflow_y() != Overflow::Visible));
        clips == Some(true)
            && doc.get_client_bounding_rect(n).is_some_and(|view| {
                rect.x >= view.x + view.width || rect.x + rect.width <= view.x || rect.y >= view.y + view.height || rect.y + rect.height <= view.y
            })
    })
}

/// The nearest one in this direction. Something straight ahead is better than something nearer that is
/// off to the side.
pub fn neighbor(doc: &BaseDocument, all: &[NodeId], from: NodeId, direction: Direction) -> Option<NodeId> {
    let [start, end, low, high] = turned(doc.get_client_bounding_rect(from)?, direction);
    let score = |&node: &NodeId| {
        let rect = doc.get_client_bounding_rect(node)?;
        let [s, e, l, h] = turned(rect, direction);
        if node == from || s <= start + 0.5 || e <= end + 0.5 || is_cut_off(doc, node, rect, from) {
            return None;
        }
        let ahead = (s - end).max(0.0);
        let aside = (l - high).max(low - h).max(0.0);
        let off_center = (l + h - low - high).abs() / 2.0;
        Some((aside > 0.0, ahead + 2.0 * aside + 0.01 * off_center, node))
    };
    all.iter().filter_map(score).min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|(_, _, node)| node)
}

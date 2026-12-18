//! Form controls that Blitz does not have: sliders, lists to choose from, hints in empty fields, and
//! undo. What they look like is in `forms.css`.

use std::time::{Duration, Instant};

use blitz_dom::{BaseDocument, LocalName, NodeId, QualName, node::TextBrush, ns};
use blitz_html::HtmlDocument;
use parley::{PlainEditor, StyleProperty};

use crate::{
    element::attr_name,
    focus::{is_disabled, outward},
};

pub fn tag(doc: &BaseDocument, node: NodeId) -> &str {
    doc.get_node(node).and_then(|n| n.element_data()).map_or("", |e| &e.name.local)
}

pub fn attr<'a>(doc: &'a BaseDocument, node: NodeId, name: &str) -> Option<&'a str> {
    doc.get_node(node)?.attr(LocalName::from(name))
}

/// The nearest element of this kind, starting with the node and going outward.
pub fn closest(doc: &BaseDocument, node: NodeId, name: &str) -> Option<NodeId> {
    outward(doc, node).find(|&n| tag(doc, n) == name)
}

fn child(doc: &BaseDocument, node: NodeId, name: &str) -> Option<NodeId> {
    doc.get_node(node)?.children.iter().copied().find(|&n| tag(doc, n) == name)
}

fn create(doc: &mut HtmlDocument, name: &str) -> NodeId {
    doc.mutate().create_element(QualName::new(None, ns!(html), LocalName::from(name)), vec![])
}

// Sliders

pub struct Range {
    min: f64,
    max: f64,
    step: f64,
    pub value: f64,
}

/// None if it is not a slider.
pub fn range(doc: &BaseDocument, node: NodeId) -> Option<Range> {
    if tag(doc, node) != "input" || attr(doc, node, "type") != Some("range") {
        return None;
    }
    let number = |name: &str| attr(doc, node, name).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
    let min = number("min").unwrap_or(0.0);
    let max = number("max").unwrap_or(100.0).max(min);
    let step = number("step").filter(|&s| s > 0.0).unwrap_or(1.0);
    let step = if attr(doc, node, "step") == Some("any") { 0.0 } else { step };
    let range = Range { min, max, step, value: 0.0 };
    let value = range.nearest(number("value").unwrap_or((min + max) / 2.0));
    Some(Range { value, ..range })
}

impl Range {
    /// The nearest value that it can have.
    fn nearest(&self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        if self.step == 0.0 {
            return value;
        }
        let last = ((self.max - self.min) / self.step + 1e-9).floor();
        let value = self.min + ((value - self.min) / self.step).round().min(last) * self.step;
        (value * 1e9).round() / 1e9
    }

    /// From 0 to 1.
    pub fn fraction(&self) -> f64 {
        if self.max > self.min { (self.value - self.min) / (self.max - self.min) } else { 0.0 }
    }

    pub fn at_fraction(&self, fraction: f64) -> f64 {
        self.nearest(self.min + (self.max - self.min) * fraction)
    }

    /// After a press of an arrow key. At least a twentieth: there are gamepads without key repeat.
    pub fn nudged(&self, sign: f64) -> f64 {
        let step = self.step.max((self.max - self.min) / 20.0);
        let to = self.nearest(self.value + sign * step);
        if to == self.value { self.nearest(self.value + sign * self.step) } else { to }
    }
}

/// Where on a slider this is, from 0 to 1 or beyond. Its knob is under the mouse.
pub fn fraction_at(doc: &BaseDocument, node: NodeId, x: f64) -> Option<f64> {
    let rect = doc.get_client_bounding_rect(node)?;
    let knob = doc.get_node(node)?.after().and_then(|n| doc.get_node(n)).map_or(0.0, |n| f64::from(n.final_layout().size.width));
    Some((x - rect.x - knob / 2.0) / (rect.width - knob).max(1.0))
}

// Lists

pub fn options(doc: &BaseDocument, select: NodeId) -> Vec<NodeId> {
    doc.query_selector_all_in(select, "option").unwrap_or_default().to_vec()
}

pub fn chosen(doc: &BaseDocument, select: NodeId) -> Option<NodeId> {
    let all = options(doc, select);
    let marked = all.iter().rev().find(|&&n| attr(doc, n, "selected").is_some());
    marked.or_else(|| all.iter().find(|&&n| !is_disabled(doc, n))).copied()
}

pub fn option_value(doc: &BaseDocument, option: NodeId) -> String {
    let text = || doc.get_node(option).map(|n| n.text_content().trim().to_owned()).unwrap_or_default();
    attr(doc, option, "value").map_or_else(text, str::to_owned)
}

pub fn choose(doc: &mut HtmlDocument, select: NodeId, option: NodeId) {
    for other in options(doc, select) {
        doc.mutate().clear_attribute(other, attr_name("selected"));
    }
    doc.mutate().set_attribute(option, attr_name("selected"), "");
    show_chosen(doc, select);
}

/// Chooses by value. Does nothing if there is no such option.
pub fn choose_value(doc: &mut HtmlDocument, select: NodeId, value: &str) {
    let found = options(doc, select).into_iter().find(|&n| option_value(doc, n) == value);
    if let Some(option) = found {
        choose(doc, select, option);
    }
}

fn show_chosen(doc: &mut HtmlDocument, select: NodeId) {
    let text = chosen(doc, select).and_then(|n| doc.get_node(n)).map(|n| n.text_content().trim().to_owned()).unwrap_or_default();
    let Some(label) = child(doc, select, "select-value") else { return };
    let mut m = doc.mutate();
    m.remove_and_drop_all_children(label);
    let text = m.create_text_node(&text);
    m.append_children(label, &[text]);
}

/// Puts the options of a list into a box of their own, which can then be shown over the page.
fn set_up(doc: &mut HtmlDocument, select: NodeId) {
    let Some(node) = doc.get_node(select) else { return };
    let loose: Vec<NodeId> = node.children.iter().copied().filter(|&n| matches!(tag(doc, n), "option" | "optgroup")).collect();
    let list = child(doc, select, "select-list").unwrap_or_else(|| {
        let parts = [create(doc, "select-value"), create(doc, "select-list")];
        doc.mutate().append_children(select, &parts);
        parts[1]
    });
    doc.mutate().append_children(list, &loose);
    show_chosen(doc, select);
}

/// Puts an open list next to what it belongs to, where there is room in the view.
pub fn place_list(doc: &mut HtmlDocument, select: NodeId, view: (f64, f64), resolve: impl Fn(&mut HtmlDocument)) {
    let Some(list) = child(doc, select, "select-list") else { return };
    let Some(rect) = doc.get_client_bounding_rect(select) else { return };
    let set = |doc: &mut HtmlDocument, name: &str, value: f64| doc.mutate().set_style_property(list, name, &format!("{value}px"));
    doc.mutate().remove_style_property(list, "max-height");
    set(doc, "min-width", rect.width);
    set(doc, "left", 0.0);
    set(doc, "top", 0.0);
    resolve(doc);
    // Not always the corner of the page: something around it may be transformed.
    let Some(zero) = doc.get_client_bounding_rect(list) else { return };
    let (above, below) = (rect.y, view.1 - rect.y - rect.height);
    let up = zero.height > below && above > below;
    let height = zero.height.min(if up { above } else { below }).max(0.0);
    if height < zero.height {
        set(doc, "max-height", height);
    }
    let top = if up { rect.y - height } else { rect.y + rect.height };
    set(doc, "left", rect.x.min(view.0 - zero.width).max(0.0) - zero.x);
    set(doc, "top", top - zero.y);
    resolve(doc);
}

// Upkeep

/// Takes a while, so it should not be done every time that something changes.
pub fn has_any(doc: &BaseDocument) -> bool {
    doc.query_selector("input[type=range], input[placeholder], textarea[placeholder], select").is_ok_and(|found| found.is_some())
}

/// To be called before every layout: pages can get new controls, and new values, at any time.
/// `set_value` is called with how far sliders are.
pub fn update(doc: &mut HtmlDocument, mut is_new: impl FnMut(NodeId, &str) -> bool) {
    let found = doc.query_selector_all("input[type=range], select > option, select > optgroup").unwrap_or_default();
    for node in found {
        if let Some(range) = range(doc, node) {
            let value = range.fraction().to_string();
            if is_new(node, &value) {
                doc.mutate().set_style_property(node, "--value", &value);
            }
        } else if let Some(select) = doc.get_node(node).and_then(|n| n.parent).filter(|&n| tag(doc, n) == "select") {
            set_up(doc, select);
        }
    }
}

/// Puts hints into empty fields, and dots where text is cut off, for as long as `draw` takes.
pub fn with_stand_ins(doc: &mut HtmlDocument, has_forms: bool, draw: impl FnOnce(&mut HtmlDocument)) {
    let mut hints: Vec<(NodeId, PlainEditor<TextBrush>)> = vec![];
    let fields = if has_forms { doc.query_selector_all("input[placeholder], textarea[placeholder]").unwrap_or_default() } else { Default::default() };
    for node in fields {
        let Some(element) = doc.get_node(node) else { continue };
        let Some(field) = element.element_data().and_then(|e| e.text_input_data()) else { continue };
        if !field.editor.raw_text().is_empty() {
            continue;
        }
        let text = attr(doc, node, "placeholder").unwrap_or_default().to_owned();
        let width = field.is_multiline.then(|| element.final_layout().content_box_width() * field.editor.get_scale());
        let color = TextBrush { id: element.before().unwrap_or(node) };
        doc.with_text_input(node, |field| {
            let mut hint = PlainEditor::new(16.0);
            hint.set_scale(field.editor.get_scale());
            *hint.edit_styles() = field.editor.get_styles().clone();
            hint.edit_styles().insert(StyleProperty::Brush(color));
            hint.set_width(width);
            hint.set_text(&text);
            hint.refresh_layout(field.font_cx, field.layout_cx);
            std::mem::swap(field.editor, &mut hint);
            hints.push((node, hint));
        });
    }
    let shortened = doc.shorten_lines();
    draw(doc);
    doc.restore_lines(shortened);
    for (node, mut real) in hints {
        doc.with_text_input(node, |field| std::mem::swap(field.editor, &mut real));
    }
}

// Undo

/// A text, and where the caret was in it.
type Snapshot = (String, usize);

#[derive(Default)]
pub struct History {
    past: Vec<Snapshot>,
    future: Vec<Snapshot>,
    /// When something was last typed (true) or deleted, a character at a time.
    last: Option<(Instant, bool)>,
}

impl History {
    pub fn changed(&mut self, before: Snapshot, after: &str) {
        let grew = after.chars().count() as i64 - before.0.chars().count() as i64;
        let now = Instant::now();
        let goes_on = grew.abs() == 1 && self.last.is_some_and(|(at, typed)| typed == (grew > 0) && now - at < Duration::from_secs(1));
        if !goes_on {
            self.past.push(before);
        }
        self.future.clear();
        self.last = (grew.abs() == 1).then_some((now, grew > 0));
    }

    /// What to go back to, or forward.
    pub fn step(&mut self, now: Snapshot, back: bool) -> Option<Snapshot> {
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        let snapshot = from.pop()?;
        to.push(now);
        self.last = None;
        Some(snapshot)
    }
}

pub fn snapshot(doc: &BaseDocument, node: NodeId) -> Option<Snapshot> {
    let editor = &doc.get_node(node)?.element_data()?.text_input_data()?.editor;
    Some((editor.text().to_string(), editor.raw_selection().focus().index()))
}

pub fn restore(doc: &mut HtmlDocument, node: NodeId, (text, caret): &Snapshot) {
    doc.with_text_input(node, |mut field| {
        field.editor.set_text(text);
        field.move_to_byte(*caret);
    });
}

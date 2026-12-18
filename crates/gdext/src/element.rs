use blitz_dom::{
    BaseDocument, BoundingRect, HtmlParserProvider, LocalName, NodeId, QualName, ScrollBehavior, ScrollLogicalPosition, ns,
};
use blitz_html::{HtmlDocument, HtmlProvider};
use godot::{obj::InstanceId, prelude::*};

use crate::{files, forms, panel::HtmlPanel};

/// A link to one element of a page; games use a script around it, `HtmlElement`. Safe to keep: once the element or its page is gone, reading
/// gives empty values and writing does nothing.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted, rename = HtmlElementNative, internal)]
pub struct HtmlElement {
    panel: InstanceId,
    page: usize,
    node: NodeId,

    #[var(get = get_id, no_set)]
    id: PhantomVar<GString>,
    #[var(get = get_tag, no_set)]
    tag: PhantomVar<GString>,
    #[var(get = get_text, set = set_text)]
    text: PhantomVar<GString>,
}

pub fn attr_name(name: &str) -> QualName {
    QualName::new(None, ns!(), LocalName::from(name))
}

impl HtmlElement {
    pub fn create(panel: InstanceId, page: usize, node: NodeId) -> Gd<Self> {
        Gd::from_object(Self {
            panel,
            page,
            node,
            id: PhantomVar::default(),
            tag: PhantomVar::default(),
            text: PhantomVar::default(),
        })
    }

    fn panel(&self) -> Option<Gd<HtmlPanel>> {
        Gd::try_from_instance_id(self.panel).ok()
    }

    fn read<R>(&self, f: impl FnOnce(&BaseDocument) -> Option<R>) -> Option<R> {
        let panel = self.panel()?;
        let panel = panel.bind();
        let doc = panel.document(self.page)?;
        doc.get_node(self.node)?;
        f(doc)
    }

    fn write(&self, f: impl FnOnce(&mut HtmlDocument)) {
        let Some(mut panel) = self.panel() else { return };
        let mut panel = panel.bind_mut();
        let Some(doc) = panel.document_mut(self.page) else { return };
        if doc.get_node(self.node).is_none() {
            return;
        }
        f(doc);
        panel.wake();
    }

    /// There may be new sliders and so on.
    fn look_for_forms(&self) {
        if let Some(mut panel) = self.panel()
            && let Some(page) = panel.bind_mut().page_mut(self.page)
        {
            page.has_forms = None;
        }
    }

    /// Works on an up-to-date layout.
    fn with_layout<R>(&self, f: impl FnOnce(&mut HtmlDocument) -> R) -> Option<R> {
        let mut panel = self.panel()?;
        let mut panel = panel.bind_mut();
        let page = panel.page_mut(self.page)?;
        page.doc.get_node(self.node)?;
        page.resolve();
        Some(f(&mut page.doc))
    }

    fn find<R>(&self, selector: &GString, f: impl FnOnce(&BaseDocument, &str) -> Result<R, ()>) -> Option<R> {
        match self.read(|doc| Some(f(doc, &selector.to_string())))? {
            Ok(found) => Some(found),
            Err(()) => {
                godot_error!("HtmlElement: bad selector: {selector}");
                None
            }
        }
    }

    fn forget_styles(&self) {
        if let Some(mut panel) = self.panel() {
            panel.bind_mut().forget_styles(self.node);
        }
    }

    fn forget_undo(&self) {
        if let Some(mut panel) = self.panel() {
            panel.bind_mut().input.forget_undo(self.node);
        }
    }

    fn link(&self, node: NodeId) -> Gd<Self> {
        Self::create(self.panel, self.page, node)
    }

    fn attr(&self, name: &str) -> Option<String> {
        self.read(|doc| doc.get_node(self.node)?.attr(LocalName::from(name)).map(str::to_owned))
    }

    fn classes(&self) -> Vec<String> {
        self.attr("class").unwrap_or_default().split_whitespace().map(str::to_owned).collect()
    }

    fn set_classes(&self, classes: &[String]) {
        self.set_attr("class".into(), (&classes.join(" ")).into());
    }
}

#[godot_api]
impl HtmlElement {
    #[func]
    fn get_id(&self) -> GString {
        self.get_attr("id".into())
    }

    #[func]
    fn get_tag(&self) -> GString {
        let tag = self.read(|doc| Some(doc.get_node(self.node)?.element_data()?.name.local.to_string()));
        (&tag.unwrap_or_default()).into()
    }

    #[func]
    fn get_text(&self) -> GString {
        let text = self.read(|doc| Some(doc.get_node(self.node)?.text_content()));
        (&text.unwrap_or_default()).into()
    }

    /// Replaces everything inside the element.
    #[func]
    fn set_text(&self, text: GString) {
        let text = text.to_string();
        let children = self.read(|doc| {
            let children = doc.get_node(self.node)?.children.clone();
            // A single text node can be updated in place, without touching the tree.
            let only = (children.len() == 1).then(|| children[0]).filter(|&id| doc.get_node(id).is_some_and(|n| n.text_data().is_some()));
            let unchanged = only.is_some_and(|id| doc.get_node(id).is_some_and(|n| n.text_content() == text));
            Some((only, unchanged))
        });
        match children {
            None | Some((_, true)) => {}
            Some((Some(node), _)) => self.write(|doc| doc.mutate().set_node_text(node, &text)),
            Some((None, _)) => self.write(|doc| {
                let mut m = doc.mutate();
                m.remove_and_drop_all_children(self.node);
                let node = m.create_text_node(&text);
                m.append_children(self.node, &[node]);
            }),
        }
    }

    #[func]
    fn get_attr(&self, name: GString) -> GString {
        (&self.attr(&name.to_string()).unwrap_or_default()).into()
    }

    #[func]
    fn set_attr(&self, name: GString, value: GString) {
        let (name, value) = (name.to_string(), value.to_string());
        if self.attr(&name).as_deref() != Some(&value) {
            if name == "style" {
                self.forget_styles();
            }
            if name == "value" {
                self.forget_undo();
            }
            if name == "type" || name == "placeholder" {
                self.look_for_forms();
            }
            self.write(|doc| doc.mutate().set_attribute(self.node, attr_name(&name), &value));
        }
    }

    #[func]
    fn remove_attr(&self, name: GString) {
        let name = name.to_string();
        if self.attr(&name).is_some() {
            if name == "style" {
                self.forget_styles();
            }
            self.write(|doc| doc.mutate().clear_attribute(self.node, attr_name(&name)));
        }
    }

    #[func]
    fn has_class(&self, name: GString) -> bool {
        self.classes().contains(&name.to_string())
    }

    #[func]
    fn add_class(&self, name: GString) {
        let mut classes = self.classes();
        if !classes.contains(&name.to_string()) {
            classes.push(name.to_string());
            self.set_classes(&classes);
        }
    }

    #[func]
    fn remove_class(&self, name: GString) {
        let mut classes = self.classes();
        classes.retain(|c| *c != name.to_string());
        self.set_classes(&classes);
    }

    #[func]
    fn toggle_class(&self, name: GString) {
        if self.has_class(name.clone()) { self.remove_class(name) } else { self.add_class(name) }
    }

    #[func]
    fn set_style(&self, name: GString, value: GString) {
        let (name, value) = (name.to_string(), value.to_string());
        let Some(mut panel) = self.panel().filter(|_| self.is_valid()) else { return };
        if !panel.bind_mut().style_is_new(self.node, &name, &value) {
            return;
        }
        if files::is_checking() {
            for p in simple_html_ui_core::css::problems(&format!("a {{ {name}: {value} }}")) {
                godot_warn!("HtmlElement.set_style: {}", p.message);
            }
        }
        self.write(|doc| doc.mutate().set_style_property(self.node, &name, &value));
    }

    #[func]
    fn remove_style(&self, name: GString) {
        self.forget_styles();
        self.write(|doc| doc.mutate().remove_style_property(self.node, &name.to_string()));
    }

    /// Replaces everything inside the element.
    #[func]
    fn set_inner_html(&self, html: GString) {
        self.look_for_forms();
        self.write(|doc| doc.mutate().set_inner_html(self.node, &html.to_string()));
    }

    /// Adds to what is inside the element.
    #[func]
    fn append_html(&self, html: GString) {
        self.look_for_forms();
        self.write(|doc| HtmlProvider.parse_inner_html(&mut doc.mutate(), self.node, &html.to_string()));
    }

    /// Takes the element out of the page for good.
    #[func]
    fn remove(&self) {
        self.write(|doc| {
            doc.mutate().remove_and_drop_node(self.node);
        });
    }

    /// False once the element or its page is gone.
    #[func]
    fn is_valid(&self) -> bool {
        self.read(|_| Some(())).is_some()
    }

    /// Different for every element of a page.
    #[func]
    fn get_key(&self) -> i64 {
        self.node.as_u64() as i64
    }

    #[func]
    fn has_attr(&self, name: GString) -> bool {
        self.attr(&name.to_string()).is_some()
    }

    #[func]
    fn query(&self, selector: GString) -> Option<Gd<Self>> {
        let found = self.find(&selector, |doc, s| doc.query_selector_in(self.node, s).map_err(drop))??;
        Some(self.link(found))
    }

    #[func]
    fn query_all(&self, selector: GString) -> Array<Gd<Self>> {
        let found = self.find(&selector, |doc, s| doc.query_selector_all_in(self.node, s).map_err(drop));
        found.unwrap_or_default().iter().map(|&n| self.link(n)).collect()
    }

    /// The nearest element that matches, starting with this one and going outward.
    #[func]
    fn closest(&self, selector: GString) -> Option<Gd<Self>> {
        let found = self.find(&selector, |doc, s| {
            let matching = doc.query_selector_all(s).map_err(drop)?;
            let outward = std::iter::successors(Some(self.node), |&n| doc.get_node(n)?.parent);
            Ok(outward.into_iter().find(|n| matching.contains(n)))
        })??;
        Some(self.link(found))
    }

    /// What is in a text field, or has been chosen.
    #[func]
    fn get_value(&self) -> GString {
        let value = self.with_layout(|doc| {
            if let Some(range) = forms::range(doc, self.node) {
                return Some(range.value.to_string());
            }
            if forms::tag(doc, self.node) == "select" {
                return forms::chosen(doc, self.node).map(|option| forms::option_value(doc, option));
            }
            let node = doc.get_node(self.node)?;
            let field = node.element_data()?.text_input_data();
            Some(field.map_or_else(|| node.attr(LocalName::from("value")).unwrap_or_default().to_owned(), |f| f.editor.text().to_string()))
        });
        (&value.flatten().unwrap_or_default()).into()
    }

    #[func]
    fn set_value(&self, value: GString) {
        self.with_layout(|_| ()); // makes the field, if it is new
        let value = value.to_string();
        if self.get_tag() == "select" {
            self.write(|doc| forms::choose_value(doc, self.node, &value));
        } else {
            self.forget_undo();
            self.write(|doc| doc.mutate().set_attribute(self.node, attr_name("value"), &value));
        }
    }

    /// Whether a checkbox or radio button is on.
    #[func]
    fn get_checked(&self) -> bool {
        self.with_layout(|doc| doc.get_node(self.node)?.element_data()?.checkbox_input_checked()).flatten().unwrap_or(false)
    }

    #[func]
    fn set_checked(&self, on: bool) {
        self.with_layout(|_| ());
        self.write(|doc| doc.mutate().set_attribute(self.node, attr_name("checked"), if on { "true" } else { "false" }));
    }

    #[func]
    fn focus(&self) {
        if let Some(mut panel) = self.panel().filter(|_| self.is_valid()) {
            panel.bind_mut().focus_node(self.node);
        }
    }

    #[func]
    fn blur(&self) {
        if let Some(mut panel) = self.panel().filter(|_| self.is_valid()) {
            panel.bind_mut().blur_node(self.node);
        }
    }

    #[func]
    fn has_focus(&self) -> bool {
        self.is_valid() && self.panel().is_some_and(|p| p.bind().focused() == Some(self.node))
    }

    /// Where the element is inside the panel.
    #[func]
    fn get_rect(&self) -> Rect2 {
        let rect = self.with_layout(|doc| doc.get_client_bounding_rect(self.node)).flatten();
        rect.map_or(Rect2::default(), rect2)
    }

    /// Scrolls whatever the element is in until it can be seen.
    #[func]
    pub fn scroll_into_view(&self) {
        self.with_layout(|doc| {
            let outward: Vec<NodeId> = std::iter::successors(doc.get_node(self.node).and_then(|n| n.parent), |&n| doc.get_node(n)?.parent).collect();
            for scroller in outward {
                let (Some(view), Some(target)) = (doc.get_client_bounding_rect(scroller), doc.get_client_bounding_rect(self.node)) else { continue };
                let x = distance(view.x, view.width, target.x, target.width);
                let y = distance(view.y, view.height, target.y, target.height);
                // Does nothing if this is not something that scrolls.
                doc.scroll_by(scroller, x, y, ScrollBehavior::Instant);
            }
            let nearest = ScrollLogicalPosition::Nearest;
            doc.scroll_into_view(self.node, ScrollBehavior::Instant, nearest, nearest);
        });
        if let Some(mut panel) = self.panel() {
            panel.bind_mut().wake();
        }
    }
}

fn rect2(r: BoundingRect) -> Rect2 {
    Rect2::new(Vector2::new(r.x as f32, r.y as f32), Vector2::new(r.width as f32, r.height as f32))
}

/// How far to scroll so that the target is in view.
fn distance(view: f64, view_size: f64, target: f64, target_size: f64) -> f64 {
    let (before, after) = (target - view, target + target_size - view - view_size);
    if before < 0.0 {
        before
    } else {
        after.clamp(0.0, before)
    }
}

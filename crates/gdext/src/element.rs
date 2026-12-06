use blitz_dom::{BaseDocument, LocalName, NodeId, QualName, ns};
use blitz_html::HtmlDocument;
use godot::{obj::InstanceId, prelude::*};

use crate::panel::HtmlPanel;

/// A link to one element of a page. Safe to keep: once the element or its page is gone, reading
/// gives empty values and writing does nothing.
#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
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
            self.write(|doc| doc.mutate().set_attribute(self.node, attr_name(&name), &value));
        }
    }

    #[func]
    fn remove_attr(&self, name: GString) {
        let name = name.to_string();
        if self.attr(&name).is_some() {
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
        self.write(|doc| doc.mutate().set_style_property(self.node, &name.to_string(), &value.to_string()));
    }

    #[func]
    fn remove_style(&self, name: GString) {
        self.write(|doc| doc.mutate().remove_style_property(self.node, &name.to_string()));
    }

    #[func]
    fn set_inner_html(&self, html: GString) {
        self.write(|doc| doc.mutate().set_inner_html(self.node, &html.to_string()));
    }
}

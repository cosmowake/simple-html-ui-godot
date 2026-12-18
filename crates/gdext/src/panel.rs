use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use blitz_dom::{Document, DocumentConfig, EventHandler, LocalName, NodeId, UserAgentStylesheet};
use blitz_html::{HtmlDocument, HtmlProvider};
use blitz_traits::{
    events::{BlitzPointerId, BlitzWheelDelta, DomEvent, DomEventData, EventState, MouseEventButton, MouseEventButtons, UiEvent},
    shell::{ColorScheme, ShellProvider, Viewport},
};
use godot::{
    classes::{Control, DisplayServer, IControl, InputEvent, InputEventMouse, InputEventMouseButton, Time, notify::ControlNotification},
    global::MouseButton,
    prelude::*,
};
use simple_html_ui_core::SceneBuilder;
use keyboard_types::Modifiers;

use crate::{element::HtmlElement, emitter::Emitter, files, focus, forms, input::InputState, keys, shell::Shell};

/// What is different from a browser: dragging is not for selecting text, and everything shows
/// when it has the focus.
static GAME_CSS: LazyLock<UserAgentStylesheet> = LazyLock::new(|| {
    UserAgentStylesheet::parse(concat!(
        "* { user-select: none } [inert] { pointer-events: none } :focus-visible { outline: 2px solid #4d90fe }",
        include_str!("forms.css"),
    ))
});

/// Events that GDScript hears about. Pointer movement is left out: there is too much of it.
const REPORTED_EVENTS: [&str; 12] = [
    "click", "dblclick", "contextmenu", "pointerdown", "pointerup", "mouseenter", "mouseleave",
    "input", "focus", "blur", "keydown", "keyup",
];

pub struct Page {
    pub doc: HtmlDocument,
    scene: SceneBuilder,
    pub viewport: (u32, u32, f32),
    /// Files it was made from.
    files: Arc<Mutex<Vec<String>>>,
    /// Set from GDScript, to notice when nothing would change.
    styles: HashMap<(NodeId, String), String>,
    /// Whether it has anything that `forms` looks after. None if it has to be found out.
    pub has_forms: Option<bool>,
}

impl Page {
    /// Brings the layout up to date.
    pub fn resolve(&mut self) {
        if *self.has_forms.get_or_insert_with(|| forms::has_any(&self.doc)) {
            let styles = &mut self.styles;
            forms::update(&mut self.doc, |node, value| styles.insert((node, "--value".into()), value.into()).as_deref() != Some(value));
        }
        self.doc.resolve(now());
    }
}

pub fn now() -> f64 {
    Time::singleton().get_ticks_usec() as f64 / 1e6
}

/// Shows an HTML page. Games use the class `HtmlPanel`, a script around this one: there are
/// platforms without native code.
#[derive(GodotClass)]
#[class(tool, init, base = Control, rename = HtmlPanelNative, internal)]
pub struct HtmlPanel {
    /// The page to show.
    #[var(get = get_source, set = set_source)]
    source: GString,
    /// If the page came from a string: the string, and where links in it start from.
    html: Option<(GString, GString)>,
    pub page: Option<Page>,
    emitter: Option<Emitter>,
    pub shell: Arc<Shell>,
    pub input: InputState,
    /// Clicks on empty parts of the page go to whatever is behind it.
    #[var]
    #[init(val = true)]
    mouse_passthrough: bool,
    timings: Vector3,
    base: Base<Control>,
}

impl HtmlPanel {
    /// The document, if it is still the one with this id.
    pub fn document(&self, id: usize) -> Option<&HtmlDocument> {
        self.page.as_ref().map(|p| &p.doc).filter(|d| d.id() == id)
    }

    pub fn document_mut(&mut self, id: usize) -> Option<&mut HtmlDocument> {
        self.page_mut(id).map(|p| &mut p.doc)
    }

    pub fn page_mut(&mut self, id: usize) -> Option<&mut Page> {
        self.page.as_mut().filter(|p| p.doc.id() == id)
    }

    /// False if the element has this style already. Only knows what was set through here.
    pub fn style_is_new(&mut self, node: NodeId, name: &str, value: &str) -> bool {
        let Some(page) = &mut self.page else { return false };
        page.styles.insert((node, name.into()), value.into()).as_deref() != Some(value)
    }

    pub fn forget_styles(&mut self, node: NodeId) {
        if let Some(page) = &mut self.page {
            page.styles.retain(|(n, _), _| *n != node);
        }
    }

    /// Something changed: draw again on the next frame.
    pub fn wake(&mut self) {
        self.shell.request_redraw();
        self.base_mut().set_process(true);
    }

    /// Physical pixels per unit of this node.
    fn pixel_scale(&self) -> f32 {
        let Some(viewport) = self.base().get_viewport() else { return 1.0 };
        let t = viewport.get_final_transform() * self.base().get_global_transform_with_canvas();
        let scale = t.a.length();
        if scale.is_finite() { scale.clamp(0.25, 8.0) } else { 1.0 }
    }

    fn viewport(&self) -> (u32, u32, f32) {
        let scale = self.pixel_scale();
        let size = self.base().get_size() * scale;
        (size.x.round().max(1.0) as u32, size.y.round().max(1.0) as u32, scale)
    }

    fn open(&mut self, html: &str, path: &str, files: Vec<String>) {
        let viewport = self.viewport();
        let (w, h, scale) = viewport;
        let files = Arc::new(Mutex::new(files));
        let config = DocumentConfig {
            viewport: Some(Viewport::new(w, h, scale, ColorScheme::Dark)),
            base_url: files::path_to_url(path).map(|u| u.to_string()),
            net_provider: Some(Arc::new(files::FileProvider { page: path.into(), files: files.clone() })),
            shell_provider: Some(self.shell.clone()),
            html_parser_provider: Some(Arc::new(HtmlProvider)),
            ua_stylesheets: vec![UserAgentStylesheet::default_sheet(), GAME_CSS.clone()],
            font_ctx: Some(files::font_context()),
            ..Default::default()
        };
        let doc = HtmlDocument::from_html(html, config);
        if files::is_checking() {
            for node in doc.query_selector_all("style").unwrap_or_default() {
                let css = doc.get_node(node).map(|n| n.text_content()).unwrap_or_default();
                let start = html.find(&css).map_or(0, |at| html[..at].matches('\n').count());
                files::warn_about_css(&css, path, start as u32);
            }
        }
        self.page = Some(Page { doc, scene: SceneBuilder::new(), viewport, files, styles: HashMap::new(), has_forms: None });
        self.input.page_changed();
        self.follow_focus();
        self.wake();
        self.base_mut().emit_signal("loaded", &[]);
    }

    fn draw_page(&mut self) {
        let viewport = self.viewport();
        if self.emitter.is_none() {
            self.emitter = Emitter::new(self.base().get_canvas_item());
        }
        let Some(page) = &mut self.page else { return };
        let (w, h, scale) = viewport;
        if page.viewport != viewport {
            page.viewport = viewport;
            page.doc.set_viewport(Viewport::new(w, h, scale, ColorScheme::Dark));
        }
        let start = Instant::now();
        page.resolve();
        self.place_list();
        let (Some(page), Some(emitter)) = (&mut self.page, &mut self.emitter) else { return };
        let resolved = Instant::now();
        let scene = &mut page.scene;
        forms::with_stand_ins(&mut page.doc, page.has_forms != Some(false), |doc| blitz_paint::paint_scene(scene, doc, scale.into(), w, h, 0, 0));
        let painted = Instant::now();
        emitter.draw(&page.scene.take(), scale);
        let ms = |d: Duration| d.as_secs_f32() * 1e3;
        self.timings = Vector3::new(ms(resolved - start), ms(painted - resolved), ms(painted.elapsed()));
        self.follow_focus();
        self.base_mut().emit_signal("drawn", &[]);
    }

    /// Where on the page it is, with the page scrolled.
    pub fn page_point(&self, p: Vector2) -> (f32, f32) {
        let scroll = self.page.as_ref().map(|p| p.doc.viewport_scroll());
        scroll.map_or((p.x, p.y), |s| (p.x + s.x as f32, p.y + s.y as f32))
    }

    /// Whether there is anything but background at this point.
    pub fn is_on_page(&self, point: Vector2) -> bool {
        let Some(page) = &self.page else { return false };
        if !self.mouse_passthrough {
            return true;
        }
        let (x, y) = self.page_point(point);
        let Some(hit) = page.doc.hit(x, y) else { return false };
        let node = page.doc.get_node(hit.node_id).and_then(|n| n.element_data());
        !node.is_some_and(|e| matches!(&*e.name.local, "html" | "body"))
    }
}

fn buttons(event: &Gd<InputEventMouse>) -> MouseEventButtons {
    // Left, right and middle have the same bits in Godot and in the DOM.
    MouseEventButtons::from_bits_truncate((event.get_button_mask().ord() & 7) as u8)
}

pub struct Collector<'a> {
    pub seen: &'a mut Vec<(&'static str, NodeId, VarDictionary)>,
    pub key: Option<VarDictionary>,
    pub cancel: Option<&'static str>,
    /// What the mouse or finger was pressed on, and everything around that.
    pub pressed: &'a mut Vec<NodeId>,
    pub released: bool,
}

impl Collector<'_> {
    /// Blitz clicks what the mouse is let go on. It should be something that it was also pressed on.
    fn click_target(&self, chain: &[NodeId], doc: &dyn Document) -> Option<NodeId> {
        let common = *chain.iter().find(|n| self.pressed.contains(n))?;
        let at = self.pressed.iter().position(|&n| n == common)?;
        let replaced = at > 0 && doc.inner().get_node(self.pressed[at - 1]).is_none_or(|n| n.parent.is_none());
        Some(if replaced { chain[0] } else { common })
    }
}

fn detail(event: &DomEvent) -> VarDictionary {
    let mut out = VarDictionary::new();
    match &event.data {
        DomEventData::Input(e) => out.set("value", &GString::from(&e.value)),
        DomEventData::Click(e)
        | DomEventData::DoubleClick(e)
        | DomEventData::ContextMenu(e)
        | DomEventData::PointerDown(e)
        | DomEventData::PointerUp(e)
        | DomEventData::MouseEnter(e)
        | DomEventData::MouseLeave(e) => {
            out.set("position", Vector2::new(e.coords.client_x, e.coords.client_y));
            out.set("button", match e.button {
                MouseEventButton::Auxiliary => MouseButton::MIDDLE,
                MouseEventButton::Secondary => MouseButton::RIGHT,
                _ => MouseButton::LEFT,
            });
        }
        _ => {}
    }
    out
}

impl EventHandler for Collector<'_> {
    fn handle_event(&mut self, chain: &[NodeId], event: &mut DomEvent, doc: &mut dyn Document, state: &mut EventState) {
        let name = event.name();
        if self.cancel == Some(name) {
            state.prevent_default();
        }
        match name {
            "pointerdown" => *self.pressed = chain.to_vec(),
            "pointerup" => self.released = true,
            // Others are from the keyboard, or because a label was clicked.
            "click" if std::mem::take(&mut self.released) => match self.click_target(chain, doc) {
                Some(target) => event.target = target,
                None => return state.prevent_default(),
            },
            _ => {}
        }
        let is_click = matches!(name, "click" | "dblclick");
        if !REPORTED_EVENTS.contains(&name) || (is_click && chain.iter().any(|&n| focus::is_disabled(&doc.inner(), n))) {
            return;
        }
        let detail = match &self.key {
            Some(key) if matches!(name, "keydown" | "keyup") => key.clone(),
            _ => detail(event),
        };
        self.seen.push((name, event.target, detail));
    }
}

#[godot_api]
impl HtmlPanel {
    #[signal]
    fn dom_event(kind: StringName, element: Gd<HtmlElement>, detail: VarDictionary);

    #[signal]
    fn loaded();

    /// The page has changed on the screen.
    #[signal]
    fn drawn();

    #[signal]
    fn load_failed(message: GString);

    #[func]
    fn get_source(&self) -> GString {
        self.source.clone()
    }

    #[func]
    fn set_source(&mut self, path: GString) {
        self.source = path;
        self.html = None;
        if self.base().is_inside_tree() {
            self.reload();
        }
    }

    /// Loads the page again.
    #[func]
    fn reload(&mut self) -> bool {
        if let Some((html, path)) = self.html.clone() {
            self.load_html(html, path);
            return true;
        }
        let path = self.source.clone();
        if path.is_empty() {
            self.page = None;
            self.emitter = None;
            return true;
        }
        self.load_file(path)
    }

    /// Shows a page from the game's files. Returns false if there is no such file.
    #[func]
    fn load_file(&mut self, path: GString) -> bool {
        let name = path.to_string();
        match files::read(&name) {
            Ok(bytes) => {
                self.source = path;
                self.html = None;
                self.open(&String::from_utf8_lossy(&bytes), &name, vec![name.clone()]);
                true
            }
            Err(e) => {
                let message = format!("cannot load {name}: {e}");
                godot_error!("HtmlPanel: {message}");
                self.base_mut().emit_signal("load_failed", &[message.to_variant()]);
                false
            }
        }
    }

    /// Shows a page from a string. Relative links in it start from `base_path`.
    #[func]
    fn load_html(&mut self, html: GString, base_path: GString) {
        self.html = Some((html.clone(), base_path.clone()));
        self.open(&html.to_string(), &base_path.to_string(), vec![]);
    }

    /// Files that the page was made from, to watch for changes.
    #[func]
    fn get_files(&self) -> PackedStringArray {
        let Some(page) = &self.page else { return PackedStringArray::new() };
        page.files.lock().unwrap().iter().map(|f| GString::from(f)).collect()
    }

    /// Loads a stylesheet again without touching the rest of the page. Returns false if the page
    /// has no link to this file.
    #[func]
    fn reload_css(&mut self, path: GString) -> bool {
        let Some(page) = &mut self.page else { return false };
        let path = path.to_string();
        let links = page.doc.query_selector_all("link[href]").unwrap_or_default();
        let hrefs: Vec<String> = links
            .iter()
            .filter_map(|&n| page.doc.get_node(n)?.attr(LocalName::from("href")).map(str::to_owned))
            .filter(|href| page.doc.url().join(href).is_ok_and(|u| files::url_to_path(&u).is_ok_and(|p| p == path)))
            .collect();
        hrefs.iter().for_each(|href| page.doc.reload_resource_by_href(href));
        if !hrefs.is_empty() {
            self.wake();
        }
        !hrefs.is_empty()
    }

    /// Draws again if the panel now covers a different number of pixels.
    #[func]
    fn check_scale(&mut self) {
        if self.page.as_ref().is_some_and(|p| p.viewport != self.viewport()) {
            self.wake();
        }
    }

    /// What the last update of the page took, in milliseconds: x is style and layout, y is
    /// building the list of things to draw, z is handing it to Godot.
    #[func]
    fn get_timings(&self) -> Vector3 {
        self.timings
    }

    /// The first element that matches a CSS selector, or null.
    #[func]
    fn query(&self, selector: GString) -> Option<Gd<HtmlElement>> {
        let doc = &self.page.as_ref()?.doc;
        match doc.query_selector(&selector.to_string()) {
            Ok(node) => Some(HtmlElement::create(self.base().instance_id(), doc.id(), node?)),
            Err(_) => {
                godot_error!("HtmlPanel: bad selector: {selector}");
                None
            }
        }
    }

    #[func]
    fn query_all(&self, selector: GString) -> Array<Gd<HtmlElement>> {
        let Some(page) = &self.page else { return Array::new() };
        match page.doc.query_selector_all(&selector.to_string()) {
            Ok(nodes) => {
                let (panel, id) = (self.base().instance_id(), page.doc.id());
                nodes.iter().map(|&n| HtmlElement::create(panel, id, n)).collect()
            }
            Err(_) => {
                godot_error!("HtmlPanel: bad selector: {selector}");
                Array::new()
            }
        }
    }
}

#[godot_api]
impl IControl for HtmlPanel {
    fn ready(&mut self) {
        self.base_mut().set_process_input(false);
        if self.page.is_none() {
            self.reload();
        }
    }

    fn process(&mut self, _delta: f64) {
        let wanted = self.shell.take_redraw();
        if wanted || self.page.as_ref().is_some_and(|p| p.doc.is_animating()) {
            self.draw_page();
        } else {
            self.base_mut().set_process(false);
        }
    }

    fn on_notification(&mut self, what: ControlNotification) {
        match what {
            ControlNotification::RESIZED => self.wake(),
            ControlNotification::MOUSE_EXIT => {
                let outside = Vector2::new(-1.0, -1.0);
                let event = self.pointer(BlitzPointerId::MOUSE, outside, MouseEventButton::Main, MouseEventButtons::None, Modifiers::empty());
                self.send(UiEvent::PointerLeave(event));
            }
            ControlNotification::OS_IME_UPDATE => {
                let display = DisplayServer::singleton();
                self.compose(display.ime_get_text(), display.ime_get_selection());
            }
            _ => {}
        }
    }

    fn has_point(&self, point: Vector2) -> bool {
        Rect2::new(Vector2::ZERO, self.base().get_size()).contains_point(point) && self.is_on_page(point)
    }

    /// Only called while there is a text field in use, or a list open.
    fn input(&mut self, event: Gd<InputEvent>) {
        self.click_anywhere(event);
    }

    fn gui_input(&mut self, event: Gd<InputEvent>) {
        if self.touch_input(&event) {
            return;
        }
        let Ok(mouse) = event.try_cast::<InputEventMouse>() else { return };
        let position = mouse.get_position();
        let mods = keys::modifiers(&mouse.clone().upcast());
        let Ok(click) = mouse.clone().try_cast::<InputEventMouseButton>() else {
            let event = self.pointer(BlitzPointerId::MOUSE, position, MouseEventButton::Main, buttons(&mouse), mods);
            self.pointer_moved(event);
            return;
        };
        let button = match click.get_button_index() {
            MouseButton::LEFT => MouseEventButton::Main,
            MouseButton::RIGHT => MouseEventButton::Secondary,
            MouseButton::MIDDLE => MouseEventButton::Auxiliary,
            wheel => {
                let (x, y) = match wheel {
                    MouseButton::WHEEL_UP => (0.0, 1.0),
                    MouseButton::WHEEL_DOWN => (0.0, -1.0),
                    MouseButton::WHEEL_LEFT => (1.0, 0.0),
                    MouseButton::WHEEL_RIGHT => (-1.0, 0.0),
                    _ => return,
                };
                if click.is_pressed() {
                    let k = f64::from(click.get_factor()).max(0.01);
                    self.wheel(BlitzWheelDelta::Lines(x * k, y * k), position);
                }
                return;
            }
        };
        let event = self.pointer(BlitzPointerId::MOUSE, position, button, buttons(&mouse), mods);
        if click.is_pressed() { self.press(event) } else { self.release(event) }
    }
}

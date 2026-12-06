use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use blitz_dom::{DocumentConfig, EventDriver, EventHandler, Document, NodeId};
use blitz_html::{HtmlDocument, HtmlProvider};
use blitz_traits::{
    events::{
        BlitzPointerEvent, BlitzPointerId, BlitzWheelDelta, BlitzWheelEvent, DomEvent, EventState,
        MouseEventButton, MouseEventButtons, PointerCoords, UiEvent,
    },
    shell::{ColorScheme, ShellProvider, Viewport},
};
use godot::{
    classes::{
        Control, IControl, InputEvent, InputEventMouse, InputEventMouseButton, InputEventMouseMotion,
        Time, notify::ControlNotification,
    },
    global::MouseButton,
    prelude::*,
};
use hudml_core::SceneBuilder;

use crate::{element::HtmlElement, emitter::Emitter, files};

/// Events that GDScript hears about. Pointer movement is left out: there is too much of it.
const REPORTED_EVENTS: [&str; 12] = [
    "click", "dblclick", "contextmenu", "pointerdown", "pointerup", "mouseenter", "mouseleave",
    "input", "focus", "blur", "keydown", "keyup",
];

struct Shell {
    redraw: Arc<AtomicBool>,
}

impl ShellProvider for Shell {
    fn request_redraw(&self) {
        self.redraw.store(true, Ordering::Relaxed);
    }
}

struct Page {
    doc: HtmlDocument,
    scene: SceneBuilder,
    viewport: (u32, u32, f32),
}

/// Shows an HTML page.
#[derive(GodotClass)]
#[class(tool, init, base = Control)]
pub struct HtmlPanel {
    /// The page to show.
    #[export(file = "*.html")]
    #[var(get = get_source, set = set_source)]
    source: GString,
    page: Option<Page>,
    emitter: Option<Emitter>,
    redraw: Arc<AtomicBool>,
    timings: Vector3,
    base: Base<Control>,
}

impl HtmlPanel {
    /// The document, if it is still the one with this id.
    pub fn document(&self, id: usize) -> Option<&HtmlDocument> {
        self.page.as_ref().map(|p| &p.doc).filter(|d| d.id() == id)
    }

    pub fn document_mut(&mut self, id: usize) -> Option<&mut HtmlDocument> {
        self.page.as_mut().map(|p| &mut p.doc).filter(|d| d.id() == id)
    }

    /// Something changed: draw again on the next frame.
    pub fn wake(&mut self) {
        self.redraw.store(true, Ordering::Relaxed);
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

    fn open(&mut self, html: &str, path: &str) {
        let viewport = self.viewport();
        let (w, h, scale) = viewport;
        let config = DocumentConfig {
            viewport: Some(Viewport::new(w, h, scale, ColorScheme::Dark)),
            base_url: files::path_to_url(path).map(|u| u.to_string()),
            net_provider: Some(Arc::new(files::FileProvider)),
            shell_provider: Some(Arc::new(Shell { redraw: self.redraw.clone() })),
            html_parser_provider: Some(Arc::new(HtmlProvider)),
            font_ctx: Some(files::font_context()),
            ..Default::default()
        };
        self.page = Some(Page { doc: HtmlDocument::from_html(html, config), scene: SceneBuilder::new(), viewport });
        self.wake();
    }

    fn draw_page(&mut self) {
        let viewport = self.viewport();
        if self.emitter.is_none() {
            self.emitter = Emitter::new(self.base().get_canvas_item());
        }
        let (Some(page), Some(emitter)) = (&mut self.page, &mut self.emitter) else { return };
        let (w, h, scale) = viewport;
        if page.viewport != viewport {
            page.viewport = viewport;
            page.doc.set_viewport(Viewport::new(w, h, scale, ColorScheme::Dark));
        }
        let start = Instant::now();
        page.doc.resolve(Time::singleton().get_ticks_usec() as f64 / 1e6);
        let resolved = Instant::now();
        blitz_paint::paint_scene(&mut page.scene, &mut page.doc, scale.into(), w, h, 0, 0);
        let painted = Instant::now();
        emitter.draw(&page.scene.take(), scale);
        let ms = |d: Duration| d.as_secs_f32() * 1e3;
        self.timings = Vector3::new(ms(resolved - start), ms(painted - resolved), ms(painted.elapsed()));
    }

    fn send(&mut self, event: UiEvent) {
        let Some(page) = &mut self.page else { return };
        let id = page.doc.id();
        let mut seen = vec![];
        EventDriver::new(&mut page.doc, Collector(&mut seen)).handle_ui_event(event);
        self.wake();
        let panel = self.base().instance_id();
        for (name, node) in seen {
            let element = HtmlElement::create(panel, id, node);
            let args = [StringName::from(name).to_variant(), element.to_variant()];
            self.base_mut().emit_signal("dom_event", &args);
        }
    }

    fn pointer(&self, position: Vector2, event: &Gd<InputEventMouse>, button: MouseEventButton) -> BlitzPointerEvent {
        BlitzPointerEvent {
            id: BlitzPointerId::MOUSE,
            is_primary: true,
            coords: self.coords(position),
            button,
            buttons: buttons(event),
            mods: Default::default(),
            details: Default::default(),
            element: Default::default(),
            active_pointers: Default::default(),
        }
    }

    fn coords(&self, p: Vector2) -> PointerCoords {
        let (x, y) = self.page.as_ref().map(|p| p.doc.viewport_scroll()).map_or((0.0, 0.0), |s| (s.x as f32, s.y as f32));
        PointerCoords {
            page_x: p.x + x,
            page_y: p.y + y,
            screen_x: p.x,
            screen_y: p.y,
            client_x: p.x,
            client_y: p.y,
        }
    }
}

fn buttons(event: &Gd<InputEventMouse>) -> MouseEventButtons {
    // Left, right and middle have the same bits in Godot and in the DOM.
    MouseEventButtons::from_bits_truncate((event.get_button_mask().ord() & 7) as u8)
}

struct Collector<'a>(&'a mut Vec<(&'static str, NodeId)>);

impl EventHandler for Collector<'_> {
    fn handle_event(&mut self, _chain: &[NodeId], event: &mut DomEvent, _doc: &mut dyn Document, _state: &mut EventState) {
        if REPORTED_EVENTS.contains(&event.name()) {
            self.0.push((event.name(), event.target));
        }
    }
}

#[godot_api]
impl HtmlPanel {
    #[signal]
    fn dom_event(kind: StringName, element: Gd<HtmlElement>);

    #[func]
    fn get_source(&self) -> GString {
        self.source.clone()
    }

    #[func]
    fn set_source(&mut self, path: GString) {
        self.source = path;
        if self.base().is_inside_tree() {
            self.reload();
        }
    }

    /// Loads `source` again.
    #[func]
    fn reload(&mut self) -> bool {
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
                self.open(&String::from_utf8_lossy(&bytes), &name);
                true
            }
            Err(e) => {
                godot_error!("HtmlPanel: cannot load {name}: {e}");
                false
            }
        }
    }

    /// Shows a page from a string. Relative links in it start from `base_path`.
    #[func]
    fn load_html(&mut self, html: GString, base_path: GString) {
        self.open(&html.to_string(), &base_path.to_string());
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
        if self.page.is_none() {
            self.reload();
        }
    }

    fn process(&mut self, _delta: f64) {
        let wanted = self.redraw.swap(false, Ordering::Relaxed);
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
                let coords = Vector2::new(-1.0, -1.0);
                let event = self.pointer(coords, &InputEventMouseMotion::new_gd().upcast(), MouseEventButton::Main);
                self.send(UiEvent::PointerLeave(event));
            }
            _ => {}
        }
    }

    /// Clicks on empty parts of the page go to whatever is behind it.
    fn has_point(&self, point: Vector2) -> bool {
        let Some(page) = &self.page else { return false };
        let c = self.coords(point);
        let Some(hit) = page.doc.hit(c.page_x, c.page_y) else { return false };
        let node = page.doc.get_node(hit.node_id).and_then(|n| n.element_data());
        !node.is_some_and(|e| matches!(&*e.name.local, "html" | "body"))
    }

    fn gui_input(&mut self, event: Gd<InputEvent>) {
        let Ok(mouse) = event.try_cast::<InputEventMouse>() else { return };
        let position = mouse.get_position();
        let Ok(click) = mouse.clone().try_cast::<InputEventMouseButton>() else {
            let event = self.pointer(position, &mouse, MouseEventButton::Main);
            self.send(UiEvent::PointerMove(event));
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
                    let event = BlitzWheelEvent {
                        delta: BlitzWheelDelta::Lines(x * k, y * k),
                        phase: Default::default(),
                        source: Default::default(),
                        coords: self.coords(position),
                        buttons: buttons(&mouse),
                        mods: Default::default(),
                        element: Default::default(),
                    };
                    self.send(UiEvent::Wheel(event));
                }
                return;
            }
        };
        let event = self.pointer(position, &mouse, button);
        self.send(if click.is_pressed() { UiEvent::PointerDown(event) } else { UiEvent::PointerUp(event) });
    }
}

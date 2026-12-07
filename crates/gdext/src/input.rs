//! Keyboard, gamepad, touch, and what has the focus.

use blitz_dom::{EventDriver, LocalName, NodeId, node::TextInputData};
use blitz_traits::events::{
    BlitzImeEvent, BlitzPointerEvent, BlitzPointerId, BlitzWheelDelta, BlitzWheelEvent, DomEvent, DomEventData, EventDispatchSource,
    MouseEventButton, MouseEventButtons, PointerCoords, UiEvent,
};
use godot::{
    classes::{
        Control, DisplayServer, Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion, InputEventKey, InputEventMouseButton, InputEventPanGesture,
        InputEventScreenDrag, InputEventScreenTouch, InputMap, Time,
        control::FocusMode, display_server,
    },
    global::{JoyButton, MouseButton},
    prelude::*,
};
use keyboard_types::{Key, Modifiers, NamedKey};

use crate::{
    element::HtmlElement,
    focus::{self, Direction},
    keys,
    panel::{Collector, HtmlPanel},
};

/// Godot marks mouse events that it made from a touch, and the other way around.
const EMULATED: i32 = -1;
/// What `InputEventPanGesture` counts in, on macOS.
const PIXELS_PER_PAN: f64 = 1.0 / 0.03;

const DIRECTIONS: [(&str, Direction); 4] =
    [("ui_left", Direction::Left), ("ui_right", Direction::Right), ("ui_up", Direction::Up), ("ui_down", Direction::Down)];

enum Touch {
    Down,
    Move,
    Up,
    Cancel,
}

/// Godot has no gamepad button for `ui_accept`, unless the project adds one.
fn is_button_a(event: &Gd<InputEvent>) -> bool {
    let is_a = |e: &Gd<InputEventJoypadButton>| e.get_button_index() == JoyButton::A && e.is_pressed();
    let is_pad = |e: Gd<InputEvent>| e.try_cast::<InputEventJoypadButton>().is_ok();
    event.clone().try_cast().is_ok_and(|e| is_a(&e)) && !InputMap::singleton().action_get_events("ui_accept").iter_shared().any(is_pad)
}

/// What the page knows about the keyboard, a finger, and so on.
#[derive(Default)]
pub struct InputState {
    /// Had the focus, or was clicked: where arrow keys go on from.
    last: Option<NodeId>,
    /// What the mouse or finger was last pressed on, and everything around that.
    pressed: Vec<NodeId>,
    /// The finger that is on the page.
    finger: Option<i32>,
    /// There is a text field with the focus.
    typing: bool,
    /// An input method has put unfinished text into it.
    composing: bool,
    /// The panel is taking Godot's focus for something that it focuses itself.
    grabbing: bool,
}

impl InputState {
    pub fn page_changed(&mut self) {
        *self = Self { typing: self.typing, grabbing: self.grabbing, ..Self::default() };
    }
}

impl HtmlPanel {
    pub fn focused(&self) -> Option<NodeId> {
        let doc = &self.page.as_ref()?.doc;
        doc.get_focussed_node_id().filter(|&n| doc.get_node(n).is_some_and(|n| n.is_focussed()))
    }

    /// The text field with the focus.
    fn field(&self) -> Option<&TextInputData> {
        self.page.as_ref()?.doc.get_node(self.focused()?)?.element_data()?.text_input_data()
    }

    /// How many more characters fit into the field, with the selection gone.
    fn room(&self) -> usize {
        let (Some(node), Some(field)) = (self.focused(), self.field()) else { return 0 };
        let limit = self.page.as_ref().and_then(|p| p.doc.get_node(node)?.attr(LocalName::from("maxlength"))?.trim().parse::<usize>().ok());
        let Some(limit) = limit else { return usize::MAX };
        let selected = if field.editor.is_composing() { 0 } else { field.editor.selected_text().map_or(0, |t| t.chars().count()) };
        (limit + selected).saturating_sub(field.editor.text().chars().count())
    }

    fn focusable(&mut self) -> Vec<NodeId> {
        let Some(page) = &mut self.page else { return vec![] };
        page.doc.resolve(Time::singleton().get_ticks_usec() as f64 / 1e6);
        focus::focusable(&page.doc)
    }

    /// The control that has Godot's focus when this page is in use.
    fn owner(&self) -> Option<Gd<Control>> {
        self.base().get_parent_control().filter(|c| c.get_focus_mode() != FocusMode::NONE)
    }

    /// Takes Godot's focus, but leaves it to the caller what to focus in the page.
    fn grab(&mut self, hide: bool) -> bool {
        let Some(mut owner) = self.owner() else { return false };
        if !owner.has_focus() {
            self.input.grabbing = true;
            {
                let _guard = self.base_mut();
                owner.grab_focus_ex().hide_focus(hide).done();
            }
            self.input.grabbing = false;
        }
        true
    }

    fn set_focus(&mut self, node: Option<NodeId>) {
        self.stop_composing();
        let Some(page) = &mut self.page else { return };
        match node {
            Some(node) => {
                page.doc.set_focus_to(node);
                self.input.last = Some(node);
            }
            None => page.doc.clear_focus(),
        }
        self.drive(None, None, |d| d.flush_pending_events());
        if node.is_some() && self.field().is_some() {
            self.send(UiEvent::AppleStandardKeybinding("moveToEndOfDocument:".into()));
        }
        if let Some(node) = node {
            let (panel, page) = (self.base().instance_id(), self.page.as_ref().map(|p| p.doc.id()));
            let element = HtmlElement::create(panel, page.unwrap_or_default(), node);
            let _guard = self.base_mut();
            element.bind().scroll_into_view();
        }
    }

    pub fn focus_node(&mut self, node: NodeId) {
        if self.focusable().contains(&node) && self.grab(false) {
            self.set_focus(Some(node));
        }
    }

    pub fn blur_node(&mut self, node: NodeId) {
        if self.focused() == Some(node) {
            self.set_focus(None);
        }
    }

    fn stop_composing(&mut self) {
        if std::mem::take(&mut self.input.composing) {
            self.send(UiEvent::Ime(BlitzImeEvent::Disabled));
        }
    }

    /// Where to start when nothing has the focus yet.
    fn first(&mut self) -> Option<NodeId> {
        let all = self.focusable();
        let wants_it = self.page.as_ref().and_then(|p| p.doc.query_selector("[autofocus]").ok()?);
        wants_it.filter(|n| all.contains(n)).or(all.first().copied())
    }

    /// False if there is nothing in that direction.
    fn navigate(&mut self, direction: Direction) -> bool {
        let all = self.focusable();
        let from = self.focused().or(self.input.last).filter(|n| all.contains(n));
        let to = match (from, &self.page) {
            (Some(from), Some(page)) => focus::neighbor(&page.doc, &all, from, direction).or(self.focused().is_none().then_some(from)),
            _ => self.first(),
        };
        if to.is_some() {
            self.set_focus(to);
        }
        to.is_some()
    }

    /// False if the focus should leave the page.
    fn tab(&mut self, back: bool) -> bool {
        let all = self.focusable();
        let at = self.focused().or(self.input.last).and_then(|n| all.iter().position(|&m| m == n));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => all.len(),
            (Some(at), false) => at + 1,
            (Some(at), true) => at.wrapping_sub(1),
        };
        if let Some(&node) = all.get(next) {
            self.set_focus(Some(node));
            return true;
        }
        let around = self.owner().and_then(|o| if back { o.find_prev_valid_focus() } else { o.find_next_valid_focus() });
        let leaves = around.is_some_and(|c| Some(&c) != self.owner().as_ref());
        if leaves || all.is_empty() {
            self.input.last = None;
            return false;
        }
        self.set_focus(if back { all.last() } else { all.first() }.copied());
        true
    }

    /// As if it had been clicked with the mouse.
    fn click_focused(&mut self) {
        let Some(node) = self.focused() else { return };
        let Some(page) = &self.page else { return };
        let Some(rect) = page.doc.get_client_bounding_rect(node) else { return };
        let Some(element) = page.doc.get_node(node).and_then(|n| n.element_data()) else { return };
        // For other elements a click does nothing but take the focus away.
        let acts = matches!(&*element.name.local, "input" | "select" | "summary" | "a");
        let center = Vector2::new((rect.x + rect.width / 2.0) as f32, (rect.y + rect.height / 2.0) as f32);
        let event = self.pointer(BlitzPointerId::MOUSE, center, MouseEventButton::Main, MouseEventButtons::None, Modifiers::empty());
        let event = DomEvent::new(node, DomEventData::Click(event), EventDispatchSource::UserAgent);
        self.drive(None, (!acts).then_some("click"), |d| d.handle_dom_event(event));
    }

    /// Returns whether the page has a use for it.
    fn key(&mut self, event: &Gd<InputEventKey>) -> bool {
        let detail = keys::detail(event);
        let mut key = keys::event(event);
        if !event.is_pressed() {
            self.drive(Some(detail), None, |d| d.handle_ui_event(UiEvent::KeyUp(key)));
            return false;
        }
        let multiline = self.field().map(|f| f.is_multiline);
        let in_field = multiline.is_some();
        let name = key.key.clone();
        let is = |action: &str| event.is_action_ex(action).exact_match(true).done();
        let is_text = matches!(name, Key::Character(_)) && !key.modifiers.intersects(Modifiers::CONTROL | Modifiers::META);
        let is_enter = name == Key::Named(NamedKey::Enter);
        let leaves_line = multiline == Some(false) && (is("ui_up") || is("ui_down"));
        let mut command = None;
        let mut used = is_text || is_enter;
        let mut default = true; // whether Blitz should do with it what it does
        if name == Key::Named(NamedKey::Tab) || leaves_line {
            default = false;
        } else if in_field {
            let shortcut = [("ui_copy", "c"), ("ui_cut", "x"), ("ui_paste", "v")].into_iter().find(|(action, _)| is(action));
            if let Some((_, letter)) = shortcut {
                key.key = Key::Character(letter.into());
                key.modifiers = keys::ACTION;
                used = true;
            } else {
                command = keys::command(event);
                used |= command.is_some();
                let is_new = is_text || (is_enter && multiline == Some(true));
                default = command.is_none() && !(is_new && self.room() == 0);
            }
        }
        let node = self.focused();
        self.drive(Some(detail), (!default).then_some("keydown"), |d| d.handle_ui_event(UiEvent::KeyDown(key)));
        if self.focused() != node {
            return true; // a script has moved it
        }
        if let Some(command) = command {
            self.send(UiEvent::AppleStandardKeybinding(command.as_str().into()));
        }
        if name == Key::Named(NamedKey::Tab) {
            return self.tab(event.is_shift_pressed());
        }
        if in_field && is("ui_cancel") {
            self.set_focus(None);
            return true;
        }
        if in_field && !leaves_line { used } else { self.action(&event.clone().upcast()) }
    }

    /// Keys and gamepad buttons that move the focus or press what has it.
    fn action(&mut self, event: &Gd<InputEvent>) -> bool {
        let stick = event.clone().try_cast::<InputEventJoypadMotion>().is_ok();
        let pressed = |action: &str| {
            event.is_action_pressed_ex(action).allow_echo(true).done() && (!stick || Input::singleton().is_action_just_pressed(action))
        };
        if let Some((_, direction)) = DIRECTIONS.iter().find(|(action, _)| pressed(action)) {
            return self.navigate(*direction);
        }
        if !(pressed("ui_accept") || is_button_a(event)) || self.focused().is_none() {
            return false;
        }
        if !event.is_echo() && self.field().is_none() {
            self.click_focused();
        }
        true
    }

    /// After anything that may have moved the focus.
    pub fn follow_focus(&mut self) {
        let typing = self.field().is_some();
        if typing != self.input.typing {
            self.input.typing = typing;
            self.base_mut().set_process_input(typing);
            let display = DisplayServer::singleton();
            if display.has_feature(display_server::Feature::IME) && let Some(window) = self.base().get_window() {
                DisplayServer::singleton().window_set_ime_active_ex(typing).window_id(window.get_window_id()).done();
            }
        }
        if typing {
            self.place_ime();
        }
    }

    /// Input methods show a list of words next to the caret.
    fn place_ime(&self) -> Option<()> {
        let display = DisplayServer::singleton();
        if !display.has_feature(display_server::Feature::IME) {
            return None;
        }
        let page = self.page.as_ref()?;
        let node = self.focused()?;
        let rect = page.doc.get_client_bounding_rect(node)?;
        let layout = page.doc.get_node(node)?.final_layout();
        let field = self.field()?;
        let scale = f64::from(page.viewport.2);
        let caret = field.editor.ime_cursor_area();
        let scroll = f64::from(field.scroll_offset);
        let (x, y) = if field.is_multiline {
            (caret.x0 / scale, f64::from(layout.content_box_y()) + caret.y1 / scale - scroll)
        } else {
            (caret.x0 / scale - scroll, rect.height)
        };
        let (x, y) = ((f64::from(layout.content_box_x()) + x).clamp(0.0, rect.width), y.clamp(0.0, rect.height));
        let window = self.base().get_window()?;
        let at = self.base().get_screen_transform() * Vector2::new((rect.x + x) as f32, (rect.y + y) as f32);
        let at = at.to_vector2i() - window.get_position();
        DisplayServer::singleton().window_set_ime_position_ex(at).window_id(window.get_window_id()).done();
        Some(())
    }

    pub fn paste(&mut self) {
        let text = DisplayServer::singleton().clipboard_get().to_string().replace("\r\n", "\n");
        let text = if self.field().is_some_and(|f| f.is_multiline) { text } else { text.replace(['\n', '\r'], " ") };
        let text: String = text.chars().take(self.room()).collect();
        if !text.is_empty() {
            self.send(UiEvent::Paste(text));
        }
    }

    /// A page was pressed with the mouse or a finger.
    pub fn press(&mut self, event: BlitzPointerEvent) {
        self.stop_composing();
        self.grab(true);
        self.send(UiEvent::PointerDown(event));
        let all = self.focusable();
        let Some(page) = &self.page else { return };
        let outward = std::iter::successors(page.doc.get_hover_node_id(), |&n| page.doc.get_node(n)?.parent);
        if let Some(pressed) = outward.into_iter().find(|n| all.contains(n)) {
            self.input.last = Some(pressed);
        }
        // Without Godot's focus, nothing could be typed into it.
        if self.owner().is_none() && self.focused().is_some() {
            self.set_focus(None);
        }
    }

    fn touch(&mut self, position: Vector2, index: i32, what: Touch) {
        let event = self.finger(position, index);
        match (what, self.input.finger) {
            (Touch::Down, None) => {
                self.input.finger = Some(index);
                self.press(event);
            }
            (Touch::Move, Some(i)) if i == index => self.send(UiEvent::PointerMove(event)),
            (Touch::Up, Some(i)) if i == index => {
                self.input.finger = None;
                self.send(UiEvent::PointerUp(event));
            }
            (Touch::Cancel, Some(i)) if i == index => {
                self.input.finger = None;
                self.send(UiEvent::PointerCancel(event));
            }
            _ => {}
        }
    }

    fn finger(&self, position: Vector2, index: i32) -> BlitzPointerEvent {
        let id = BlitzPointerId::finger(index.max(0) as u64);
        self.pointer(id, position, MouseEventButton::Main, MouseEventButtons::Primary, Modifiers::empty())
    }

    /// Returns false if it is an event of another kind.
    pub fn touch_input(&mut self, event: &Gd<InputEvent>) -> bool {
        if let Ok(touch) = event.clone().try_cast::<InputEventScreenTouch>() {
            if touch.get_device() != EMULATED {
                let what = match (touch.is_canceled(), touch.is_pressed()) {
                    (true, _) => Touch::Cancel,
                    (_, true) => Touch::Down,
                    _ => Touch::Up,
                };
                self.touch(touch.get_position(), touch.get_index(), what);
            }
        } else if let Ok(drag) = event.clone().try_cast::<InputEventScreenDrag>() {
            if drag.get_device() != EMULATED {
                self.touch(drag.get_position(), drag.get_index(), Touch::Move);
            }
        } else if let Ok(pan) = event.clone().try_cast::<InputEventPanGesture>() {
            let delta = pan.get_delta();
            let pixels = BlitzWheelDelta::Pixels(f64::from(-delta.x) * PIXELS_PER_PAN, f64::from(-delta.y) * PIXELS_PER_PAN);
            self.wheel(pixels, pan.get_position());
        } else {
            // A mouse that is a finger in truth
            return event.get_device() == EMULATED;
        }
        true
    }

    pub fn wheel(&mut self, delta: BlitzWheelDelta, position: Vector2) {
        let event = BlitzWheelEvent {
            delta,
            phase: Default::default(),
            source: Default::default(),
            coords: self.coords(position),
            buttons: MouseEventButtons::None,
            mods: Default::default(),
            element: Default::default(),
        };
        self.send(UiEvent::Wheel(event));
    }

    pub fn pointer(&self, id: BlitzPointerId, position: Vector2, button: MouseEventButton, buttons: MouseEventButtons, mods: Modifiers) -> BlitzPointerEvent {
        BlitzPointerEvent {
            id,
            is_primary: true,
            coords: self.coords(position),
            button,
            buttons,
            mods,
            details: Default::default(),
            element: Default::default(),
            active_pointers: Default::default(),
        }
    }

    fn coords(&self, p: Vector2) -> PointerCoords {
        let (x, y) = self.page_point(p);
        PointerCoords { page_x: x, page_y: y, screen_x: p.x, screen_y: p.y, client_x: p.x, client_y: p.y }
    }

    /// A click somewhere else ends typing.
    pub fn click_anywhere(&mut self, event: Gd<InputEvent>) {
        let local = self.base().make_input_local(&event);
        let Ok(click) = local.try_cast::<InputEventMouseButton>() else { return };
        if click.is_pressed() && click.get_button_index() == MouseButton::LEFT {
            let at = click.get_position();
            if !Rect2::new(Vector2::ZERO, self.base().get_size()).contains_point(at) || !self.is_on_page(at) {
                self.set_focus(None);
            }
        }
    }

    pub fn send(&mut self, event: UiEvent) {
        self.drive(None, None, |d| d.handle_ui_event(event));
    }

    /// Runs page events and tells GDScript about them. `key` is for those of the keyboard. What
    /// Blitz does by itself on events called `cancel` is not done.
    pub fn drive(&mut self, key: Option<VarDictionary>, cancel: Option<&'static str>, f: impl FnOnce(&mut EventDriver<Collector>)) {
        let Some(page) = &mut self.page else { return };
        let id = page.doc.id();
        let mut seen = vec![];
        let pressed = &mut self.input.pressed;
        f(&mut EventDriver::new(&mut page.doc, Collector { seen: &mut seen, key, cancel, pressed, released: false }));
        self.wake();
        let panel = self.base().instance_id();
        for (name, node, detail) in seen {
            let element = HtmlElement::create(panel, id, node);
            let args = [StringName::from(name).to_variant(), element.to_variant(), detail.to_variant()];
            self.base_mut().emit_signal("dom_event", &args);
        }
        let cursor = self.shell.cursor();
        if self.base().get_default_cursor_shape() != cursor {
            self.base_mut().set_default_cursor_shape(cursor);
        }
        if let Some(node) = self.focused() {
            self.input.last = Some(node);
        }
        self.follow_focus();
        if self.shell.take_paste() {
            self.paste();
        }
    }
}

#[godot_api(secondary)]
impl HtmlPanel {
    /// Something from the keyboard or a gamepad. Returns whether the page has a use for it.
    #[func]
    fn key_input(&mut self, event: Gd<InputEvent>) -> bool {
        match event.clone().try_cast::<InputEventKey>() {
            Ok(key) => self.key(&key),
            Err(_) => self.action(&event),
        }
    }

    /// The panel has got Godot's focus.
    #[func]
    fn got_focus(&mut self) {
        // With the mouse it is hidden, and up to the mouse.
        if self.input.grabbing || !self.owner().is_some_and(|o| o.has_focus_ex().ignore_hidden_focus(true).done()) {
            return;
        }
        let all = self.focusable();
        let to = self.input.last.filter(|n| all.contains(n)).or(self.first());
        if to.is_some() && self.focused().is_none() {
            self.set_focus(to);
        }
    }

    #[func]
    fn lost_focus(&mut self) {
        if self.focused().is_some() {
            self.set_focus(None);
        }
    }

    #[func]
    fn get_focused_element(&self) -> Option<Gd<HtmlElement>> {
        Some(HtmlElement::create(self.base().instance_id(), self.page.as_ref()?.doc.id(), self.focused()?))
    }

    /// Shows text that an input method is not done with. The selection is a start and a length.
    #[func]
    pub fn compose(&mut self, text: GString, selection: Vector2i) {
        if self.field().is_none() {
            return;
        }
        let text = text.to_string();
        let byte = |at: i32| text.char_indices().nth(at.max(0) as usize).map_or(text.len(), |(i, _)| i);
        let cursor = (byte(selection.x), byte(selection.x + selection.y.max(0)));
        self.input.composing = !text.is_empty();
        self.send(UiEvent::Ime(BlitzImeEvent::Preedit(text.clone(), Some(cursor))));
    }
}

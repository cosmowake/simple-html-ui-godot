//! Keyboard, gamepad, touch, and what has the focus.

use std::collections::HashMap;

use blitz_dom::{BoundingRect, EventDriver, LocalName, NodeId, node::TextInputData};
use blitz_traits::events::{
    BlitzImeEvent, BlitzPointerEvent, BlitzPointerId, BlitzWheelDelta, BlitzWheelEvent, DomEvent, DomEventData, EventDispatchSource,
    MouseEventButton, MouseEventButtons, PointerCoords, UiEvent,
};
use godot::{
    classes::{
        Control, DisplayServer, Input, InputEvent, InputEventJoypadButton, InputEventJoypadMotion, InputEventKey, InputEventMouseButton, InputEventPanGesture,
        InputEventScreenDrag, InputEventScreenTouch, InputMap,
        control::FocusMode, display_server,
    },
    global::{JoyButton, MouseButton},
    prelude::*,
};
use keyboard_types::{Key, Modifiers, NamedKey};

use crate::{
    element::{HtmlElement, attr_name},
    focus::{self, Direction},
    forms::{self, History},
    keys,
    panel::{self, Collector, HtmlPanel},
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
fn is_button(event: &Gd<InputEvent>, button: JoyButton, action: &str) -> bool {
    let is_it = |e: &Gd<InputEventJoypadButton>| e.get_button_index() == button && e.is_pressed();
    let is_pad = |e: Gd<InputEvent>| e.try_cast::<InputEventJoypadButton>().is_ok();
    event.clone().try_cast().is_ok_and(|e| is_it(&e)) && !InputMap::singleton().action_get_events(action).iter_shared().any(is_pad)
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
    /// Text fields and lists need to know about clicks outside of the page.
    listening: bool,
    /// The slider that is being dragged.
    sliding: Option<NodeId>,
    /// The list that is open. It may be gone by now, see `open_list`.
    open: Option<NodeId>,
    /// Where it was when its options were last put next to it, and the size of the view.
    open_at: Option<(BoundingRect, (f64, f64))>,
    undo: HashMap<NodeId, History>,
}

impl InputState {
    pub fn page_changed(&mut self) {
        *self = Self { typing: self.typing, listening: self.listening, grabbing: self.grabbing, ..Self::default() };
    }

    pub fn forget_undo(&mut self, field: NodeId) {
        self.undo.remove(&field);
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
        page.resolve();
        let open = self.open_list();
        let Some(page) = &self.page else { return vec![] };
        match open {
            Some(select) => forms::options(&page.doc, select).into_iter().filter(|&n| !focus::is_disabled(&page.doc, n)).collect(),
            None => focus::focusable(&page.doc),
        }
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
        to.is_some() || self.open_list().is_some()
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
            if is("ui_undo") || is("ui_redo") {
                return self.undo(is("ui_undo"));
            }
            let shortcut = [("ui_copy", "c"), ("ui_cut", "x"), ("ui_paste", "v")].into_iter().find(|(action, _)| is(action));
            if let Some((_, letter)) = shortcut {
                key.key = Key::Character(letter.into());
                key.modifiers = keys::ACTION;
                used = true;
                default = letter == "v" || !self.is_password();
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
            self.close_list();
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
            return self.nudge(*direction) || self.navigate(*direction);
        }
        if self.open_list().is_some() && (pressed("ui_cancel") || is_button(event, JoyButton::B, "ui_cancel")) {
            self.close_list();
            return true;
        }
        if !(pressed("ui_accept") || is_button(event, JoyButton::A, "ui_accept")) || self.focused().is_none() {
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
            let display = DisplayServer::singleton();
            if display.has_feature(display_server::Feature::IME) && let Some(window) = self.base().get_window() {
                DisplayServer::singleton().window_set_ime_active_ex(typing).window_id(window.get_window_id()).done();
            }
        }
        if typing {
            self.place_ime();
        }
        let listening = typing || self.input.open.is_some();
        if listening != self.input.listening {
            self.input.listening = listening;
            self.base_mut().set_process_input(listening);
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
        let (button, x) = (event.button, f64::from(event.coords.client_x));
        self.send(UiEvent::PointerDown(event));
        let all = self.focusable();
        let Some(page) = &self.page else { return };
        let outward: Vec<NodeId> = page.doc.get_hover_node_id().map_or(vec![], |n| focus::outward(&page.doc, n).collect());
        if let Some(&pressed) = outward.iter().find(|n| all.contains(n)) {
            self.input.last = Some(pressed);
        }
        let slider = outward.into_iter().find(|&n| forms::range(&page.doc, n).is_some() && !focus::is_disabled(&page.doc, n));
        if button == MouseEventButton::Main && slider.is_some() {
            self.input.sliding = slider;
            self.slide(x);
        }
        // Without Godot's focus, nothing could be typed into it.
        if self.owner().is_none() && self.focused().is_some() {
            self.set_focus(None);
        }
    }

    pub fn pointer_moved(&mut self, event: BlitzPointerEvent) {
        // While a slider is dragged, nothing else should light up or scroll.
        if event.buttons.is_empty() {
            self.input.sliding = None;
        }
        if self.input.sliding.is_some() { self.slide(event.coords.client_x.into()) } else { self.send(UiEvent::PointerMove(event)) }
    }

    pub fn release(&mut self, event: BlitzPointerEvent) {
        self.input.sliding = None;
        self.send(UiEvent::PointerUp(event));
    }

    fn slide(&mut self, x: f64) {
        let (Some(node), Some(page)) = (self.input.sliding, &self.page) else { return };
        let (Some(range), Some(fraction)) = (forms::range(&page.doc, node), forms::fraction_at(&page.doc, node, x)) else { return };
        self.set_range(node, range.at_fraction(fraction.clamp(0.0, 1.0)));
    }

    /// Moves the slider that has the focus. False if there is none.
    fn nudge(&mut self, direction: Direction) -> bool {
        let sign = match direction {
            Direction::Left => -1.0,
            Direction::Right => 1.0,
            _ => return false,
        };
        let (Some(node), Some(page)) = (self.focused(), &self.page) else { return false };
        let Some(range) = forms::range(&page.doc, node).filter(|_| !focus::is_disabled(&page.doc, node)) else { return false };
        self.set_range(node, range.nudged(sign));
        true
    }

    fn set_range(&mut self, node: NodeId, value: f64) {
        let Some(page) = &mut self.page else { return };
        if forms::range(&page.doc, node).is_some_and(|r| r.value != value) {
            page.doc.mutate().set_attribute(node, attr_name("value"), &value.to_string());
            self.report_input(node, &value.to_string());
        }
    }

    fn report_input(&mut self, node: NodeId, value: &str) {
        self.wake();
        let mut detail = VarDictionary::new();
        detail.set("value", &GString::from(value));
        self.report("input", node, detail);
    }

    fn report(&mut self, name: &str, node: NodeId, detail: VarDictionary) {
        let Some(page) = &self.page else { return };
        let element = HtmlElement::create(self.base().instance_id(), page.doc.id(), node);
        self.base_mut().emit_signal("dom_event", &[StringName::from(name).to_variant(), element.to_variant(), detail.to_variant()]);
    }

    /// Opens and closes lists, and chooses from them.
    fn clicked(&mut self, node: NodeId) {
        let Some(page) = &self.page else { return };
        let list = forms::closest(&page.doc, node, "select");
        let option = forms::closest(&page.doc, node, "option").filter(|_| list.is_some());
        match (list, option) {
            (Some(list), Some(option)) => self.choose(list, option),
            (Some(list), None) if forms::closest(&page.doc, node, "select-list").is_none() => {
                let was_open = self.open_list() == Some(list);
                self.close_list();
                if !was_open {
                    self.show_list(list);
                }
            }
            (Some(_), None) => {}
            (None, _) => self.close_list(),
        }
    }

    /// The list that is open. Scripts may have removed or hidden it.
    fn open_list(&mut self) -> Option<NodeId> {
        let (list, page) = (self.input.open?, self.page.as_ref()?);
        if focus::is_shown(&page.doc, list) {
            return Some(list);
        }
        self.close_list();
        None
    }

    /// Keeps the options of an open list next to it. To be called after layout.
    pub fn place_list(&mut self) {
        let Some(list) = self.open_list() else { return };
        let size = self.base().get_size();
        let view = (f64::from(size.x), f64::from(size.y));
        let Some(page) = &mut self.page else { return };
        let at = page.doc.get_client_bounding_rect(list).map(|rect| (rect, view));
        if at != self.input.open_at {
            self.input.open_at = at;
            forms::place_list(&mut page.doc, list, view, |doc| doc.resolve(panel::now()));
        }
    }

    fn show_list(&mut self, list: NodeId) {
        let Some(page) = &mut self.page else { return };
        page.doc.mutate().set_attribute(list, attr_name("open"), "");
        page.resolve();
        self.input.open = Some(list);
        self.input.open_at = None;
        self.place_list();
        self.wake();
        let chosen = self.page.as_ref().and_then(|p| forms::chosen(&p.doc, list));
        if self.owner().is_some() && chosen.is_some() {
            self.set_focus(chosen);
        }
        self.follow_focus();
    }

    fn close_list(&mut self) {
        let Some(list) = self.input.open.take() else { return };
        let Some(page) = &mut self.page else { return };
        if page.doc.get_node(list).is_some() {
            page.doc.mutate().clear_attribute(list, attr_name("open"));
        }
        self.wake();
        let Some(page) = &self.page else { return };
        if self.focused().is_some_and(|n| focus::outward(&page.doc, n).any(|n| n == list)) {
            let to = focus::is_shown(&page.doc, list).then_some(list);
            self.set_focus(to);
        }
        self.follow_focus();
    }

    fn choose(&mut self, list: NodeId, option: NodeId) {
        let Some(page) = &mut self.page else { return };
        let is_new = forms::chosen(&page.doc, list) != Some(option);
        let value = forms::option_value(&page.doc, option);
        forms::choose(&mut page.doc, list, option);
        self.close_list();
        if is_new {
            self.report_input(list, &value);
        }
    }

    fn is_password(&self) -> bool {
        let (Some(page), Some(node)) = (&self.page, self.focused()) else { return false };
        forms::attr(&page.doc, node, "type") == Some("password")
    }

    /// Or redo.
    fn undo(&mut self, back: bool) -> bool {
        let (Some(node), Some(page)) = (self.focused(), &mut self.page) else { return false };
        let Some(now) = forms::snapshot(&page.doc, node) else { return false };
        if let Some(to) = self.input.undo.entry(node).or_default().step(now, back) {
            forms::restore(&mut page.doc, node, &to);
            self.report_input(node, &to.0);
        }
        true
    }

    fn touch(&mut self, position: Vector2, index: i32, what: Touch) {
        let event = self.finger(position, index);
        match (what, self.input.finger) {
            (Touch::Down, None) => {
                self.input.finger = Some(index);
                self.press(event);
            }
            (Touch::Move, Some(i)) if i == index => self.pointer_moved(event),
            (Touch::Up, Some(i)) if i == index => {
                self.input.finger = None;
                self.release(event);
            }
            (Touch::Cancel, Some(i)) if i == index => {
                self.input.finger = None;
                self.input.sliding = None;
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
                self.close_list();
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
        let mut seen = vec![];
        let field = self.focused().and_then(|n| Some((n, forms::snapshot(&self.page.as_ref()?.doc, n)?)));
        let Some(page) = &mut self.page else { return };
        let pressed = &mut self.input.pressed;
        f(&mut EventDriver::new(&mut page.doc, Collector { seen: &mut seen, key, cancel, pressed, released: false }));
        if let Some((node, before)) = field
            && let Some((after, _)) = forms::snapshot(&page.doc, node)
            && before.0 != after
        {
            self.input.undo.entry(node).or_default().changed(before, &after);
        }
        let id = page.doc.id();
        self.wake();
        let same = |panel: &Self| panel.page.as_ref().is_some_and(|p| p.doc.id() == id);
        for (name, node, detail) in seen {
            // Scripts may load another page.
            if same(self) {
                self.report(name, node, detail);
            }
            if name == "click" && same(self) {
                self.clicked(node);
            }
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
        self.close_list();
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

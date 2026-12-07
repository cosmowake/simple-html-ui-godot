//! Keys of Godot as a page knows them.

use blitz_traits::events::{BlitzKeyEvent, KeyState};
use godot::{
    classes::{InputEventKey, InputEventWithModifiers, Os},
    global::Key as GodotKey,
    prelude::*,
};
use keyboard_types::{Code, Key, Location, Modifiers, NamedKey};

/// What copy, cut and paste are held down with.
pub const ACTION: Modifiers = if cfg!(target_os = "macos") { Modifiers::META } else { Modifiers::CONTROL };

pub fn modifiers(event: &Gd<InputEventWithModifiers>) -> Modifiers {
    let mut out = Modifiers::empty();
    out.set(Modifiers::SHIFT, event.is_shift_pressed());
    out.set(Modifiers::CONTROL, event.is_ctrl_pressed());
    out.set(Modifiers::ALT, event.is_alt_pressed());
    out.set(Modifiers::META, event.is_meta_pressed());
    out
}

fn key(event: &Gd<InputEventKey>) -> Key {
    if let Some(c) = char::from_u32(event.get_unicode()).filter(|c| !c.is_control()) {
        return Key::Character(c.to_string());
    }
    let code = event.get_keycode();
    let name = match code {
        GodotKey::LEFT => "ArrowLeft",
        GodotKey::RIGHT => "ArrowRight",
        GodotKey::UP => "ArrowUp",
        GodotKey::DOWN => "ArrowDown",
        GodotKey::KP_ENTER => "Enter",
        GodotKey::BACKTAB => "Tab",
        GodotKey::SPACE => " ",
        GodotKey::CTRL => "Control",
        GodotKey::ALT => "Alt",
        GodotKey::META => "Meta",
        _ => &Os::singleton().get_keycode_string(code).to_string().replace("Kp ", ""),
    };
    // A letter, when something like Ctrl is held down with it.
    let name = if name.chars().count() == 1 && !event.is_shift_pressed() { &name.to_lowercase() } else { name };
    name.parse().unwrap_or(Key::Named(NamedKey::Unidentified))
}

pub fn event(event: &Gd<InputEventKey>) -> BlitzKeyEvent {
    BlitzKeyEvent {
        key: key(event),
        code: Code::Unidentified,
        modifiers: modifiers(&event.clone().upcast()),
        location: Location::Standard,
        is_auto_repeating: event.is_echo(),
        is_composing: false,
        state: if event.is_pressed() { KeyState::Pressed } else { KeyState::Released },
        text: None,
    }
}

/// For GDScript.
pub fn detail(event: &Gd<InputEventKey>) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("key", &GString::from(&key(event).to_string()));
    out.set("keycode", event.get_keycode());
    out.set("echo", event.is_echo());
    out.set("shift", event.is_shift_pressed());
    out.set("ctrl", event.is_ctrl_pressed());
    out.set("alt", event.is_alt_pressed());
    out.set("meta", event.is_meta_pressed());
    out
}

/// What a key does in a text field, as macOS calls it, which Blitz understands on every system.
/// Going by Godot's actions makes it work as in Godot's own fields.
const COMMANDS: [(&str, &str); 13] = [
    ("ui_text_backspace_all_to_left", "deleteToBeginningOfLine"),
    ("ui_text_backspace_word", "deleteWordBackward"),
    ("ui_text_backspace", "deleteBackward"),
    ("ui_text_delete_all_to_right", "deleteToEndOfLine"),
    ("ui_text_delete_word", "deleteWordForward"),
    ("ui_text_delete", "deleteForward"),
    ("ui_text_caret_document_start", "moveToBeginningOfDocument"),
    ("ui_text_caret_document_end", "moveToEndOfDocument"),
    ("ui_text_caret_line_start", "moveToBeginningOfLine"),
    ("ui_text_caret_line_end", "moveToEndOfLine"),
    ("ui_text_caret_word_left", "moveWordLeft"),
    ("ui_text_caret_word_right", "moveWordRight"),
    ("ui_text_select_all", "selectAll"),
];
const ARROWS: [(&str, &str); 4] = [
    ("ui_text_caret_left", "moveLeft"),
    ("ui_text_caret_right", "moveRight"),
    ("ui_text_caret_up", "moveUp"),
    ("ui_text_caret_down", "moveDown"),
];

pub fn command(event: &Gd<InputEventKey>) -> Option<String> {
    let mut plain = event.duplicate_resource();
    plain.set_shift_pressed(false);
    let is = |action: &str| plain.is_action_ex(action).exact_match(true).done();
    let (_, name) = COMMANDS.iter().chain(&ARROWS).find(|(action, _)| is(action))?;
    let select = event.is_shift_pressed() && name.starts_with("move");
    Some(format!("{name}{}:", if select { "AndModifySelection" } else { "" }))
}

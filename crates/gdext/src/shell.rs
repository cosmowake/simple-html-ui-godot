use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use blitz_traits::shell::{ClipboardError, ShellProvider};
use cursor_icon::CursorIcon;
use godot::{classes::{DisplayServer, control::CursorShape}, obj::Singleton};

/// What a page wants from the world around it.
#[derive(Default)]
pub struct Shell {
    redraw: AtomicBool,
    paste: AtomicBool,
    cursor: Mutex<CursorIcon>,
}

impl Shell {
    pub fn take_redraw(&self) -> bool {
        self.redraw.swap(false, Ordering::Relaxed)
    }

    pub fn take_paste(&self) -> bool {
        self.paste.swap(false, Ordering::Relaxed)
    }

    pub fn cursor(&self) -> CursorShape {
        match *self.cursor.lock().unwrap() {
            CursorIcon::Text | CursorIcon::VerticalText => CursorShape::IBEAM,
            CursorIcon::Pointer => CursorShape::POINTING_HAND,
            CursorIcon::Crosshair | CursorIcon::Cell => CursorShape::CROSS,
            CursorIcon::Wait => CursorShape::WAIT,
            CursorIcon::Progress => CursorShape::BUSY,
            CursorIcon::Grab | CursorIcon::Grabbing => CursorShape::DRAG,
            CursorIcon::Copy | CursorIcon::Alias => CursorShape::CAN_DROP,
            CursorIcon::NoDrop | CursorIcon::NotAllowed => CursorShape::FORBIDDEN,
            CursorIcon::NResize | CursorIcon::SResize | CursorIcon::NsResize => CursorShape::VSIZE,
            CursorIcon::EResize | CursorIcon::WResize | CursorIcon::EwResize => CursorShape::HSIZE,
            CursorIcon::NeResize | CursorIcon::SwResize | CursorIcon::NeswResize => CursorShape::BDIAGSIZE,
            CursorIcon::NwResize | CursorIcon::SeResize | CursorIcon::NwseResize => CursorShape::FDIAGSIZE,
            CursorIcon::Move | CursorIcon::AllScroll | CursorIcon::AllResize => CursorShape::MOVE,
            CursorIcon::RowResize => CursorShape::VSPLIT,
            CursorIcon::ColResize => CursorShape::HSPLIT,
            CursorIcon::Help => CursorShape::HELP,
            _ => CursorShape::ARROW,
        }
    }
}

impl ShellProvider for Shell {
    fn request_redraw(&self) {
        self.redraw.store(true, Ordering::Relaxed);
    }

    fn set_cursor(&self, icon: Option<CursorIcon>) {
        *self.cursor.lock().unwrap() = icon.unwrap_or_default();
    }

    /// Later: the page cannot take text while it is still busy with the key that asked for it.
    fn request_clipboard_text(&self) -> Result<(), ClipboardError> {
        self.paste.store(true, Ordering::Relaxed);
        Ok(())
    }

    fn set_clipboard_text(&self, text: String) -> Result<(), ClipboardError> {
        DisplayServer::singleton().clipboard_set(&text);
        Ok(())
    }
}

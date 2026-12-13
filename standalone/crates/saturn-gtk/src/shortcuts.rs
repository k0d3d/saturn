//! Back navigation shared by Saturn's windows: Escape, the conventional
//! keyboard shortcuts and the mouse's back button all invoke one action.

use gtk::gdk::{Key, ModifierType};
use gtk::glib::prelude::ObjectExt;
use gtk::prelude::*;
use std::rc::Rc;

/// The hardware button number X11 reports for a mouse's back (X1) button.
pub const BACK_BUTTON: u32 = 8;

/// True for the mouse button that conventionally means "go back".
pub fn is_back_button(button: u32) -> bool {
    button == BACK_BUTTON
}

/// True for a key combination that conventionally means "go back".
///
/// `editing` is true when a text field has focus: unmodified Backspace and
/// Delete must keep editing text there, while Alt combinations always back out.
pub fn is_back_key(key: Key, state: ModifierType, editing: bool) -> bool {
    const NAV_MODIFIERS: ModifierType = ModifierType::ALT_MASK
        .union(ModifierType::CONTROL_MASK)
        .union(ModifierType::SHIFT_MASK)
        .union(ModifierType::SUPER_MASK)
        .union(ModifierType::META_MASK);
    let modifiers = state & NAV_MODIFIERS;
    if modifiers == ModifierType::ALT_MASK && (key == Key::Left || key == Key::BackSpace) {
        return true;
    }
    modifiers.is_empty() && !editing && matches!(key, Key::BackSpace | Key::Delete)
}

/// True when focus is inside a text field, where plain Backspace and Delete
/// belong to the text rather than navigation.
fn editing(window: &gtk::Widget) -> bool {
    let focus = window
        .downcast_ref::<gtk::Root>()
        .and_then(gtk::prelude::RootExt::focus)
        .or_else(|| window.root().and_then(|root| root.focus()));
    let Some(mut widget) = focus else {
        return false;
    };
    loop {
        if widget.is::<gtk::Editable>() || widget.is::<gtk::TextView>() {
            return true;
        }
        let Some(parent) = widget.parent() else {
            return false;
        };
        widget = parent;
    }
}

/// Attach Escape, the back keys and the mouse back button to a window.
pub fn bind_back(window: &impl IsA<gtk::Widget>, on_back: Rc<dyn Fn()>) {
    let root = window.upcast_ref::<gtk::Widget>().clone();
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let on_key = Rc::clone(&on_back);
    keys.connect_key_pressed(move |_, key, _, state| {
        if key == Key::Escape || is_back_key(key, state, editing(&root)) {
            on_key();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    window.add_controller(keys);

    let click = gtk::GestureClick::new();
    click.set_button(BACK_BUTTON);
    let on_click = Rc::clone(&on_back);
    click.connect_pressed(move |gesture, _, _, _| {
        let button: u32 = gesture.property("button");
        if is_back_button(button) {
            on_click();
        }
    });
    window.add_controller(click);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_back_button_is_recognised() {
        assert!(is_back_button(8));
        assert!(!is_back_button(1));
        assert!(!is_back_button(9));
    }

    #[test]
    fn alt_left_and_alt_backspace_work_while_editing_text() {
        assert!(is_back_key(Key::Left, ModifierType::ALT_MASK, true));
        assert!(is_back_key(Key::BackSpace, ModifierType::ALT_MASK, true));
    }

    #[test]
    fn plain_backspace_and_delete_go_back_only_outside_text_fields() {
        assert!(is_back_key(Key::BackSpace, ModifierType::empty(), false));
        assert!(is_back_key(Key::Delete, ModifierType::empty(), false));
        assert!(!is_back_key(Key::BackSpace, ModifierType::empty(), true));
        assert!(!is_back_key(Key::Delete, ModifierType::empty(), true));
    }

    #[test]
    fn unrelated_keys_do_not_navigate_back() {
        assert!(!is_back_key(Key::Left, ModifierType::empty(), false));
        assert!(!is_back_key(Key::Delete, ModifierType::CONTROL_MASK, false));
        assert!(!is_back_key(Key::Escape, ModifierType::empty(), false));
    }
}

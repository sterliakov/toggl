//! Ctrl+A for non-Latin layouts: `text_input` matches the logical key
//! `Character("a")`, so on e.g. the Russian layout (A is "ф") it does nothing.

use iced::advanced::widget::operation::{Focusable, TextInput};
use iced::advanced::widget::{operate, Id, Operation};
use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Key, Modifiers};
use iced::{Rectangle, Task};

/// Ctrl + the physical A key that produces a non-ASCII character.
/// ASCII is left to `text_input` itself (Ctrl+A on Latin layouts) and keeps
/// its own meaning on e.g. AZERTY, where the A key types "q".
pub fn is_select_all_on_foreign_layout(
    key: &Key,
    physical: Physical,
    modifiers: Modifiers,
) -> bool {
    modifiers.command()
        && physical == Physical::Code(Code::KeyA)
        && matches!(key, Key::Character(c) if !c.is_ascii())
}

/// Selects all text in the focused `text_input`, with or without an id.
pub fn select_all_focused<T: Send + 'static>() -> Task<T> {
    struct SelectAllFocused {
        focused: bool,
    }

    impl<T> Operation<T> for SelectAllFocused {
        fn container(
            &mut self,
            _id: Option<&Id>,
            _bounds: Rectangle,
            operate_on_children: &mut dyn FnMut(&mut dyn Operation<T>),
        ) {
            operate_on_children(self);
        }

        // A `text_input` reports `focusable` right before `text_input`.
        fn focusable(&mut self, state: &mut dyn Focusable, _id: Option<&Id>) {
            self.focused = state.is_focused();
        }

        fn text_input(&mut self, state: &mut dyn TextInput, _id: Option<&Id>) {
            if self.focused {
                state.select_all();
            }
            self.focused = false;
        }
    }

    operate(SelectAllFocused { focused: false })
}

#[cfg(test)]
mod test {
    use iced::keyboard::key::{Code, Physical};
    use iced::keyboard::{Key, Modifiers};

    use super::is_select_all_on_foreign_layout as matches_ctrl_a;

    fn ch(c: &str) -> Key {
        Key::Character(c.into())
    }

    const A: Physical = Physical::Code(Code::KeyA);

    #[test]
    fn cyrillic_ctrl_a_matches() {
        assert!(matches_ctrl_a(&ch("ф"), A, Modifiers::CTRL));
    }

    #[test]
    fn latin_ctrl_a_left_to_text_input() {
        assert!(!matches_ctrl_a(&ch("a"), A, Modifiers::CTRL));
        assert!(!matches_ctrl_a(&ch("A"), A, Modifiers::CTRL));
    }

    #[test]
    fn needs_ctrl() {
        assert!(!matches_ctrl_a(&ch("ф"), A, Modifiers::empty()));
    }

    #[test]
    fn other_physical_key_ignored() {
        let s = Physical::Code(Code::KeyS);
        assert!(!matches_ctrl_a(&ch("ы"), s, Modifiers::CTRL));
    }
}

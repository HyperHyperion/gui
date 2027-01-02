// SPDX-License-Identifier: AGPL-3.0-only
//! The function of each key of the computer in a 3270 terminal.

use egui::{Event, Key as Physical, Modifiers};
use openpcomm_core::keyboard::Key;

/// A thing that the user does in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key of the terminal.
    Key(Key),
    /// Text from the keyboard.
    Text(String),
    /// Text from the clipboard.
    Paste(String),
    /// Copies the selected text.
    Copy,
}

/// Finds the things that the user does.
///
/// - `events`: the events of one frame.
pub fn inputs(events: &[Event]) -> Vec<Input> {
    // Some systems also give the character for Alt with a number.
    let is_alt_key = events.iter().any(|event| match event {
        Event::Key { key, pressed: true, modifiers, .. } => {
            modifiers.alt && terminal_key(*key, *modifiers).is_some()
        }
        _ => false,
    });
    events
        .iter()
        .filter_map(|event| match event {
            Event::Text(text) if !is_alt_key => Some(Input::Text(text.clone())),
            Event::Paste(text) => Some(Input::Paste(text.clone())),
            Event::Copy => Some(Input::Copy),
            Event::Key { key, pressed: true, modifiers, .. } => {
                terminal_key(*key, *modifiers).map(Input::Key)
            }
            _ => None,
        })
        .collect()
}

/// Returns the function of a key.
///
/// - `key`: the key.
/// - `modifiers`: the keys Shift, Ctrl and Alt.
fn terminal_key(key: Physical, modifiers: Modifiers) -> Option<Key> {
    let Modifiers { alt, ctrl, shift, .. } = modifiers;
    // Windows gives Ctrl and Alt for the key AltGr, which types a character.
    if alt && ctrl {
        return None;
    }
    if let Some(number) = function_number(key) {
        return Some(Key::Pf(if shift && number <= 12 { number + 12 } else { number }));
    }
    Some(match key {
        Physical::Num1 if alt => Key::Pa(1),
        Physical::Num2 if alt => Key::Pa(2),
        Physical::Num3 if alt => Key::Pa(3),
        Physical::A if ctrl => Key::Attention,
        Physical::D if ctrl => Key::Duplicate,
        Physical::E if ctrl => Key::EraseEndOfField,
        Physical::F if ctrl => Key::FieldMark,
        Physical::L if ctrl => Key::Clear,
        Physical::R if ctrl => Key::Reset,
        Physical::S if ctrl => Key::SysReq,
        Physical::U if ctrl => Key::EraseInput,
        // The window uses Ctrl and Tab for its own tabs.
        Physical::Tab if ctrl => return None,
        Physical::Tab if shift => Key::BackTab,
        Physical::Tab => Key::Tab,
        Physical::Enter if shift || ctrl => Key::NewLine,
        Physical::Enter => Key::Enter,
        Physical::Escape => Key::Reset,
        Physical::PageUp => Key::Pf(7),
        Physical::PageDown => Key::Pf(8),
        Physical::Home => Key::Home,
        Physical::End => Key::EndOfField,
        Physical::Insert => Key::Insert,
        Physical::Delete if ctrl => Key::DeleteWord,
        Physical::Delete => Key::Delete,
        Physical::Backspace => Key::Backspace,
        Physical::ArrowUp => Key::Up,
        Physical::ArrowDown => Key::Down,
        Physical::ArrowLeft if ctrl => Key::PreviousWord,
        Physical::ArrowRight if ctrl => Key::NextWord,
        Physical::ArrowLeft => Key::Left,
        Physical::ArrowRight => Key::Right,
        _ => return None,
    })
}

/// Returns the number of a function key from F1 to F24.
///
/// - `key`: the key.
fn function_number(key: Physical) -> Option<u8> {
    let number = key.name().strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&number).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the event for a key.
    fn press(key: Physical, modifiers: Modifiers) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn keys_have_their_functions() {
        for (key, modifiers, expected) in [
            (Physical::F3, Modifiers::NONE, Some(Key::Pf(3))),
            (Physical::F3, Modifiers::SHIFT, Some(Key::Pf(15))),
            (Physical::F15, Modifiers::NONE, Some(Key::Pf(15))),
            (Physical::F, Modifiers::NONE, None),
            (Physical::F, Modifiers::CTRL, Some(Key::FieldMark)),
            (Physical::Enter, Modifiers::NONE, Some(Key::Enter)),
            (Physical::Tab, Modifiers::SHIFT, Some(Key::BackTab)),
            (Physical::E, Modifiers::CTRL | Modifiers::ALT, None),
        ] {
            assert_eq!(terminal_key(key, modifiers), expected, "{key:?} {modifiers:?}");
        }
    }

    #[test]
    fn alt_with_a_number_types_nothing() {
        let events = [press(Physical::Num1, Modifiers::ALT), Event::Text("1".into())];
        assert_eq!(inputs(&events), [Input::Key(Key::Pa(1))]);
        assert_eq!(inputs(&events[1..]), [Input::Text("1".into())]);
    }
}

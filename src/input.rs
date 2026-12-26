//! Turns key presses and mouse actions into the bytes a shell understands.
//!
//! A terminal doesn't send "the Up key was pressed". It sends a short run of
//! bytes agreed on in the 1970s, usually starting with ESC (byte 0x1b). Up is
//! ESC [ A, for example. Those runs are called escape sequences.

use eframe::egui::{Key, Modifiers};

/// Bytes for keys that don't produce text. Returns `None` for plain letters,
/// which arrive separately as text events.
///
/// `app_cursor` is a mode that some full-screen programs turn on. It changes
/// what the arrow keys send.
pub fn encode_key(key: Key, mods: Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    // Ctrl+Alt is how Windows reports AltGr, which types characters.
    let alt_gr = mods.ctrl && mods.alt;

    let simple: Option<&[u8]> = match key {
        Key::Enter => Some(b"\r"),
        Key::Tab if mods.shift => Some(b"\x1b[Z"),
        Key::Tab => Some(b"\t"),
        Key::Escape => Some(b"\x1b"),
        // Ctrl+Backspace deletes a word, as it does elsewhere in Windows.
        Key::Backspace if mods.ctrl => Some(b"\x08"),
        Key::Backspace => Some(b"\x7f"),
        Key::Space if mods.ctrl && !alt_gr => Some(b"\0"),
        _ => None,
    };
    if let Some(bytes) = simple {
        let mut out = Vec::new();
        if mods.alt && !matches!(key, Key::Tab | Key::Escape) {
            out.push(0x1b);
        }
        out.extend_from_slice(bytes);
        return Some(out);
    }

    // Shift, Alt and Ctrl are packed into one number: 1 + shift + 2*alt + 4*ctrl.
    let held = 1 + mods.shift as u8 + 2 * mods.alt as u8 + 4 * mods.ctrl as u8;

    let letter = match key {
        Key::ArrowUp => Some('A'),
        Key::ArrowDown => Some('B'),
        Key::ArrowRight => Some('C'),
        Key::ArrowLeft => Some('D'),
        Key::End => Some('F'),
        Key::Home => Some('H'),
        Key::F1 => Some('P'),
        Key::F2 => Some('Q'),
        Key::F3 => Some('R'),
        Key::F4 => Some('S'),
        _ => None,
    };
    if let Some(letter) = letter {
        let function_key = matches!(key, Key::F1 | Key::F2 | Key::F3 | Key::F4);
        let text = if held > 1 {
            format!("\x1b[1;{held}{letter}")
        } else if app_cursor || function_key {
            format!("\x1bO{letter}")
        } else {
            format!("\x1b[{letter}")
        };
        return Some(text.into_bytes());
    }

    let number = match key {
        Key::Insert => Some(2),
        Key::Delete => Some(3),
        Key::PageUp => Some(5),
        Key::PageDown => Some(6),
        Key::F5 => Some(15),
        Key::F6 => Some(17),
        Key::F7 => Some(18),
        Key::F8 => Some(19),
        Key::F9 => Some(20),
        Key::F10 => Some(21),
        Key::F11 => Some(23),
        Key::F12 => Some(24),
        _ => None,
    };
    if let Some(number) = number {
        let text = if held > 1 {
            format!("\x1b[{number};{held}~")
        } else {
            format!("\x1b[{number}~")
        };
        return Some(text.into_bytes());
    }

    if mods.ctrl && !alt_gr {
        // Ctrl+A is byte 1, Ctrl+B is byte 2, and so on. Ctrl+C is byte 3,
        // which the shell treats as "stop what's running".
        let byte = match key {
            Key::OpenBracket => 0x1b,
            Key::Backslash => 0x1c,
            Key::CloseBracket => 0x1d,
            Key::Slash | Key::Minus => 0x1f,
            _ => match key.name().as_bytes() {
                [letter @ b'A'..=b'Z'] => letter - b'A' + 1,
                _ => return None,
            },
        };
        return Some(vec![byte]);
    }
    None
}

/// Prepares clipboard text for the shell.
///
/// In "bracketed" mode the program asked us to mark where a paste starts and
/// ends, so that it can tell pasted text from typed text.
pub fn encode_paste(text: &str, bracketed: bool) -> Vec<u8> {
    // Drop ESC, so that copied text can't smuggle in commands for the terminal
    // or fake the end marker.
    let clean = text
        .replace("\r\n", "\r")
        .replace('\n', "\r")
        .replace('\x1b', "");
    if bracketed {
        format!("\x1b[200~{clean}\x1b[201~").into_bytes()
    } else {
        clean.into_bytes()
    }
}

/// A mouse action, for programs that asked to hear about the mouse.
/// `button` is 0 left, 1 middle, 2 right, 64 wheel up, 65 wheel down.
/// `column` and `row` count from 0.
pub fn encode_mouse(
    button: u8,
    mods: Modifiers,
    motion: bool,
    pressed: bool,
    column: usize,
    row: usize,
) -> Vec<u8> {
    let code = button
        + 4 * mods.shift as u8
        + 8 * mods.alt as u8
        + 16 * mods.ctrl as u8
        + 32 * motion as u8;
    let end = if pressed { 'M' } else { 'm' };
    format!("\x1b[<{code};{};{}{end}", column + 1, row + 1).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key, mods: Modifiers) -> Option<Vec<u8>> {
        encode_key(key, mods, false)
    }

    #[test]
    fn control_letters() {
        assert_eq!(key(Key::C, Modifiers::CTRL), Some(vec![3]));
        assert_eq!(key(Key::Z, Modifiers::CTRL), Some(vec![26]));
        assert_eq!(key(Key::Space, Modifiers::CTRL), Some(vec![0]));
    }

    #[test]
    fn plain_letters_and_alt_gr_are_left_to_text_events() {
        assert_eq!(key(Key::A, Modifiers::NONE), None);
        assert_eq!(key(Key::Space, Modifiers::NONE), None);
        assert_eq!(key(Key::Q, Modifiers::CTRL | Modifiers::ALT), None);
    }

    #[test]
    fn arrows() {
        assert_eq!(key(Key::ArrowUp, Modifiers::NONE).unwrap(), b"\x1b[A");
        assert_eq!(
            encode_key(Key::ArrowUp, Modifiers::NONE, true).unwrap(),
            b"\x1bOA"
        );
        assert_eq!(key(Key::ArrowLeft, Modifiers::CTRL).unwrap(), b"\x1b[1;5D");
    }

    #[test]
    fn editing_keys() {
        assert_eq!(key(Key::Tab, Modifiers::SHIFT).unwrap(), b"\x1b[Z");
        assert_eq!(key(Key::Backspace, Modifiers::NONE).unwrap(), b"\x7f");
        assert_eq!(key(Key::Delete, Modifiers::NONE).unwrap(), b"\x1b[3~");
        assert_eq!(key(Key::F5, Modifiers::SHIFT).unwrap(), b"\x1b[15;2~");
    }

    #[test]
    fn paste_cannot_escape_its_brackets() {
        assert_eq!(encode_paste("a\r\nb\nc", false), b"a\rb\rc");
        assert_eq!(
            encode_paste("x\x1b[201~rm", true),
            b"\x1b[200~x[201~rm\x1b[201~"
        );
    }

    #[test]
    fn mouse() {
        assert_eq!(
            encode_mouse(0, Modifiers::NONE, false, true, 0, 0),
            b"\x1b[<0;1;1M"
        );
        assert_eq!(
            encode_mouse(65, Modifiers::NONE, false, true, 9, 4),
            b"\x1b[<65;10;5M"
        );
    }
}

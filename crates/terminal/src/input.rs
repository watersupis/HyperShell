use alacritty_terminal::term::TermMode;
use gpui::Keystroke;

fn normalize_ascii_letter_case(text: &str, capslock_on: bool, shift: bool) -> String {
    if text.len() == 1 {
        let b = text.as_bytes()[0];
        if b.is_ascii_alphabetic() {
            let want_upper = capslock_on ^ shift;
            let ch = if want_upper {
                b.to_ascii_uppercase() as char
            } else {
                b.to_ascii_lowercase() as char
            };
            return ch.to_string();
        }
    }
    text.to_string()
}

pub fn keystroke_to_bytes(keystroke: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    keystroke_to_bytes_with_capslock(keystroke, mode, false)
}

pub fn keystroke_to_bytes_with_capslock(
    keystroke: &Keystroke,
    mode: TermMode,
    capslock_on: bool,
) -> Option<Vec<u8>> {
    let app_cursor = mode.contains(TermMode::APP_CURSOR);
    let mods = &keystroke.modifiers;

    // Ctrl+letter -> ASCII control code (0x01..=0x1a)
    if mods.control && !mods.alt && !mods.platform {
        if keystroke.key.len() == 1 {
            let b = keystroke.key.as_bytes()[0].to_ascii_lowercase();
            if b.is_ascii_lowercase() {
                return Some(vec![b - b'a' + 1]);
            }
            match b {
                b'[' | b'3' => return Some(vec![0x1b]),
                b'\\' | b'4' => return Some(vec![0x1c]),
                b']' | b'5' => return Some(vec![0x1d]),
                b'^' | b'6' => return Some(vec![0x1e]),
                b'_' | b'7' => return Some(vec![0x1f]),
                b' ' | b'2' => return Some(vec![0x00]),
                _ => {}
            }
        }
    }

    let bytes: Vec<u8> = match keystroke.key.as_str() {
        "enter" => vec![b'\r'],
        "backspace" => vec![0x7f],
        "tab" => {
            if mods.shift {
                b"\x1b[Z".to_vec()
            } else {
                vec![b'\t']
            }
        }
        "escape" => vec![0x1b],
        "space" => vec![b' '],
        "up" => if app_cursor { b"\x1bOA" } else { b"\x1b[A" }.to_vec(),
        "down" => if app_cursor { b"\x1bOB" } else { b"\x1b[B" }.to_vec(),
        "right" => if app_cursor { b"\x1bOC" } else { b"\x1b[C" }.to_vec(),
        "left" => if app_cursor { b"\x1bOD" } else { b"\x1b[D" }.to_vec(),
        "home" => if app_cursor { b"\x1bOH" } else { b"\x1b[H" }.to_vec(),
        "end" => if app_cursor { b"\x1bOF" } else { b"\x1b[F" }.to_vec(),
        "insert" => b"\x1b[2~".to_vec(),
        "delete" => b"\x1b[3~".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        "f1" => b"\x1bOP".to_vec(),
        "f2" => b"\x1bOQ".to_vec(),
        "f3" => b"\x1bOR".to_vec(),
        "f4" => b"\x1bOS".to_vec(),
        "f5" => b"\x1b[15~".to_vec(),
        "f6" => b"\x1b[17~".to_vec(),
        "f7" => b"\x1b[18~".to_vec(),
        "f8" => b"\x1b[19~".to_vec(),
        "f9" => b"\x1b[20~".to_vec(),
        "f10" => b"\x1b[21~".to_vec(),
        "f11" => b"\x1b[23~".to_vec(),
        "f12" => b"\x1b[24~".to_vec(),
        _ => {
            if let Some(ref ch) = keystroke.key_char {
                let text = normalize_ascii_letter_case(ch, capslock_on, mods.shift);
                if mods.alt && !mods.control {
                    let mut out = vec![0x1b];
                    out.extend_from_slice(text.as_bytes());
                    out
                } else {
                    text.into_bytes()
                }
            } else if keystroke.key.len() == 1 && !mods.control && !mods.platform {
                let text = normalize_ascii_letter_case(&keystroke.key, capslock_on, mods.shift);
                if mods.alt {
                    let mut out = vec![0x1b];
                    out.extend_from_slice(text.as_bytes());
                    out
                } else {
                    text.into_bytes()
                }
            } else {
                return None;
            }
        }
    };

    Some(bytes)
}

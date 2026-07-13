#![allow(dead_code)]

use agent_desktop_core::{
    action::Modifier,
    error::{AdapterError, ErrorCode},
};

/// Maps a `Modifier` to its Windows virtual-key code. `Cmd` maps to the left
/// Windows key, matching the cross-platform convention that the platform
/// "super" modifier is the command key.
pub(crate) fn modifier_vk(m: &Modifier) -> u16 {
    match m {
        Modifier::Cmd => 0x5B,
        Modifier::Ctrl => 0x11,
        Modifier::Alt => 0x12,
        Modifier::Shift => 0x10,
    }
}

/// Maps a key name to a Windows virtual-key code. The accepted names mirror the
/// macOS adapter's vocabulary: `a`-`z`, `0`-`9`, `f1`-`f12`, arrows, editing
/// keys, modifiers, and single-character US-layout punctuation.
pub(crate) fn key_name_to_vk(key: &str) -> Result<u16, AdapterError> {
    if key.len() == 1 {
        let ch = key.as_bytes()[0];
        if ch.is_ascii_lowercase() {
            return Ok((ch.to_ascii_uppercase()) as u16);
        }
        if ch.is_ascii_uppercase() {
            return Ok(ch as u16);
        }
        if ch.is_ascii_digit() {
            return Ok(ch as u16);
        }
    }
    let vk = match key {
        "return" | "enter" => 0x0D,
        "escape" | "esc" => 0x1B,
        "tab" => 0x09,
        "space" => 0x20,
        "delete" | "backspace" => 0x08,
        "forwarddelete" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "left" => 0x25,
        "right" => 0x27,
        "down" => 0x28,
        "up" => 0x26,
        "cmd" | "command" => 0x5B,
        "shift" => 0x10,
        "alt" | "option" => 0x12,
        "ctrl" | "control" => 0x11,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        ";" => 0xBA,
        "=" => 0xBB,
        "," => 0xBC,
        "-" => 0xBD,
        "." => 0xBE,
        "/" => 0xBF,
        "`" => 0xC0,
        "[" => 0xDB,
        "\\" => 0xDC,
        "]" => 0xDD,
        "'" => 0xDE,
        other => {
            return Err(AdapterError::new(
                ErrorCode::InvalidArgs,
                format!("Unknown key: '{other}'"),
            )
            .with_suggestion(
                "Valid keys: a-z, 0-9, return, escape, tab, space, delete, left, right, up, down, f1-f12",
            ));
        }
    };
    Ok(vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_map_to_ascii_uppercase_vk() {
        assert_eq!(key_name_to_vk("a").unwrap(), 0x41);
        assert_eq!(key_name_to_vk("z").unwrap(), 0x5A);
    }

    #[test]
    fn digits_map_to_ascii_vk() {
        assert_eq!(key_name_to_vk("0").unwrap(), 0x30);
        assert_eq!(key_name_to_vk("9").unwrap(), 0x39);
    }

    #[test]
    fn named_keys_map_correctly() {
        assert_eq!(key_name_to_vk("return").unwrap(), 0x0D);
        assert_eq!(key_name_to_vk("enter").unwrap(), 0x0D);
        assert_eq!(key_name_to_vk("escape").unwrap(), 0x1B);
        assert_eq!(key_name_to_vk("tab").unwrap(), 0x09);
        assert_eq!(key_name_to_vk("space").unwrap(), 0x20);
        assert_eq!(key_name_to_vk("backspace").unwrap(), 0x08);
        assert_eq!(key_name_to_vk("delete").unwrap(), 0x08);
        assert_eq!(key_name_to_vk("forwarddelete").unwrap(), 0x2E);
        assert_eq!(key_name_to_vk("home").unwrap(), 0x24);
        assert_eq!(key_name_to_vk("pagedown").unwrap(), 0x22);
        assert_eq!(key_name_to_vk("left").unwrap(), 0x25);
        assert_eq!(key_name_to_vk("up").unwrap(), 0x26);
        assert_eq!(key_name_to_vk("f1").unwrap(), 0x70);
        assert_eq!(key_name_to_vk("f12").unwrap(), 0x7B);
    }

    #[test]
    fn punctuation_maps_to_oem_vk() {
        assert_eq!(key_name_to_vk(";").unwrap(), 0xBA);
        assert_eq!(key_name_to_vk("-").unwrap(), 0xBD);
        assert_eq!(key_name_to_vk("/").unwrap(), 0xBF);
        assert_eq!(key_name_to_vk("\\").unwrap(), 0xDC);
    }

    #[test]
    fn unknown_key_is_invalid_args() {
        let err = key_name_to_vk("hyperspace").unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidArgs);
        assert!(err.message.contains("hyperspace"));
        assert!(err.suggestion.is_some());
    }

    #[test]
    fn modifier_vk_mapping() {
        assert_eq!(modifier_vk(&Modifier::Cmd), 0x5B);
        assert_eq!(modifier_vk(&Modifier::Ctrl), 0x11);
        assert_eq!(modifier_vk(&Modifier::Alt), 0x12);
        assert_eq!(modifier_vk(&Modifier::Shift), 0x10);
    }
}

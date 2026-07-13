#![allow(dead_code)]

use agent_desktop_core::{action::KeyCombo, error::AdapterError};

/// Raw SendInput keyboard synthesis. Milestone 5 consumes [`press_combo`] for
/// the `press` command and focus-gated fallbacks, and [`send_unicode_text`] for
/// the type-text keyboard fallback. Milestone 6 extends this module with the
/// key-down / key-up hold primitives used by the top-level keyboard commands.
#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use crate::input::keyboard_map::{key_name_to_vk, modifier_vk};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY,
    };

    pub(crate) fn press_combo(combo: &KeyCombo) -> Result<(), AdapterError> {
        let key_vk = key_name_to_vk(&combo.key)?;
        let modifiers: Vec<u16> = combo.modifiers.iter().map(modifier_vk).collect();
        let mut inputs = Vec::with_capacity(modifiers.len() * 2 + 2);
        for vk in &modifiers {
            inputs.push(vk_input(*vk, KEYBD_EVENT_FLAGS(0)));
        }
        inputs.push(vk_input(key_vk, KEYBD_EVENT_FLAGS(0)));
        inputs.push(vk_input(key_vk, KEYEVENTF_KEYUP));
        for vk in modifiers.iter().rev() {
            inputs.push(vk_input(*vk, KEYEVENTF_KEYUP));
        }
        dispatch(&inputs)
    }

    pub(crate) fn key_state(combo: &KeyCombo, down: bool) -> Result<(), AdapterError> {
        let key_vk = key_name_to_vk(&combo.key)?;
        let modifiers: Vec<u16> = combo.modifiers.iter().map(modifier_vk).collect();
        let mut inputs = Vec::with_capacity(modifiers.len() + 1);
        if down {
            for vk in &modifiers {
                inputs.push(vk_input(*vk, KEYBD_EVENT_FLAGS(0)));
            }
            inputs.push(vk_input(key_vk, KEYBD_EVENT_FLAGS(0)));
        } else {
            inputs.push(vk_input(key_vk, KEYEVENTF_KEYUP));
            for vk in modifiers.iter().rev() {
                inputs.push(vk_input(*vk, KEYEVENTF_KEYUP));
            }
        }
        dispatch(&inputs)
    }

    pub(crate) fn send_unicode_text(text: &str) -> Result<(), AdapterError> {
        let mut inputs = Vec::new();
        for unit in text.encode_utf16() {
            inputs.push(unicode_input(unit, KEYEVENTF_UNICODE));
            inputs.push(unicode_input(unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        if inputs.is_empty() {
            return Ok(());
        }
        dispatch(&inputs)
    }

    fn vk_input(vk: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        keyboard_input(VIRTUAL_KEY(vk), 0, flags)
    }

    fn unicode_input(scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        keyboard_input(VIRTUAL_KEY(0), scan, flags)
    }

    fn keyboard_input(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn dispatch(inputs: &[INPUT]) -> Result<(), AdapterError> {
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(AdapterError::new(
                agent_desktop_core::error::ErrorCode::ActionFailed,
                "SendInput rejected one or more keyboard events",
            ))
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use imp::{key_state, press_combo, send_unicode_text};

#[cfg(not(target_os = "windows"))]
pub(crate) fn press_combo(_combo: &KeyCombo) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("press key"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn key_state(_combo: &KeyCombo, _down: bool) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("key_event"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn send_unicode_text(_text: &str) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("type text"))
}

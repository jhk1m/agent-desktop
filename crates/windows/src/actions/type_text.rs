use agent_desktop_core::{
    action::{InteractionPolicy, KeyCombo, Modifier},
    error::{AdapterError, ErrorCode},
};
use uiautomation::UIElement;
use uiautomation::patterns::UIValuePattern;

use crate::com::hresult_to_adapter_error;
use crate::input::keyboard;
use crate::tree::element::{control_type_id, is_password};
use crate::tree::roles::control_type_to_role;

pub(crate) fn type_text(
    el: &UIElement,
    text: &str,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    match append_via_value(el, text) {
        Ok(()) => return Ok(()),
        Err(err) if !policy.allow_focus_steal => return Err(err),
        Err(_) => {}
    }
    focus(el)?;
    keyboard::send_unicode_text(text)
}

pub(crate) fn clear(el: &UIElement, policy: InteractionPolicy) -> Result<(), AdapterError> {
    if let Ok(pattern) = el.get_pattern::<UIValuePattern>() {
        if !pattern.is_readonly().unwrap_or(true)
            && pattern.set_value("").is_ok()
            && pattern.get_value().unwrap_or_default().is_empty()
        {
            return Ok(());
        }
    }
    keyboard_replace(el, "", policy)
}

pub(crate) fn keyboard_replace(
    el: &UIElement,
    value: &str,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    if !policy.allow_focus_steal {
        return Err(AdapterError::policy_denied(
            "Keyboard entry requires focus; retry with an explicit focus-stealing command",
        ));
    }
    focus(el)?;
    keyboard::press_combo(&combo("a", Modifier::Ctrl))?;
    std::thread::sleep(std::time::Duration::from_millis(20));
    if value.is_empty() {
        keyboard::press_combo(&plain("delete"))
    } else {
        keyboard::send_unicode_text(value)
    }
}

fn append_via_value(el: &UIElement, text: &str) -> Result<(), AdapterError> {
    if !is_text_target(el) {
        return Err(AdapterError::policy_denied(
            "Headless typing requires a text field; use set-value or an explicit focus command",
        ));
    }
    let pattern = el.get_pattern::<UIValuePattern>().map_err(|_| {
        AdapterError::policy_denied(
            "Headless typing requires a settable text value; use set-value or an explicit focus command",
        )
    })?;
    if pattern.is_readonly().unwrap_or(true) {
        return Err(AdapterError::policy_denied(
            "Headless typing requires a settable text value; use set-value or an explicit focus command",
        ));
    }
    let secure = is_password(el);
    let current = if secure {
        String::new()
    } else {
        pattern.get_value().unwrap_or_default()
    };
    let next = format!("{current}{text}");
    pattern
        .set_value(&next)
        .map_err(|e| hresult_to_adapter_error(&e))?;
    if secure {
        return Ok(());
    }
    let after = pattern.get_value().unwrap_or_default();
    if after == next {
        return Ok(());
    }
    Err(AdapterError::new(
        ErrorCode::ActionFailed,
        "Value write reported success but the element value did not change",
    )
    .with_suggestion("Use explicit keyboard input for web-backed fields that ignore value writes"))
}

fn focus(el: &UIElement) -> Result<(), AdapterError> {
    el.set_focus().map_err(|e| hresult_to_adapter_error(&e))?;
    std::thread::sleep(std::time::Duration::from_millis(50));
    Ok(())
}

fn is_text_target(el: &UIElement) -> bool {
    matches!(
        control_type_to_role(control_type_id(el)),
        "textfield" | "combobox"
    )
}

fn combo(key: &str, modifier: Modifier) -> KeyCombo {
    KeyCombo {
        key: key.to_string(),
        modifiers: vec![modifier],
    }
}

fn plain(key: &str) -> KeyCombo {
    KeyCombo {
        key: key.to_string(),
        modifiers: Vec::new(),
    }
}

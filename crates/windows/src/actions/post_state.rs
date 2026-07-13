use agent_desktop_core::action::{Action, ElementState};
use uiautomation::UIElement;

use crate::tree::element::{
    control_type_id, is_password, read_states, read_value, supports_toggle,
};
use crate::tree::roles::{control_type_to_role, promote_toggle_button};

pub(crate) fn read_post_state(el: &UIElement, action: &Action) -> Option<ElementState> {
    let delay_ms = match action {
        Action::Click | Action::Toggle | Action::Check | Action::Uncheck | Action::TypeText(_) => {
            50
        }
        Action::SetValue(_) | Action::Clear | Action::Expand | Action::Collapse => 0,
        _ => return None,
    };
    if delay_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
    }
    Some(read_element_state(el))
}

pub(crate) fn read_element_state(el: &UIElement) -> ElementState {
    let secure = is_password(el);
    let value = if secure { None } else { read_value(el) };
    let role = promote_toggle_button(
        control_type_to_role(control_type_id(el)),
        supports_toggle(el),
    )
    .to_string();
    let states = read_states(el, secure);
    ElementState {
        role,
        states,
        value,
    }
}

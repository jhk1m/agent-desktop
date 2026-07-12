#![allow(dead_code)]

#[cfg(target_os = "windows")]
pub(crate) use imp::{element_bounds, live_state, live_value};

#[cfg(not(target_os = "windows"))]
use agent_desktop_core::{
    action::ElementState, adapter::NativeHandle, error::AdapterError, node::Rect,
};

#[cfg(not(target_os = "windows"))]
pub(crate) fn live_value(_handle: &NativeHandle) -> Result<Option<String>, AdapterError> {
    Err(AdapterError::not_supported("get_live_value"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn live_state(_handle: &NativeHandle) -> Result<Option<ElementState>, AdapterError> {
    Err(AdapterError::not_supported("get_live_state"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn element_bounds(_handle: &NativeHandle) -> Result<Option<Rect>, AdapterError> {
    Err(AdapterError::not_supported("get_element_bounds"))
}

#[cfg(target_os = "windows")]
mod imp {
    use super::super::element::{
        control_type_id, is_password, read_bounds, read_states, read_value, supports_toggle,
    };
    use super::super::roles::{control_type_to_role, promote_toggle_button};
    use crate::com::{borrow_element, hresult_to_adapter_error, with_automation};
    use agent_desktop_core::action::ElementState;
    use agent_desktop_core::adapter::NativeHandle;
    use agent_desktop_core::error::AdapterError;
    use agent_desktop_core::node::Rect;

    pub(crate) fn live_value(handle: &NativeHandle) -> Result<Option<String>, AdapterError> {
        with_automation(|_| {
            let el = borrow_element(handle)
                .ok_or_else(|| AdapterError::element_not_found("Element handle is null"))?;
            el.get_control_type()
                .map_err(|err| hresult_to_adapter_error(&err))?;
            Ok(read_value(&el))
        })
    }

    pub(crate) fn live_state(handle: &NativeHandle) -> Result<Option<ElementState>, AdapterError> {
        with_automation(|_| {
            let el = borrow_element(handle)
                .ok_or_else(|| AdapterError::element_not_found("Element handle is null"))?;
            el.get_control_type()
                .map_err(|err| hresult_to_adapter_error(&err))?;
            let secure = is_password(&el);
            let value = if secure { None } else { read_value(&el) };
            let role = promote_toggle_button(
                control_type_to_role(control_type_id(&el)),
                supports_toggle(&el),
            )
            .to_string();
            let states = read_states(&el, secure);
            Ok(Some(ElementState {
                role,
                states,
                value,
            }))
        })
    }

    pub(crate) fn element_bounds(handle: &NativeHandle) -> Result<Option<Rect>, AdapterError> {
        with_automation(|_| {
            let el = borrow_element(handle)
                .ok_or_else(|| AdapterError::element_not_found("Element handle is null"))?;
            el.get_control_type()
                .map_err(|err| hresult_to_adapter_error(&err))?;
            Ok(read_bounds(&el))
        })
    }
}

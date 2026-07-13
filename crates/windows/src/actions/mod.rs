use agent_desktop_core::{
    action::{ActionRequest, ActionResult},
    adapter::NativeHandle,
    error::AdapterError,
};

#[cfg(target_os = "windows")]
mod dispatch;
#[cfg(target_os = "windows")]
mod fallback;
#[cfg(target_os = "windows")]
mod patterns;
#[cfg(target_os = "windows")]
mod post_state;
#[cfg(target_os = "windows")]
mod type_text;

#[cfg(target_os = "windows")]
pub(crate) fn execute_action_impl(
    handle: &NativeHandle,
    request: &ActionRequest,
) -> Result<ActionResult, AdapterError> {
    use agent_desktop_core::action::Action;

    use crate::com::{borrow_element, hresult_to_adapter_error, with_automation};

    if handle.as_raw().is_null() {
        if let Action::PressKey(combo) = &request.action {
            crate::input::keyboard::press_combo(combo)?;
            return Ok(ActionResult::new("press_key"));
        }
    }

    with_automation(|automation| {
        let element = borrow_element(handle)
            .ok_or_else(|| AdapterError::element_not_found("Element handle is null"))?;
        element
            .get_control_type()
            .map_err(|err| hresult_to_adapter_error(&err))?;
        dispatch::perform_action(automation, &element, request)
    })
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn execute_action_impl(
    _handle: &NativeHandle,
    _request: &ActionRequest,
) -> Result<ActionResult, AdapterError> {
    Err(AdapterError::not_supported("execute_action"))
}

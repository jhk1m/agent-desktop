use agent_desktop_core::{
    action::{InteractionPolicy, MouseButton, Point},
    error::{AdapterError, ErrorCode},
};
use uiautomation::UIElement;

use crate::input::mouse;
use crate::tree::element::read_bounds;

pub(crate) fn physical_click(
    el: &UIElement,
    button: MouseButton,
    count: u32,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    let center = gated_center(el, policy)?;
    mouse::send_click(&center, button, count)
}

pub(crate) fn physical_move(el: &UIElement, policy: InteractionPolicy) -> Result<(), AdapterError> {
    let center = gated_center(el, policy)?;
    mouse::send_move(&center)
}

fn gated_center(el: &UIElement, policy: InteractionPolicy) -> Result<Point, AdapterError> {
    if !policy.allow_cursor_move || !policy.allow_focus_steal {
        return Err(AdapterError::policy_denied(
            "Physical pointer interaction is disabled by the current interaction policy",
        ));
    }
    let bounds = read_bounds(el).ok_or_else(|| {
        AdapterError::new(ErrorCode::ActionFailed, "Element has no readable bounds")
            .with_suggestion("The element may be hidden or off-screen; try 'scroll-to' first")
    })?;
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return Err(
            AdapterError::new(ErrorCode::ActionFailed, "Element has zero-size bounds")
                .with_suggestion("The element may be hidden or off-screen; try 'scroll-to' first"),
        );
    }
    Ok(Point {
        x: bounds.x + bounds.width / 2.0,
        y: bounds.y + bounds.height / 2.0,
    })
}

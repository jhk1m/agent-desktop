use agent_desktop_core::{
    action::Direction,
    error::{AdapterError, ErrorCode},
};
use uiautomation::UIElement;
use uiautomation::patterns::{
    UIExpandCollapsePattern, UIInvokePattern, UILegacyIAccessiblePattern, UIRangeValuePattern,
    UIScrollItemPattern, UIScrollPattern, UISelectionItemPattern, UITogglePattern, UIValuePattern,
};
use uiautomation::types::{ScrollAmount, ToggleState};

use crate::com::hresult_to_adapter_error;

fn unsupported(pattern: &str) -> AdapterError {
    AdapterError::new(
        ErrorCode::ActionNotSupported,
        format!("{pattern} pattern is not supported by this element"),
    )
}

pub(crate) fn try_invoke(el: &UIElement) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIInvokePattern>()
        .map_err(|_| unsupported("Invoke"))?;
    pattern.invoke().map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_toggle(el: &UIElement) -> Result<ToggleState, AdapterError> {
    let pattern = el
        .get_pattern::<UITogglePattern>()
        .map_err(|_| unsupported("Toggle"))?;
    pattern.toggle().map_err(|e| hresult_to_adapter_error(&e))?;
    pattern
        .get_toggle_state()
        .map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn read_toggle_state(el: &UIElement) -> Option<ToggleState> {
    el.get_pattern::<UITogglePattern>()
        .ok()
        .and_then(|pattern| pattern.get_toggle_state().ok())
}

pub(crate) fn try_set_value(el: &UIElement, value: &str) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIValuePattern>()
        .map_err(|_| unsupported("Value"))?;
    if pattern.is_readonly().unwrap_or(true) {
        return Err(AdapterError::new(
            ErrorCode::ActionNotSupported,
            "Value pattern is read-only on this element",
        ));
    }
    pattern
        .set_value(value)
        .map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_range_set_value(el: &UIElement, value: f64) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIRangeValuePattern>()
        .map_err(|_| unsupported("RangeValue"))?;
    if pattern.is_readonly().unwrap_or(true) {
        return Err(AdapterError::new(
            ErrorCode::ActionNotSupported,
            "RangeValue pattern is read-only on this element",
        ));
    }
    pattern
        .set_value(value)
        .map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_expand(el: &UIElement) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIExpandCollapsePattern>()
        .map_err(|_| unsupported("ExpandCollapse"))?;
    pattern.expand().map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_collapse(el: &UIElement) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIExpandCollapsePattern>()
        .map_err(|_| unsupported("ExpandCollapse"))?;
    pattern.collapse().map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_select_item(el: &UIElement) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UISelectionItemPattern>()
        .map_err(|_| unsupported("SelectionItem"))?;
    pattern.select().map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_scroll(
    el: &UIElement,
    direction: &Direction,
    count: u32,
) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIScrollPattern>()
        .map_err(|_| unsupported("Scroll"))?;
    let (horizontal, vertical) = scroll_amounts(direction);
    for _ in 0..count.max(1) {
        pattern
            .scroll(horizontal, vertical)
            .map_err(|e| hresult_to_adapter_error(&e))?;
    }
    Ok(())
}

pub(crate) fn try_scroll_into_view(el: &UIElement) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UIScrollItemPattern>()
        .map_err(|_| unsupported("ScrollItem"))?;
    pattern
        .scroll_into_view()
        .map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_legacy_default_action(el: &UIElement) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UILegacyIAccessiblePattern>()
        .map_err(|_| unsupported("LegacyIAccessible"))?;
    pattern
        .do_default_action()
        .map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn try_legacy_set_value(el: &UIElement, value: &str) -> Result<(), AdapterError> {
    let pattern = el
        .get_pattern::<UILegacyIAccessiblePattern>()
        .map_err(|_| unsupported("LegacyIAccessible"))?;
    pattern
        .set_value(value)
        .map_err(|e| hresult_to_adapter_error(&e))
}

pub(crate) fn has_scroll_pattern(el: &UIElement) -> bool {
    el.get_pattern::<UIScrollPattern>().is_ok()
}

pub(crate) fn read_scrollable(el: &UIElement) -> bool {
    el.get_pattern::<UIScrollPattern>()
        .map(|pattern| {
            pattern.is_horizontally_scrollable().unwrap_or(false)
                || pattern.is_vertically_scrollable().unwrap_or(false)
        })
        .unwrap_or(false)
}

fn scroll_amounts(direction: &Direction) -> (ScrollAmount, ScrollAmount) {
    match direction {
        Direction::Down => (ScrollAmount::NoAmount, ScrollAmount::SmallIncrement),
        Direction::Up => (ScrollAmount::NoAmount, ScrollAmount::SmallDecrement),
        Direction::Right => (ScrollAmount::SmallIncrement, ScrollAmount::NoAmount),
        Direction::Left => (ScrollAmount::SmallDecrement, ScrollAmount::NoAmount),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_scroll_amounts_hold_no_horizontal_component() {
        assert!(matches!(
            scroll_amounts(&Direction::Down),
            (ScrollAmount::NoAmount, ScrollAmount::SmallIncrement)
        ));
        assert!(matches!(
            scroll_amounts(&Direction::Up),
            (ScrollAmount::NoAmount, ScrollAmount::SmallDecrement)
        ));
    }

    #[test]
    fn horizontal_scroll_amounts_hold_no_vertical_component() {
        assert!(matches!(
            scroll_amounts(&Direction::Right),
            (ScrollAmount::SmallIncrement, ScrollAmount::NoAmount)
        ));
        assert!(matches!(
            scroll_amounts(&Direction::Left),
            (ScrollAmount::SmallDecrement, ScrollAmount::NoAmount)
        ));
    }
}

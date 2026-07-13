#![allow(dead_code)]

#[cfg(target_os = "windows")]
mod imp {
    use agent_desktop_core::node::Rect;
    use uiautomation::UIElement;
    use uiautomation::patterns::{
        UIExpandCollapsePattern, UILegacyIAccessiblePattern, UIRangeValuePattern, UITogglePattern,
        UIValuePattern,
    };
    use uiautomation::types::{ExpandCollapseState, ToggleState};

    pub(crate) const ABSOLUTE_MAX_DEPTH: u8 = 50;

    pub(crate) fn control_type_id(el: &UIElement) -> i32 {
        el.get_control_type().map(|ct| ct as i32).unwrap_or(0)
    }

    pub(crate) fn runtime_id(el: &UIElement) -> Option<Vec<i32>> {
        el.get_runtime_id().ok().filter(|id| !id.is_empty())
    }

    pub(crate) fn read_name(el: &UIElement) -> Option<String> {
        non_empty(el.get_name().ok())
    }

    pub(crate) fn read_description(el: &UIElement) -> Option<String> {
        non_empty(el.get_help_text().ok())
    }

    pub(crate) fn is_password(el: &UIElement) -> bool {
        el.is_password().unwrap_or(false)
    }

    pub(crate) fn supports_toggle(el: &UIElement) -> bool {
        el.get_pattern::<UITogglePattern>().is_ok()
    }

    pub(crate) fn read_value(el: &UIElement) -> Option<String> {
        if let Ok(pattern) = el.get_pattern::<UIValuePattern>() {
            if let Some(value) = non_empty(pattern.get_value().ok()) {
                return Some(value);
            }
        }
        if let Ok(pattern) = el.get_pattern::<UIRangeValuePattern>() {
            if let Ok(value) = pattern.get_value() {
                return Some(format_number(value));
            }
        }
        if let Ok(pattern) = el.get_pattern::<UILegacyIAccessiblePattern>() {
            if let Some(value) = non_empty(pattern.get_value().ok()) {
                return Some(value);
            }
        }
        None
    }

    pub(crate) fn read_states(el: &UIElement, is_secure: bool) -> Vec<String> {
        let mut states = Vec::new();
        if el.has_keyboard_focus().unwrap_or(false) {
            states.push("focused".to_string());
        }
        if !el.is_enabled().unwrap_or(true) {
            states.push("disabled".to_string());
        }
        if is_secure {
            states.push("secure".to_string());
        }
        if is_expanded(el) {
            states.push("expanded".to_string());
        }
        if is_checked(el) {
            states.push("checked".to_string());
        }
        states
    }

    pub(crate) fn read_bounds(el: &UIElement) -> Option<Rect> {
        let rect = el.get_bounding_rectangle().ok()?;
        let width = (rect.get_right() - rect.get_left()) as f64;
        let height = (rect.get_bottom() - rect.get_top()) as f64;
        if width <= 0.0 && height <= 0.0 {
            return None;
        }
        Some(Rect {
            x: rect.get_left() as f64,
            y: rect.get_top() as f64,
            width,
            height,
        })
    }

    fn is_expanded(el: &UIElement) -> bool {
        el.get_pattern::<UIExpandCollapsePattern>()
            .ok()
            .and_then(|pattern| pattern.get_state().ok())
            .map(|state| {
                matches!(
                    state,
                    ExpandCollapseState::Expanded | ExpandCollapseState::PartiallyExpanded
                )
            })
            .unwrap_or(false)
    }

    fn is_checked(el: &UIElement) -> bool {
        el.get_pattern::<UITogglePattern>()
            .ok()
            .and_then(|pattern| pattern.get_toggle_state().ok())
            .map(|state| matches!(state, ToggleState::On))
            .unwrap_or(false)
    }

    fn format_number(value: f64) -> String {
        if value.fract() == 0.0 {
            format!("{}", value as i64)
        } else {
            format!("{value:.2}")
        }
    }

    fn non_empty(value: Option<String>) -> Option<String> {
        value.filter(|text| !text.is_empty())
    }
}

#[cfg(target_os = "windows")]
pub(crate) use imp::*;

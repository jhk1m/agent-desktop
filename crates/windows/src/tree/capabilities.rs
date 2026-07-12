#![allow(dead_code)]

#[cfg(target_os = "windows")]
mod imp {
    use uiautomation::UIElement;
    use uiautomation::patterns::{
        UIExpandCollapsePattern, UIInvokePattern, UIRangeValuePattern, UIScrollItemPattern,
        UIScrollPattern, UISelectionItemPattern, UITogglePattern, UIValuePattern,
    };

    /// Maps the UI Automation control patterns an element supports to the
    /// canonical `available_actions` strings the core ref allocator understands.
    /// The strings match the macOS adapter's vocabulary exactly.
    pub(crate) fn available_actions(el: &UIElement) -> Vec<String> {
        let mut actions = Vec::new();

        if el.get_pattern::<UIInvokePattern>().is_ok() {
            push_unique(&mut actions, "Click");
        }
        if el.get_pattern::<UITogglePattern>().is_ok() {
            push_unique(&mut actions, "Toggle");
        }
        if el
            .get_pattern::<UIValuePattern>()
            .is_ok_and(|pattern| !pattern.is_readonly().unwrap_or(true))
        {
            push_unique(&mut actions, "SetValue");
        }
        if el
            .get_pattern::<UIRangeValuePattern>()
            .is_ok_and(|pattern| !pattern.is_readonly().unwrap_or(true))
        {
            push_unique(&mut actions, "SetValue");
        }
        if el.get_pattern::<UIExpandCollapsePattern>().is_ok() {
            push_unique(&mut actions, "Expand");
            push_unique(&mut actions, "Collapse");
        }
        if el.get_pattern::<UISelectionItemPattern>().is_ok() {
            push_unique(&mut actions, "Select");
        }
        if el.get_pattern::<UIScrollItemPattern>().is_ok() {
            push_unique(&mut actions, "ScrollTo");
        }
        if el.get_pattern::<UIScrollPattern>().is_ok() {
            push_unique(&mut actions, "Scroll");
        }
        if el.is_keyboard_focusable().unwrap_or(false) {
            push_unique(&mut actions, "SetFocus");
        }

        actions
    }

    fn push_unique(actions: &mut Vec<String>, action: &str) {
        if !actions.iter().any(|existing| existing == action) {
            actions.push(action.to_string());
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use imp::available_actions;

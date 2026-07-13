use agent_desktop_core::{
    action::{
        Action, ActionRequest, ActionResult, Direction, InteractionPolicy, MouseButton, Point,
    },
    error::{AdapterError, ErrorCode},
};
use uiautomation::{UIAutomation, UIElement, UITreeWalker};

use crate::actions::{fallback, patterns, post_state, type_text};
use crate::com::hresult_to_adapter_error;
use crate::tree::element::{control_type_id, read_bounds, read_name, read_value, supports_toggle};
use crate::tree::roles::{control_type_to_role, promote_toggle_button};

const DESCENDANT_DEPTH: u8 = 6;
const DESCENDANT_NODE_BUDGET: u32 = 800;
const ANCESTOR_WALK_LIMIT: u8 = 24;

pub(crate) fn perform_action(
    automation: &UIAutomation,
    el: &UIElement,
    request: &ActionRequest,
) -> Result<ActionResult, AdapterError> {
    let action = &request.action;
    let policy = request.policy;
    let label = action_label(action);

    match action {
        Action::Click => click_chain(el, role_of(el), policy)?,
        Action::DoubleClick => fallback::physical_click(el, MouseButton::Left, 2, policy)?,
        Action::TripleClick => fallback::physical_click(el, MouseButton::Left, 3, policy)?,
        Action::RightClick => fallback::physical_click(el, MouseButton::Right, 1, policy)?,
        Action::Hover => fallback::physical_move(el, policy)?,
        Action::SetValue(value) => set_value_chain(el, value, policy)?,
        Action::SetFocus => el.set_focus().map_err(|e| hresult_to_adapter_error(&e))?,
        Action::Expand => patterns::try_expand(el)?,
        Action::Collapse => patterns::try_collapse(el)?,
        Action::Toggle => toggle(el, role_of(el), policy)?,
        Action::Check => check_uncheck(el, role_of(el), true, policy)?,
        Action::Uncheck => check_uncheck(el, role_of(el), false, policy)?,
        Action::Select(value) => select(automation, el, role_of(el), value)?,
        Action::Scroll(direction, amount) => scroll(automation, el, direction, *amount, policy)?,
        Action::ScrollTo => patterns::try_scroll_into_view(el)?,
        Action::PressKey(combo) => press_key(el, combo, policy)?,
        Action::TypeText(text) => type_text::type_text(el, text, policy)?,
        Action::Clear => type_text::clear(el, policy)?,
        Action::KeyDown(_) | Action::KeyUp(_) | Action::Drag(_) => {
            return Err(AdapterError::new(
                ErrorCode::ActionNotSupported,
                format!("{label} requires adapter-level handling, not element action"),
            )
            .with_suggestion(
                "Use the top-level command (e.g. 'key-down', 'drag') instead of targeting an element.",
            ));
        }
        _ => return Err(AdapterError::not_supported(&label)),
    }

    let mut result = ActionResult::new(label);
    if let Some(state) = post_state::read_post_state(el, action) {
        result = result.with_state(state);
    }
    Ok(result)
}

fn click_chain(
    el: &UIElement,
    role: String,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    if patterns::try_invoke(el).is_ok() {
        return Ok(());
    }
    if patterns::try_toggle(el).is_ok() {
        return Ok(());
    }
    if patterns::try_select_item(el).is_ok() {
        return Ok(());
    }
    if role == "menubutton" && patterns::try_expand(el).is_ok() {
        return Ok(());
    }
    if patterns::try_legacy_default_action(el).is_ok() {
        return Ok(());
    }
    fallback::physical_click(el, MouseButton::Left, 1, policy)
}

fn set_value_chain(
    el: &UIElement,
    value: &str,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    if patterns::try_set_value(el, value).is_ok() && value_matches(el, value) {
        return Ok(());
    }
    if let Ok(number) = value.trim().parse::<f64>() {
        if patterns::try_range_set_value(el, number).is_ok() {
            return Ok(());
        }
    }
    if patterns::try_legacy_set_value(el, value).is_ok() && value_matches(el, value) {
        return Ok(());
    }
    type_text::keyboard_replace(el, value, policy)
}

fn toggle(el: &UIElement, role: String, policy: InteractionPolicy) -> Result<(), AdapterError> {
    if !is_toggleable(&role) {
        return Err(AdapterError::new(
            ErrorCode::ActionNotSupported,
            format!("Toggle not supported on role '{role}'"),
        )
        .with_suggestion(
            "Toggle works on checkboxes, switches, and radio buttons. Use 'click' for other elements.",
        ));
    }
    if patterns::try_toggle(el).is_ok() {
        return Ok(());
    }
    click_chain(el, role, policy)
}

fn check_uncheck(
    el: &UIElement,
    role: String,
    want_checked: bool,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    if !is_toggleable(&role) {
        return Err(AdapterError::new(
            ErrorCode::ActionNotSupported,
            format!("check/uncheck not supported on role '{role}'"),
        )
        .with_suggestion("Only works on checkboxes, switches, and radio buttons."));
    }
    if is_checked(el) == Some(want_checked) {
        return Ok(());
    }
    if patterns::read_toggle_state(el).is_some() {
        for _ in 0..3 {
            if is_checked(el) == Some(want_checked) {
                return Ok(());
            }
            patterns::try_toggle(el)?;
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    } else {
        click_chain(el, role, policy)?;
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if is_checked(el) == Some(want_checked) {
        Ok(())
    } else {
        Err(AdapterError::new(
            ErrorCode::ActionFailed,
            "check/uncheck did not reach the requested state",
        )
        .with_suggestion("Retry after refreshing the snapshot."))
    }
}

fn select(
    automation: &UIAutomation,
    el: &UIElement,
    role: String,
    value: &str,
) -> Result<(), AdapterError> {
    match role.as_str() {
        "combobox" | "menubutton" => {
            if role == "combobox"
                && patterns::try_set_value(el, value).is_ok()
                && value_matches(el, value)
            {
                return Ok(());
            }
            let _ = patterns::try_expand(el);
            std::thread::sleep(std::time::Duration::from_millis(80));
            let child = find_descendant_by_name(automation, el, value)?;
            let outcome = select_or_invoke(&child);
            let _ = patterns::try_collapse(el);
            outcome
        }
        "list" | "table" | "outline" | "tab" | "treeitem" | "group" => {
            let child = find_descendant_by_name(automation, el, value)?;
            select_or_invoke(&child)
        }
        _ => Err(AdapterError::new(
            ErrorCode::ActionNotSupported,
            format!("Select not supported on role '{role}'"),
        )
        .with_suggestion("Use 'click' or 'set-value' instead.")),
    }
}

fn scroll(
    automation: &UIAutomation,
    el: &UIElement,
    direction: &Direction,
    amount: u32,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    if patterns::try_scroll(el, direction, amount).is_ok() {
        return Ok(());
    }
    if let Some(ancestor) = find_scrollable_ancestor(automation, el) {
        if patterns::try_scroll(&ancestor, direction, amount).is_ok() {
            return Ok(());
        }
    }
    if policy.allow_focus_steal && policy.allow_cursor_move {
        if let Some(bounds) = read_bounds(el) {
            if bounds.width > 0.0 && bounds.height > 0.0 {
                let center = Point {
                    x: bounds.x + bounds.width / 2.0,
                    y: bounds.y + bounds.height / 2.0,
                };
                return crate::input::mouse::send_wheel(&center, direction, amount);
            }
        }
    }
    if policy.allow_focus_steal && !policy.allow_cursor_move {
        return Err(AdapterError::policy_denied(
            "Cursor-moving scroll fallback is disabled by the current interaction policy",
        ));
    }
    Err(AdapterError::new(
        ErrorCode::ActionNotSupported,
        "No Scroll pattern on the element or a scrollable ancestor",
    )
    .with_suggestion(
        "Use 'scroll-to' to bring an element into view, or allow physical interaction.",
    ))
}

fn press_key(
    el: &UIElement,
    combo: &agent_desktop_core::action::KeyCombo,
    policy: InteractionPolicy,
) -> Result<(), AdapterError> {
    if !el.has_keyboard_focus().unwrap_or(false) {
        if !policy.allow_focus_steal {
            return Err(AdapterError::policy_denied(
                "PressKey requires keyboard focus on the target element",
            ));
        }
        el.set_focus().map_err(|e| hresult_to_adapter_error(&e))?;
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    crate::input::keyboard::press_combo(combo)
}

fn select_or_invoke(el: &UIElement) -> Result<(), AdapterError> {
    if patterns::try_select_item(el).is_ok() {
        return Ok(());
    }
    patterns::try_invoke(el)
}

fn find_descendant_by_name(
    automation: &UIAutomation,
    root: &UIElement,
    name: &str,
) -> Result<UIElement, AdapterError> {
    let walker = automation
        .get_control_view_walker()
        .map_err(|e| hresult_to_adapter_error(&e))?;
    let mut budget = DESCENDANT_NODE_BUDGET;
    search_children(&walker, root, name, DESCENDANT_DEPTH, &mut budget).ok_or_else(|| {
        AdapterError::new(
            ErrorCode::ElementNotFound,
            format!("No descendant matching '{name}' found"),
        )
        .with_suggestion("Run 'snapshot' to see available options, then retry.")
    })
}

fn search_children(
    walker: &UITreeWalker,
    parent: &UIElement,
    name: &str,
    depth: u8,
    budget: &mut u32,
) -> Option<UIElement> {
    if depth == 0 || *budget == 0 {
        return None;
    }
    let children = walker.get_children(parent).unwrap_or_default();
    for child in &children {
        if *budget == 0 {
            return None;
        }
        *budget -= 1;
        if read_name(child)
            .as_deref()
            .is_some_and(|candidate| candidate.eq_ignore_ascii_case(name))
        {
            return Some(child.clone());
        }
    }
    for child in &children {
        if let Some(found) = search_children(walker, child, name, depth - 1, budget) {
            return Some(found);
        }
    }
    None
}

fn find_scrollable_ancestor(automation: &UIAutomation, el: &UIElement) -> Option<UIElement> {
    let walker = automation.get_control_view_walker().ok()?;
    let mut current = walker.get_parent(el).ok()?;
    let mut has_pattern: Option<UIElement> = None;
    for _ in 0..ANCESTOR_WALK_LIMIT {
        if patterns::read_scrollable(&current) {
            return Some(current);
        }
        if has_pattern.is_none() && patterns::has_scroll_pattern(&current) {
            has_pattern = Some(current.clone());
        }
        current = match walker.get_parent(&current) {
            Ok(parent) => parent,
            Err(_) => break,
        };
    }
    has_pattern
}

fn role_of(el: &UIElement) -> String {
    promote_toggle_button(
        control_type_to_role(control_type_id(el)),
        supports_toggle(el),
    )
    .to_string()
}

fn value_matches(el: &UIElement, value: &str) -> bool {
    read_value(el)
        .as_deref()
        .is_some_and(|current| current.eq_ignore_ascii_case(value))
}

fn is_checked(el: &UIElement) -> Option<bool> {
    use uiautomation::types::ToggleState;
    match patterns::read_toggle_state(el)? {
        ToggleState::On => Some(true),
        ToggleState::Off => Some(false),
        ToggleState::Indeterminate => None,
    }
}

fn is_toggleable(role: &str) -> bool {
    matches!(role, "checkbox" | "radiobutton" | "switch" | "togglebutton")
}

fn action_label(action: &Action) -> String {
    match action {
        Action::Click => "click",
        Action::DoubleClick => "double_click",
        Action::RightClick => "right_click",
        Action::TripleClick => "triple_click",
        Action::SetValue(_) => "set_value",
        Action::SetFocus => "set_focus",
        Action::Expand => "expand",
        Action::Collapse => "collapse",
        Action::Select(_) => "select",
        Action::Toggle => "toggle",
        Action::Check => "check",
        Action::Uncheck => "uncheck",
        Action::Scroll(_, _) => "scroll",
        Action::ScrollTo => "scroll_to",
        Action::PressKey(_) => "press_key",
        Action::KeyDown(_) => "key_down",
        Action::KeyUp(_) => "key_up",
        Action::TypeText(_) => "type_text",
        Action::Clear => "clear",
        Action::Hover => "hover",
        Action::Drag(_) => "drag",
        _ => "unknown",
    }
    .to_string()
}

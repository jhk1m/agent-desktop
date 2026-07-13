#![allow(dead_code)]

use agent_desktop_core::adapter::{NativeHandle, TreeOptions};
use agent_desktop_core::error::AdapterError;
use agent_desktop_core::node::AccessibilityNode;

#[cfg(target_os = "windows")]
pub(crate) use imp::{build_from_element, build_subtree_from_handle};

#[cfg(not(target_os = "windows"))]
pub(crate) fn build_subtree_from_handle(
    _handle: &NativeHandle,
    _opts: &TreeOptions,
) -> Result<AccessibilityNode, AdapterError> {
    Err(AdapterError::not_supported("get_subtree"))
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use crate::com::{borrow_element, hresult_to_adapter_error, with_automation};
    use crate::tree::capabilities::available_actions;
    use crate::tree::element::{
        ABSOLUTE_MAX_DEPTH, control_type_id, is_password, read_bounds, read_description, read_name,
        read_states, read_value, runtime_id, supports_toggle,
    };
    use crate::tree::roles::{control_type_to_role, promote_toggle_button};
    use rustc_hash::FxHashSet;
    use uiautomation::{UIAutomation, UIElement, UITreeWalker};

    pub(crate) fn build_subtree_from_handle(
        handle: &NativeHandle,
        opts: &TreeOptions,
    ) -> Result<AccessibilityNode, AdapterError> {
        with_automation(|automation| {
            let element = borrow_element(handle)
                .ok_or_else(|| AdapterError::element_not_found("Element handle is null"))?;
            element
                .get_control_type()
                .map_err(|err| hresult_to_adapter_error(&err))?;
            build_from_element(automation, &element, opts)
        })
    }

    pub(crate) fn build_from_element(
        automation: &UIAutomation,
        root: &UIElement,
        opts: &TreeOptions,
    ) -> Result<AccessibilityNode, AdapterError> {
        let walker = automation
            .get_control_view_walker()
            .map_err(|err| hresult_to_adapter_error(&err))?;
        let mut ancestors: FxHashSet<Vec<i32>> = FxHashSet::default();
        build_node(
            &walker,
            root,
            0,
            0,
            opts.max_depth,
            &mut ancestors,
            opts.skeleton,
            opts.include_bounds,
        )
        .ok_or_else(|| AdapterError::internal("Empty UI Automation tree for surface"))
    }

    #[allow(clippy::too_many_arguments)]
    fn build_node(
        walker: &UITreeWalker,
        el: &UIElement,
        depth: u8,
        raw_depth: u8,
        max_depth: u8,
        ancestors: &mut FxHashSet<Vec<i32>>,
        skeleton: bool,
        include_bounds: bool,
    ) -> Option<AccessibilityNode> {
        if depth > max_depth {
            return None;
        }

        if raw_depth >= ABSOLUTE_MAX_DEPTH {
            return Some(leaf_node(walker, el, include_bounds));
        }

        let rid = runtime_id(el);
        if let Some(id) = rid.as_ref() {
            if !ancestors.insert(id.clone()) {
                return None;
            }
        }

        let secure = is_password(el);
        let value = if secure { None } else { read_value(el) };
        let raw_name = read_name(el);
        let raw_description = read_description(el);
        let name = raw_name
            .clone()
            .or_else(|| raw_description.clone())
            .or_else(|| value.clone());
        let description = if raw_name.is_some() {
            raw_description
        } else {
            None
        };

        let role = promote_toggle_button(
            control_type_to_role(control_type_id(el)),
            supports_toggle(el),
        )
        .to_string();

        let states = read_states(el, secure);
        let actions = available_actions(el);
        let bounds = if include_bounds {
            read_bounds(el)
        } else {
            None
        };

        let is_wrapper = role == "group" && name.is_none() && value.is_none();
        let child_depth = if is_wrapper { depth } else { depth + 1 };
        let child_raw_depth = raw_depth + 1;

        let at_skeleton_boundary =
            skeleton && (child_depth > max_depth || child_raw_depth >= ABSOLUTE_MAX_DEPTH);

        if at_skeleton_boundary {
            remove_ancestor(ancestors, rid.as_ref());
            return Some(AccessibilityNode {
                ref_id: None,
                role,
                name,
                value,
                description,
                hint: None,
                states,
                available_actions: actions,
                bounds,
                children_count: child_count(walker, el),
                children: Vec::new(),
            });
        }

        let children = walker
            .get_children(el)
            .unwrap_or_default()
            .iter()
            .filter_map(|child| {
                build_node(
                    walker,
                    child,
                    child_depth,
                    child_raw_depth,
                    max_depth,
                    ancestors,
                    skeleton,
                    include_bounds,
                )
            })
            .collect();

        remove_ancestor(ancestors, rid.as_ref());

        Some(AccessibilityNode {
            ref_id: None,
            role,
            name,
            value,
            description,
            hint: None,
            states,
            available_actions: actions,
            bounds,
            children_count: None,
            children,
        })
    }

    fn leaf_node(walker: &UITreeWalker, el: &UIElement, include_bounds: bool) -> AccessibilityNode {
        let secure = is_password(el);
        let value = if secure { None } else { read_value(el) };
        let name = read_name(el)
            .or_else(|| read_description(el))
            .or_else(|| value.clone());
        let role = promote_toggle_button(
            control_type_to_role(control_type_id(el)),
            supports_toggle(el),
        )
        .to_string();
        AccessibilityNode {
            ref_id: None,
            role,
            name,
            value,
            description: None,
            hint: None,
            states: read_states(el, secure),
            available_actions: available_actions(el),
            bounds: if include_bounds {
                read_bounds(el)
            } else {
                None
            },
            children_count: child_count(walker, el),
            children: Vec::new(),
        }
    }

    fn child_count(walker: &UITreeWalker, el: &UIElement) -> Option<u32> {
        match walker.get_children(el) {
            Some(children) if !children.is_empty() => Some(children.len() as u32),
            _ => None,
        }
    }

    fn remove_ancestor(ancestors: &mut FxHashSet<Vec<i32>>, rid: Option<&Vec<i32>>) {
        if let Some(id) = rid {
            ancestors.remove(id);
        }
    }
}

#![allow(dead_code)]

#[cfg(not(target_os = "windows"))]
use agent_desktop_core::{adapter::NativeHandle, error::AdapterError, refs::RefEntry};

#[cfg(target_os = "windows")]
pub(crate) use imp::resolve_element_impl;

#[cfg(not(target_os = "windows"))]
pub(crate) fn resolve_element_impl(_entry: &RefEntry) -> Result<NativeHandle, AdapterError> {
    Err(AdapterError::not_supported("resolve_element"))
}

#[cfg(target_os = "windows")]
mod imp {
    use super::super::element::{
        control_type_id, is_password, read_bounds, read_description, read_name, read_value,
        runtime_id, supports_toggle,
    };
    use super::super::resolve_bounds::{bounds_match, should_prune_by_bounds};
    use super::super::resolve_identity::{has_meaningful_identity, identity_matches};
    use super::super::roles::{control_type_to_role, promote_toggle_button};
    use super::super::surfaces::{alert_root, focused_root, menu_root, menubar_root, window_root};
    use crate::com::{handle_from_element, hresult_to_adapter_error, with_automation};
    use crate::system::window_list::{
        foreground_window_value, hwnd_value_from_window_id, top_level_windows_for_pid,
    };
    use agent_desktop_core::adapter::{NativeHandle, SnapshotSurface};
    use agent_desktop_core::error::{AdapterError, ErrorCode};
    use agent_desktop_core::node::WindowInfo;
    use agent_desktop_core::refs::{RefEntry, RefPath};
    use rustc_hash::FxHashSet;
    use std::time::{Duration, Instant};
    use uiautomation::types::Handle;
    use uiautomation::{UIAutomation, UIElement, UITreeWalker};

    const RESOLVE_ATTEMPTS: i32 = 4;
    const RESOLVE_DEPTH: u8 = 50;

    pub(crate) fn resolve_element_impl(entry: &RefEntry) -> Result<NativeHandle, AdapterError> {
        with_automation(|automation| resolve_within(automation, entry))
    }

    fn resolve_within(
        automation: &UIAutomation,
        entry: &RefEntry,
    ) -> Result<NativeHandle, AdapterError> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let walker = automation
            .get_control_view_walker()
            .map_err(|err| hresult_to_adapter_error(&err))?;

        for attempt in 0..RESOLVE_ATTEMPTS {
            if can_use_path_fast_path(entry) {
                let path_roots = path_candidate_roots(automation, entry);
                if let Ok(handle) = find_entry_by_path(&walker, &path_roots, entry) {
                    return Ok(handle);
                }
                if should_retry_scoped_path_resolution(entry) {
                    sleep_between(attempt, deadline);
                    continue;
                }
            }
            if !can_use_broad_search(entry) {
                sleep_between(attempt, deadline);
                continue;
            }
            let roots = candidate_roots(automation, entry);
            if let Ok(handle) = find_entry_in_roots(&walker, roots, entry, deadline) {
                return Ok(handle);
            }
            sleep_between(attempt, deadline);
        }

        Err(stale_ref_error(entry))
    }

    fn sleep_between(attempt: i32, deadline: Instant) {
        if attempt + 1 < RESOLVE_ATTEMPTS && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(75));
        }
    }

    fn can_use_path_fast_path(entry: &RefEntry) -> bool {
        (entry.root_ref.is_none() || entry.path_is_absolute)
            && !entry.path.is_empty()
            && (entry.bounds_hash.is_some()
                || entry.source_window_id.is_some()
                || entry.source_window_title.is_some())
    }

    fn requires_scoped_path_resolution(entry: &RefEntry) -> bool {
        (entry.root_ref.is_none() || entry.path_is_absolute)
            && entry.bounds_hash.is_none()
            && !entry.path.is_empty()
            && (entry.source_window_id.is_some() || entry.source_window_title.is_some())
    }

    fn should_retry_scoped_path_resolution(entry: &RefEntry) -> bool {
        requires_scoped_path_resolution(entry)
    }

    fn can_use_broad_search(entry: &RefEntry) -> bool {
        entry.bounds_hash.is_some() || has_meaningful_identity(entry)
    }

    fn path_candidate_roots(automation: &UIAutomation, entry: &RefEntry) -> Vec<UIElement> {
        if entry.bounds_hash.is_some() {
            return candidate_roots(automation, entry);
        }
        scoped_surface_root(automation, entry)
    }

    fn scoped_surface_root(automation: &UIAutomation, entry: &RefEntry) -> Vec<UIElement> {
        let root = match entry.source_surface {
            SnapshotSurface::Window => window_root(automation, &synth_window(entry)),
            SnapshotSurface::Focused => focused_root(automation, entry.pid),
            SnapshotSurface::Menu => menu_root(automation, entry.pid),
            SnapshotSurface::Menubar => menubar_root(automation, &synth_window(entry)),
            SnapshotSurface::Alert => alert_root(automation, entry.pid),
            SnapshotSurface::Sheet | SnapshotSurface::Popover => return Vec::new(),
        };
        root.ok().into_iter().collect()
    }

    fn candidate_roots(automation: &UIAutomation, entry: &RefEntry) -> Vec<UIElement> {
        let mut roots = Vec::new();
        let pid = entry.pid as u32;

        if let Some(value) = entry
            .source_window_id
            .as_deref()
            .and_then(hwnd_value_from_window_id)
        {
            push_ok(&mut roots, element_from_hwnd(automation, value));
        }

        push_ok(&mut roots, window_root(automation, &synth_window(entry)));

        if let Ok(foreground) = element_from_hwnd(automation, foreground_window_value()) {
            if foreground.get_process_id().ok() == Some(pid) {
                roots.push(foreground);
            }
        }

        for value in top_level_windows_for_pid(pid) {
            push_ok(&mut roots, element_from_hwnd(automation, value));
        }

        if let Ok(menu) = menu_root(automation, entry.pid) {
            roots.push(menu);
        }

        roots
    }

    fn synth_window(entry: &RefEntry) -> WindowInfo {
        WindowInfo {
            id: entry.source_window_id.clone().unwrap_or_default(),
            title: entry.source_window_title.clone().unwrap_or_default(),
            app: entry.source_app.clone().unwrap_or_default(),
            pid: entry.pid,
            bounds: None,
            is_focused: false,
        }
    }

    fn element_from_hwnd(
        automation: &UIAutomation,
        value: isize,
    ) -> Result<UIElement, AdapterError> {
        automation
            .element_from_handle(Handle::from(value))
            .map_err(|err| hresult_to_adapter_error(&err))
    }

    fn push_ok(roots: &mut Vec<UIElement>, result: Result<UIElement, AdapterError>) {
        if let Ok(element) = result {
            roots.push(element);
        }
    }

    fn find_entry_by_path(
        walker: &UITreeWalker,
        roots: &[UIElement],
        entry: &RefEntry,
    ) -> Result<NativeHandle, AdapterError> {
        if entry.path.is_empty() {
            return Err(AdapterError::element_not_found("element"));
        }
        for root in roots {
            let Some(candidate) = element_at_path(walker, root, &entry.path) else {
                continue;
            };
            if element_matches_entry(&candidate, entry) {
                return Ok(handle_from_element(candidate));
            }
        }
        Err(AdapterError::element_not_found("element"))
    }

    fn element_at_path(
        walker: &UITreeWalker,
        root: &UIElement,
        path: &RefPath,
    ) -> Option<UIElement> {
        let mut current: Option<UIElement> = None;
        for idx in path.iter() {
            let parent = current.as_ref().unwrap_or(root);
            let children = walker.get_children(parent)?;
            current = Some(children.into_iter().nth(*idx)?);
        }
        current
    }

    fn find_entry_in_roots(
        walker: &UITreeWalker,
        roots: Vec<UIElement>,
        entry: &RefEntry,
        deadline: Instant,
    ) -> Result<NativeHandle, AdapterError> {
        for root in roots {
            let mut ancestors: FxHashSet<Vec<i32>> = FxHashSet::default();
            if let Ok(handle) = find_element_recursive(
                walker,
                root,
                entry,
                0,
                RESOLVE_DEPTH,
                &mut ancestors,
                deadline,
            ) {
                return Ok(handle);
            }
        }
        Err(AdapterError::element_not_found("element"))
    }

    #[allow(clippy::too_many_arguments)]
    fn find_element_recursive(
        walker: &UITreeWalker,
        el: UIElement,
        entry: &RefEntry,
        depth: u8,
        max_depth: u8,
        ancestors: &mut FxHashSet<Vec<i32>>,
        deadline: Instant,
    ) -> Result<NativeHandle, AdapterError> {
        if Instant::now() > deadline {
            return Err(
                AdapterError::new(ErrorCode::Timeout, "Element resolution timed out")
                    .with_suggestion("Retry the command, or run 'snapshot' if the UI changed."),
            );
        }

        let rid = runtime_id(&el);
        if let Some(id) = rid.as_ref() {
            if !ancestors.insert(id.clone()) {
                return Err(AdapterError::element_not_found("element"));
            }
        }

        if element_matches_entry(&el, entry) {
            remove_ancestor(ancestors, rid.as_ref());
            return Ok(handle_from_element(el));
        }

        if depth >= max_depth {
            remove_ancestor(ancestors, rid.as_ref());
            return Err(AdapterError::element_not_found("element"));
        }

        if should_prune_by_bounds(read_bounds(&el).as_ref(), entry, depth) {
            remove_ancestor(ancestors, rid.as_ref());
            return Err(AdapterError::element_not_found("element"));
        }

        let children = walker.get_children(&el).unwrap_or_default();
        for child in children {
            if let Ok(handle) = find_element_recursive(
                walker,
                child,
                entry,
                depth + 1,
                max_depth,
                ancestors,
                deadline,
            ) {
                remove_ancestor(ancestors, rid.as_ref());
                return Ok(handle);
            }
        }

        remove_ancestor(ancestors, rid.as_ref());
        Err(AdapterError::element_not_found("element"))
    }

    fn remove_ancestor(ancestors: &mut FxHashSet<Vec<i32>>, rid: Option<&Vec<i32>>) {
        if let Some(id) = rid {
            ancestors.remove(id);
        }
    }

    fn element_matches_entry(el: &UIElement, entry: &RefEntry) -> bool {
        element_matches_role_identity(el, entry) && bounds_match(read_bounds(el).as_ref(), entry)
    }

    fn element_matches_role_identity(el: &UIElement, entry: &RefEntry) -> bool {
        if element_role(el) != entry.role {
            return false;
        }
        let (name, value, description) = node_identity(el);
        identity_matches(
            entry,
            name.as_deref(),
            value.as_deref(),
            description.as_deref(),
        )
    }

    fn element_role(el: &UIElement) -> String {
        promote_toggle_button(
            control_type_to_role(control_type_id(el)),
            supports_toggle(el),
        )
        .to_string()
    }

    fn node_identity(el: &UIElement) -> (Option<String>, Option<String>, Option<String>) {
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
        (name, value, description)
    }

    fn stale_ref_error(entry: &RefEntry) -> AdapterError {
        AdapterError::new(
            ErrorCode::StaleRef,
            format!(
                "Element not found: role={}, name={:?}, description={:?}",
                entry.role,
                entry.name.as_deref().unwrap_or("(none)"),
                entry.description.as_deref().unwrap_or("(none)")
            ),
        )
        .with_suggestion("Run 'snapshot' to refresh, then retry with the updated ref.")
    }
}

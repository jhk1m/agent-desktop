#![allow(dead_code, unused_imports)]

use agent_desktop_core::adapter::TreeOptions;
use agent_desktop_core::error::AdapterError;
use agent_desktop_core::node::{AccessibilityNode, SurfaceInfo, WindowInfo};

#[cfg(target_os = "windows")]
pub(crate) use imp::{
    alert_root, build_window_tree, focused_root, is_menu_open, list_surfaces_for_pid, menu_root,
    menubar_root, window_root,
};

#[cfg(not(target_os = "windows"))]
pub(crate) fn build_window_tree(
    _win: &WindowInfo,
    _opts: &TreeOptions,
) -> Result<AccessibilityNode, AdapterError> {
    Err(AdapterError::not_supported("get_tree"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn is_menu_open(_pid: i32) -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn list_surfaces_for_pid(_pid: i32) -> Vec<SurfaceInfo> {
    Vec::new()
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use crate::com::{hresult_to_adapter_error, with_automation};
    use crate::system::window_list::{hwnd_value_from_window_id, top_level_windows_for_pid};
    use crate::tree::builder::build_from_element;
    use agent_desktop_core::error::ErrorCode;
    use std::ffi::c_void;
    use uiautomation::types::{Handle, TreeScope, UIProperty};
    use uiautomation::variants::Variant;
    use uiautomation::{UIAutomation, UIElement};
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GW_OWNER, GWL_STYLE, GetClassNameW, GetWindow, GetWindowLongW,
        GetWindowThreadProcessId, IsWindowVisible, WS_POPUP,
    };
    use windows::core::BOOL;

    const CONTROL_TYPE_MENU_BAR: i32 = 50010;
    const MENU_CLASS: &str = "#32768";
    const DIALOG_CLASS: &str = "#32770";

    pub(crate) fn build_window_tree(
        win: &WindowInfo,
        opts: &TreeOptions,
    ) -> Result<AccessibilityNode, AdapterError> {
        use agent_desktop_core::adapter::SnapshotSurface;
        with_automation(|automation| {
            let root = match opts.surface {
                SnapshotSurface::Window => window_root(automation, win)?,
                SnapshotSurface::Focused => focused_root(automation, win.pid)?,
                SnapshotSurface::Menu => menu_root(automation, win.pid)?,
                SnapshotSurface::Menubar => menubar_root(automation, win)?,
                SnapshotSurface::Alert => alert_root(automation, win.pid)?,
                SnapshotSurface::Sheet => {
                    return Err(AdapterError::element_not_found(
                        "Sheet surface is not supported on Windows",
                    ));
                }
                SnapshotSurface::Popover => {
                    return Err(AdapterError::element_not_found(
                        "Popover surface is not supported on Windows",
                    ));
                }
            };
            build_from_element(automation, &root, opts)
        })
    }

    pub(crate) fn window_root(
        automation: &UIAutomation,
        win: &WindowInfo,
    ) -> Result<UIElement, AdapterError> {
        if let Some(value) = hwnd_value_from_window_id(&win.id) {
            if let Ok(element) = element_from_hwnd_value(automation, value) {
                return Ok(element);
            }
        }
        let candidates = top_level_windows_for_pid(win.pid as u32);
        for value in &candidates {
            if window_title(*value) == win.title {
                if let Ok(element) = element_from_hwnd_value(automation, *value) {
                    return Ok(element);
                }
            }
        }
        if let Some(first) = candidates.first() {
            return element_from_hwnd_value(automation, *first);
        }
        Err(AdapterError::new(
            ErrorCode::WindowNotFound,
            "No top-level window found for the requested application",
        ))
    }

    pub(crate) fn focused_root(
        automation: &UIAutomation,
        pid: i32,
    ) -> Result<UIElement, AdapterError> {
        let element = automation
            .get_focused_element()
            .map_err(|err| hresult_to_adapter_error(&err))?;
        match element.get_process_id() {
            Ok(actual) if actual == pid as u32 => Ok(element),
            _ => Err(AdapterError::element_not_found(
                "The focused element belongs to another application",
            )),
        }
    }

    pub(crate) fn menu_root(
        automation: &UIAutomation,
        pid: i32,
    ) -> Result<UIElement, AdapterError> {
        let value = find_window_for_pid(pid, |handle| window_class(handle) == MENU_CLASS)
            .ok_or_else(|| AdapterError::element_not_found("No open context menu"))?;
        element_from_hwnd_value(automation, value)
    }

    pub(crate) fn menubar_root(
        automation: &UIAutomation,
        win: &WindowInfo,
    ) -> Result<UIElement, AdapterError> {
        let root = window_root(automation, win)?;
        let condition = automation
            .create_property_condition(
                UIProperty::ControlType,
                Variant::from(CONTROL_TYPE_MENU_BAR),
                None,
            )
            .map_err(|err| hresult_to_adapter_error(&err))?;
        root.find_first(TreeScope::Descendants, &condition)
            .map_err(|_| AdapterError::element_not_found("No menu bar found"))
    }

    pub(crate) fn alert_root(
        automation: &UIAutomation,
        pid: i32,
    ) -> Result<UIElement, AdapterError> {
        let value = find_window_for_pid(pid, |handle| window_class(handle) == DIALOG_CLASS)
            .or_else(|| find_window_for_pid(pid, is_owned_popup))
            .ok_or_else(|| AdapterError::element_not_found("No open alert or dialog"))?;
        element_from_hwnd_value(automation, value)
    }

    pub(crate) fn is_menu_open(pid: i32) -> bool {
        find_window_for_pid(pid, |handle| window_class(handle) == MENU_CLASS).is_some()
    }

    pub(crate) fn list_surfaces_for_pid(pid: i32) -> Vec<SurfaceInfo> {
        let mut surfaces = Vec::new();
        for value in top_level_windows_for_pid(pid as u32) {
            let class = window_class(value);
            let kind = if class == MENU_CLASS {
                "context_menu"
            } else if class == DIALOG_CLASS {
                "alert"
            } else {
                "window"
            };
            surfaces.push(SurfaceInfo {
                kind: kind.into(),
                title: Some(window_title(value)).filter(|title| !title.is_empty()),
                item_count: None,
            });
        }
        if is_menu_open(pid)
            && !surfaces
                .iter()
                .any(|surface| surface.kind == "context_menu")
        {
            surfaces.push(SurfaceInfo {
                kind: "context_menu".into(),
                title: None,
                item_count: None,
            });
        }
        surfaces
    }

    fn element_from_hwnd_value(
        automation: &UIAutomation,
        value: isize,
    ) -> Result<UIElement, AdapterError> {
        automation
            .element_from_handle(Handle::from(value))
            .map_err(|err| hresult_to_adapter_error(&err))
    }

    fn hwnd(value: isize) -> HWND {
        HWND(value as *mut c_void)
    }

    fn pid_for_hwnd(value: isize) -> Option<u32> {
        let mut pid: u32 = 0;
        let tid = unsafe { GetWindowThreadProcessId(hwnd(value), Some(&mut pid)) };
        if tid == 0 { None } else { Some(pid) }
    }

    fn window_class(value: isize) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd(value), &mut buf) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    fn window_title(value: isize) -> String {
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextLengthW, GetWindowTextW};
        let len = unsafe { GetWindowTextLengthW(hwnd(value)) };
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = unsafe { GetWindowTextW(hwnd(value), &mut buf) };
        if copied <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..copied as usize])
    }

    fn is_owned_popup(value: isize) -> bool {
        let style = unsafe { GetWindowLongW(hwnd(value), GWL_STYLE) } as u32;
        if style & WS_POPUP.0 == 0 {
            return false;
        }
        let owner = unsafe { GetWindow(hwnd(value), GW_OWNER) };
        matches!(owner, Ok(handle) if !handle.0.is_null())
    }

    fn find_window_for_pid(pid: i32, predicate: impl Fn(isize) -> bool) -> Option<isize> {
        for value in all_hwnd_values() {
            if !unsafe { IsWindowVisible(hwnd(value)).as_bool() } {
                continue;
            }
            if pid_for_hwnd(value) != Some(pid as u32) {
                continue;
            }
            if predicate(value) {
                return Some(value);
            }
        }
        None
    }

    unsafe extern "system" fn collect(handle: HWND, lparam: LPARAM) -> BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<isize>) };
        list.push(handle.0 as isize);
        BOOL(1)
    }

    fn all_hwnd_values() -> Vec<isize> {
        crate::com::ensure_dpi_awareness();
        let mut list: Vec<isize> = Vec::new();
        let ptr = &mut list as *mut Vec<isize> as isize;
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(ptr));
        }
        list
    }
}

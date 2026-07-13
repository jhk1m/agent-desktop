#[cfg(not(target_os = "windows"))]
use agent_desktop_core::{adapter::WindowFilter, error::AdapterError, node::WindowInfo};

/// Formats a window handle value into the cross-platform window id scheme
/// (`"w-{hwnd}"`). The value is the raw `HWND` reinterpreted as `isize`.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn window_id_from_hwnd_value(hwnd: isize) -> String {
    format!("w-{hwnd}")
}

/// Parses a `"w-{hwnd}"` window id back into its handle value. Returns `None`
/// for ids that do not carry a valid integer handle.
#[cfg(test)]
pub(crate) fn hwnd_value_from_window_id(id: &str) -> Option<isize> {
    id.strip_prefix("w-")?.parse().ok()
}

#[cfg(target_os = "windows")]
pub(crate) use imp::{foreground_window_value, list_windows_impl, top_level_windows_for_pid};

#[cfg(not(target_os = "windows"))]
pub(crate) fn list_windows_impl(_filter: &WindowFilter) -> Result<Vec<WindowInfo>, AdapterError> {
    Err(AdapterError::not_supported("list_windows"))
}

#[cfg(target_os = "windows")]
mod imp {
    use agent_desktop_core::adapter::WindowFilter;
    use agent_desktop_core::error::AdapterError;
    use agent_desktop_core::node::{Rect, WindowInfo};
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GWL_EXSTYLE, GetForegroundWindow, GetWindowLongW, GetWindowRect,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        WS_EX_TOOLWINDOW,
    };
    use windows::core::BOOL;

    fn hwnd(value: isize) -> HWND {
        HWND(value as *mut c_void)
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

    fn pid_for_hwnd(value: isize) -> Option<u32> {
        let mut pid: u32 = 0;
        let tid = unsafe { GetWindowThreadProcessId(hwnd(value), Some(&mut pid)) };
        if tid == 0 { None } else { Some(pid) }
    }

    fn is_visible(value: isize) -> bool {
        unsafe { IsWindowVisible(hwnd(value)).as_bool() }
    }

    fn is_cloaked(value: isize) -> bool {
        let mut cloaked: u32 = 0;
        let result = unsafe {
            DwmGetWindowAttribute(
                hwnd(value),
                DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut c_void,
                size_of::<u32>() as u32,
            )
        };
        result.is_ok() && cloaked != 0
    }

    fn is_tool_window(value: isize) -> bool {
        let ex = unsafe { GetWindowLongW(hwnd(value), GWL_EXSTYLE) } as u32;
        ex & WS_EX_TOOLWINDOW.0 != 0
    }

    fn window_title(value: isize) -> String {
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

    fn window_bounds(value: isize) -> Option<Rect> {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(hwnd(value), &mut rect).ok()? };
        Some(Rect {
            x: rect.left as f64,
            y: rect.top as f64,
            width: (rect.right - rect.left) as f64,
            height: (rect.bottom - rect.top) as f64,
        })
    }

    fn foreground_value() -> isize {
        unsafe { GetForegroundWindow().0 as isize }
    }

    pub(crate) fn foreground_window_value() -> isize {
        crate::com::ensure_dpi_awareness();
        foreground_value()
    }

    fn window_info_for(value: isize, foreground: isize) -> Option<WindowInfo> {
        if !is_visible(value) || is_cloaked(value) || is_tool_window(value) {
            return None;
        }
        let title = window_title(value);
        if title.is_empty() {
            return None;
        }
        let pid = pid_for_hwnd(value)?;
        let app = crate::system::app_list::exe_stem_for_pid(pid).unwrap_or_default();
        Some(WindowInfo {
            id: super::window_id_from_hwnd_value(value),
            title,
            app,
            pid: pid as i32,
            bounds: window_bounds(value),
            is_focused: value == foreground,
        })
    }

    fn app_matches(win: &WindowInfo, app_filter: Option<&str>) -> bool {
        match app_filter {
            None => true,
            Some(name) => win.app.eq_ignore_ascii_case(name),
        }
    }

    pub(crate) fn list_windows_impl(
        filter: &WindowFilter,
    ) -> Result<Vec<WindowInfo>, AdapterError> {
        let foreground = foreground_value();
        let app_filter = filter.app.as_deref();

        if filter.focused_only {
            let mut out = Vec::new();
            if let Some(win) = window_info_for(foreground, foreground) {
                if app_matches(&win, app_filter) {
                    out.push(win);
                }
            }
            return Ok(out);
        }

        let mut out = Vec::new();
        for value in all_hwnd_values() {
            if let Some(win) = window_info_for(value, foreground) {
                if app_matches(&win, app_filter) {
                    out.push(win);
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn top_level_windows_for_pid(pid: u32) -> Vec<isize> {
        all_hwnd_values()
            .into_iter()
            .filter(|&value| is_visible(value) && pid_for_hwnd(value) == Some(pid))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_id_round_trips() {
        for value in [1_isize, 4521, isize::MAX, 0x2006C6] {
            let id = window_id_from_hwnd_value(value);
            assert_eq!(id, format!("w-{value}"));
            assert_eq!(hwnd_value_from_window_id(&id), Some(value));
        }
    }

    #[test]
    fn parse_rejects_malformed_ids() {
        assert_eq!(hwnd_value_from_window_id("4521"), None);
        assert_eq!(hwnd_value_from_window_id("w-"), None);
        assert_eq!(hwnd_value_from_window_id("w-abc"), None);
        assert_eq!(hwnd_value_from_window_id("window-1"), None);
    }
}

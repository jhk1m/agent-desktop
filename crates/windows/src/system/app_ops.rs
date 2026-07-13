use agent_desktop_core::{error::AdapterError, node::WindowInfo};

pub(crate) fn focus_window_impl(win: &WindowInfo) -> Result<(), AdapterError> {
    #[cfg(target_os = "windows")]
    {
        imp::focus_window(win)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = win;
        Err(AdapterError::not_supported("focus_window"))
    }
}

pub(crate) fn launch_app_impl(id: &str, timeout_ms: u64) -> Result<WindowInfo, AdapterError> {
    #[cfg(target_os = "windows")]
    {
        imp::launch_app(id, timeout_ms)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (id, timeout_ms);
        Err(AdapterError::not_supported("launch_app"))
    }
}

pub(crate) fn close_app_impl(id: &str, force: bool) -> Result<(), AdapterError> {
    #[cfg(target_os = "windows")]
    {
        imp::close_app(id, force)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (id, force);
        Err(AdapterError::not_supported("close_app"))
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use agent_desktop_core::adapter::WindowFilter;
    use agent_desktop_core::error::{AdapterError, ErrorCode};
    use agent_desktop_core::node::WindowInfo;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
    use windows::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::{
        IsIconic, SMTO_ABORTIFHUNG, SW_RESTORE, SW_SHOWNORMAL, SendMessageTimeoutW,
        SetForegroundWindow, ShowWindow, WM_CLOSE,
    };
    use windows::core::PCWSTR;

    fn hwnd(value: isize) -> HWND {
        HWND(value as *mut c_void)
    }

    fn resolve_hwnd(win: &WindowInfo) -> Result<isize, AdapterError> {
        crate::system::window_list::hwnd_value_from_window_id(&win.id).ok_or_else(|| {
            AdapterError::new(
                ErrorCode::WindowNotFound,
                format!("Invalid window id '{}'", win.id),
            )
            .with_suggestion("Run 'list-windows' to get valid window IDs.")
        })
    }

    /// Best-effort foreground activation. Restores a minimized window and calls
    /// `SetForegroundWindow`, which the OS foreground-lock rule may reject when
    /// the caller is not itself the foreground process; the rejection is not
    /// treated as an error here so the core `focus-window` command's focus poll
    /// decides whether focus settled. AttachThreadInput escalation is deferred.
    pub(crate) fn focus_window(win: &WindowInfo) -> Result<(), AdapterError> {
        let handle = hwnd(resolve_hwnd(win)?);
        unsafe {
            if IsIconic(handle).as_bool() {
                let _ = ShowWindow(handle, SW_RESTORE);
            }
            let _ = SetForegroundWindow(handle);
        }
        Ok(())
    }

    pub(crate) fn launch_app(id: &str, timeout_ms: u64) -> Result<WindowInfo, AdapterError> {
        if id.contains("..") {
            return Err(AdapterError::new(
                ErrorCode::InvalidArgs,
                format!("Invalid app identifier: '{id}'"),
            )
            .with_suggestion("Use an app name like 'notepad' or a full path to an executable."));
        }
        if let Some(win) = first_window_for_app(id) {
            return Ok(win);
        }
        shell_execute(id)?;
        let start = Instant::now();
        let timeout = Duration::from_millis(timeout_ms);
        loop {
            std::thread::sleep(Duration::from_millis(100));
            if let Some(win) = first_window_for_app(id) {
                return Ok(win);
            }
            if start.elapsed() > timeout {
                break;
            }
        }
        Err(AdapterError::new(
            ErrorCode::AppNotFound,
            format!("App '{id}' launched but no window appeared within {timeout_ms} ms"),
        )
        .with_suggestion("The app may take longer to start, or it may not create a visible window"))
    }

    fn shell_execute(id: &str) -> Result<(), AdapterError> {
        let file: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            lpFile: PCWSTR(file.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe {
            ShellExecuteExW(&mut info).map_err(|err| {
                AdapterError::new(ErrorCode::AppNotFound, format!("Failed to launch '{id}'"))
                    .with_suggestion("Verify the application name or provide a full path.")
                    .with_platform_detail(format!(
                        "HRESULT 0x{:08X}: {}",
                        err.code().0 as u32,
                        err.message()
                    ))
            })
        }
    }

    fn first_window_for_app(id: &str) -> Option<WindowInfo> {
        let filter = WindowFilter {
            focused_only: false,
            app: Some(id.to_string()),
        };
        crate::system::window_list::list_windows_impl(&filter)
            .ok()?
            .into_iter()
            .next()
    }

    pub(crate) fn close_app(id: &str, force: bool) -> Result<(), AdapterError> {
        let pids = crate::system::app_list::pids_for_app_name(id)?;
        if pids.is_empty() {
            return Err(AdapterError::new(
                ErrorCode::AppNotFound,
                format!("No running application named '{id}'"),
            )
            .with_suggestion("Run 'list-apps' to see running applications."));
        }
        if force {
            for pid in pids {
                terminate(pid);
            }
        } else {
            for pid in &pids {
                for value in crate::system::window_list::top_level_windows_for_pid(*pid) {
                    request_close(value);
                }
            }
        }
        Ok(())
    }

    fn terminate(pid: u32) {
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(handle, 1);
                let _ = CloseHandle(handle);
            }
        }
    }

    fn request_close(value: isize) {
        unsafe {
            SendMessageTimeoutW(
                hwnd(value),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                2000,
                None,
            );
        }
    }
}

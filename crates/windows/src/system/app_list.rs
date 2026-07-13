use agent_desktop_core::{error::AdapterError, node::AppInfo};

pub(crate) fn list_apps_impl() -> Result<Vec<AppInfo>, AdapterError> {
    #[cfg(target_os = "windows")]
    {
        imp::list_apps_impl()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(AdapterError::not_supported("list_apps"))
    }
}

#[cfg(target_os = "windows")]
pub(crate) use imp::{exe_stem_for_pid, pids_for_app_name};

#[cfg(target_os = "windows")]
mod imp {
    use agent_desktop_core::adapter::WindowFilter;
    use agent_desktop_core::error::AdapterError;
    use agent_desktop_core::node::AppInfo;
    use std::collections::HashSet;
    use std::path::Path;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, MAX_PATH};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    pub(crate) fn exe_stem_for_pid(pid: u32) -> Option<String> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()? };
        let stem = query_stem(handle);
        unsafe {
            let _ = CloseHandle(handle);
        }
        stem
    }

    fn query_stem(handle: HANDLE) -> Option<String> {
        let mut buf = [0u16; MAX_PATH as usize];
        let mut len = buf.len() as u32;
        let result = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        };
        result.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
    }

    fn all_windows() -> Result<Vec<agent_desktop_core::node::WindowInfo>, AdapterError> {
        let filter = WindowFilter {
            focused_only: false,
            app: None,
        };
        crate::system::window_list::list_windows_impl(&filter)
    }

    pub(crate) fn list_apps_impl() -> Result<Vec<AppInfo>, AdapterError> {
        let mut seen = HashSet::new();
        let mut apps = Vec::new();
        for win in all_windows()? {
            if seen.insert(win.pid) {
                apps.push(AppInfo {
                    name: win.app,
                    pid: win.pid,
                    bundle_id: None,
                });
            }
        }
        apps.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then_with(|| a.pid.cmp(&b.pid))
        });
        Ok(apps)
    }

    pub(crate) fn pids_for_app_name(name: &str) -> Result<Vec<u32>, AdapterError> {
        let mut seen = HashSet::new();
        let mut pids = Vec::new();
        for win in all_windows()? {
            if win.app.eq_ignore_ascii_case(name) && seen.insert(win.pid) {
                pids.push(win.pid as u32);
            }
        }
        Ok(pids)
    }
}

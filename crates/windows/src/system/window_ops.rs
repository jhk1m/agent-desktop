use agent_desktop_core::{action::WindowOp, error::AdapterError, node::WindowInfo};

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use agent_desktop_core::error::ErrorCode;
    use std::ffi::c_void;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SET_WINDOW_POS_FLAGS, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow,
    };

    fn hwnd(value: isize) -> HWND {
        HWND(value as *mut c_void)
    }

    fn resolve(win: &WindowInfo) -> Result<isize, AdapterError> {
        crate::system::window_list::hwnd_value_from_window_id(&win.id).ok_or_else(|| {
            AdapterError::new(
                ErrorCode::WindowNotFound,
                format!("Invalid window id '{}'", win.id),
            )
            .with_suggestion("Run 'list-windows' to get valid window IDs.")
        })
    }

    pub fn execute(win: &WindowInfo, op: WindowOp) -> Result<(), AdapterError> {
        let handle = hwnd(resolve(win)?);
        match op {
            WindowOp::Move { x, y } => set_pos(
                handle,
                x as i32,
                y as i32,
                0,
                0,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE,
                "Move",
            ),
            WindowOp::Resize { width, height } => set_pos(
                handle,
                0,
                0,
                width as i32,
                height as i32,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE,
                "Resize",
            ),
            WindowOp::Minimize => {
                unsafe {
                    let _ = ShowWindow(handle, SW_MINIMIZE);
                }
                Ok(())
            }
            WindowOp::Maximize => {
                unsafe {
                    let _ = ShowWindow(handle, SW_MAXIMIZE);
                }
                Ok(())
            }
            WindowOp::Restore => {
                unsafe {
                    let _ = ShowWindow(handle, SW_RESTORE);
                }
                Ok(())
            }
        }
    }

    fn set_pos(
        handle: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: SET_WINDOW_POS_FLAGS,
        op: &str,
    ) -> Result<(), AdapterError> {
        unsafe { SetWindowPos(handle, None, x, y, cx, cy, flags) }.map_err(|err| {
            AdapterError::new(ErrorCode::ActionFailed, format!("{op} failed"))
                .with_suggestion("Window may not support this operation. Try 'focus-window' first.")
                .with_platform_detail(format!(
                    "HRESULT 0x{:08X}: {}",
                    err.code().0 as u32,
                    err.message()
                ))
        })
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    pub fn execute(_win: &WindowInfo, _op: WindowOp) -> Result<(), AdapterError> {
        Err(AdapterError::not_supported("window_op"))
    }
}

pub use imp::execute;

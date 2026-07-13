#![allow(dead_code)]

use agent_desktop_core::error::AdapterError;

/// Clipboard access via the Win32 clipboard API. `OpenClipboard` fails when
/// another process holds the clipboard, so every operation retries a bounded
/// number of times before giving up. A RAII guard guarantees `CloseClipboard`
/// runs even on early return. `get` mirrors the macOS adapter: an empty or
/// non-text clipboard yields an empty string rather than an error.
#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use agent_desktop_core::error::ErrorCode;
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;
    const OPEN_ATTEMPTS: u32 = 10;
    const OPEN_RETRY_MS: u64 = 15;

    struct ClipboardGuard;

    impl ClipboardGuard {
        fn open() -> Result<Self, AdapterError> {
            for attempt in 0..OPEN_ATTEMPTS {
                if unsafe { OpenClipboard(Some(HWND(std::ptr::null_mut()))) }.is_ok() {
                    return Ok(Self);
                }
                if attempt + 1 < OPEN_ATTEMPTS {
                    std::thread::sleep(std::time::Duration::from_millis(OPEN_RETRY_MS));
                }
            }
            Err(AdapterError::new(
                ErrorCode::ActionFailed,
                "Clipboard is busy and could not be opened",
            )
            .with_suggestion("Another application is holding the clipboard; retry shortly."))
        }
    }

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    pub(crate) fn get() -> Result<String, AdapterError> {
        tracing::debug!("clipboard: get");
        let _guard = ClipboardGuard::open()?;
        let handle = match unsafe { GetClipboardData(CF_UNICODETEXT) } {
            Ok(handle) if !handle.0.is_null() => handle,
            _ => {
                tracing::debug!("clipboard: get -> empty");
                return Ok(String::new());
            }
        };
        let hglobal = HGLOBAL(handle.0);
        let ptr = unsafe { GlobalLock(hglobal) } as *const u16;
        if ptr.is_null() {
            return Ok(String::new());
        }
        let text = unsafe { read_wide_string(ptr) };
        unsafe {
            let _ = GlobalUnlock(hglobal);
        }
        tracing::debug!("clipboard: get -> {} chars", text.len());
        Ok(text)
    }

    pub(crate) fn set(text: &str) -> Result<(), AdapterError> {
        tracing::debug!("clipboard: set {} chars", text.len());
        let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::mem::size_of_val(units.as_slice());

        let _guard = ClipboardGuard::open()?;
        unsafe { EmptyClipboard() }.map_err(|err| clipboard_error("EmptyClipboard failed", err))?;

        let hglobal = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }
            .map_err(|err| clipboard_error("GlobalAlloc failed for clipboard buffer", err))?;
        let dst = unsafe { GlobalLock(hglobal) } as *mut u16;
        if dst.is_null() {
            unsafe {
                let _ = GlobalFree(Some(hglobal));
            }
            return Err(AdapterError::internal("GlobalLock returned null"));
        }
        unsafe {
            std::ptr::copy_nonoverlapping(units.as_ptr(), dst, units.len());
            let _ = GlobalUnlock(hglobal);
        }

        match unsafe { SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hglobal.0))) } {
            Ok(_) => Ok(()),
            Err(err) => {
                unsafe {
                    let _ = GlobalFree(Some(hglobal));
                }
                Err(clipboard_error("SetClipboardData failed", err))
            }
        }
    }

    pub(crate) fn clear() -> Result<(), AdapterError> {
        tracing::debug!("clipboard: clear");
        let _guard = ClipboardGuard::open()?;
        unsafe { EmptyClipboard() }.map_err(|err| clipboard_error("EmptyClipboard failed", err))
    }

    unsafe fn read_wide_string(ptr: *const u16) -> String {
        let mut len = 0usize;
        while unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        String::from_utf16_lossy(slice)
    }

    fn clipboard_error(message: &str, err: windows::core::Error) -> AdapterError {
        AdapterError::new(ErrorCode::ActionFailed, message).with_platform_detail(format!(
            "HRESULT 0x{:08X}: {}",
            err.code().0 as u32,
            err.message()
        ))
    }
}

#[cfg(target_os = "windows")]
pub(crate) use imp::{clear, get, set};

#[cfg(not(target_os = "windows"))]
pub(crate) fn get() -> Result<String, AdapterError> {
    Err(AdapterError::not_supported("clipboard_get"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn set(_text: &str) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("clipboard_set"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn clear() -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("clipboard_clear"))
}

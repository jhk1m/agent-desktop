#[cfg(target_os = "windows")]
#[allow(unused_imports)]
pub(crate) use imp::*;

#[cfg(target_os = "windows")]
#[allow(dead_code)]
mod imp {
    use agent_desktop_core::{
        adapter::NativeHandle,
        error::{AdapterError, ErrorCode},
    };
    use std::cell::OnceCell;
    use std::ffi::c_void;
    use std::mem::ManuallyDrop;
    use uiautomation::{UIAutomation, UIElement};
    use windows::Win32::UI::Accessibility::IUIAutomationElement;
    use windows::Win32::UI::HiDpi::{
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
    };
    use windows::core::Interface;

    thread_local! {
        static UIA_SESSION: OnceCell<UIAutomation> = const { OnceCell::new() };
        static DPI_READY: OnceCell<()> = const { OnceCell::new() };
    }

    pub(crate) fn ensure_dpi_awareness() {
        DPI_READY.with(|cell| {
            cell.get_or_init(|| unsafe {
                let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            });
        });
    }

    /// Runs `f` with the thread-local UI Automation session. The session is
    /// created lazily on first use; creation also initializes COM for the
    /// thread and sets per-monitor (v2) DPI awareness once per process.
    pub(crate) fn with_automation<T>(
        f: impl FnOnce(&UIAutomation) -> Result<T, AdapterError>,
    ) -> Result<T, AdapterError> {
        ensure_dpi_awareness();
        UIA_SESSION.with(|cell| {
            if cell.get().is_none() {
                let created = UIAutomation::new().map_err(|e| hresult_to_adapter_error(&e))?;
                let _ = cell.set(created);
            }
            let automation = cell
                .get()
                .ok_or_else(|| AdapterError::internal("UI Automation session unavailable"))?;
            f(automation)
        })
    }

    /// Takes ownership of `element`'s COM interface and stores it in a
    /// `NativeHandle`. The reference held by `element` is transferred into the
    /// handle; balance it with [`release_native_handle`].
    pub(crate) fn handle_from_element(element: UIElement) -> NativeHandle {
        let iface: IUIAutomationElement = element.into();
        let raw = iface.into_raw();
        unsafe { NativeHandle::from_ptr(raw as *const c_void) }
    }

    /// Releases the COM reference owned by a `NativeHandle` produced by
    /// [`handle_from_element`].
    pub(crate) fn release_native_handle(handle: &NativeHandle) {
        let raw = handle.as_raw();
        if raw.is_null() {
            return;
        }
        unsafe {
            drop(IUIAutomationElement::from_raw(raw as *mut c_void));
        }
    }

    /// Borrows a `NativeHandle` as a `UIElement` without changing its reference
    /// count. The returned value is wrapped in `ManuallyDrop` so dropping it
    /// does not release the handle's reference; the handle remains the owner.
    /// Use the element strictly through `Deref`: moving it out (for example via
    /// `ManuallyDrop::into_inner` or an `.into()` conversion) releases a
    /// reference the borrow does not own and corrupts the COM refcount.
    pub(crate) fn borrow_element(handle: &NativeHandle) -> Option<ManuallyDrop<UIElement>> {
        let raw = handle.as_raw();
        if raw.is_null() {
            return None;
        }
        let iface = unsafe { IUIAutomationElement::from_raw(raw as *mut c_void) };
        Some(ManuallyDrop::new(UIElement::from(iface)))
    }

    /// Maps a UI Automation error to an `AdapterError`, preserving the raw
    /// HRESULT in `platform_detail`. Access-denied and element-not-available
    /// HRESULTs map to `PermDenied` and `ElementNotFound`; everything else is
    /// `Internal`.
    pub(crate) fn hresult_to_adapter_error(err: &uiautomation::Error) -> AdapterError {
        const E_ACCESSDENIED: i32 = 0x8007_0005u32 as i32;
        const UIA_E_ELEMENTNOTAVAILABLE: i32 = 0x8004_0201u32 as i32;

        let code = err.code();
        let detail = format!("HRESULT 0x{:08X}: {}", code as u32, err.message());
        match code {
            E_ACCESSDENIED => AdapterError::new(
                ErrorCode::PermDenied,
                "Access denied by the target application",
            )
            .with_suggestion(
                "The target application may be elevated; retry from an elevated terminal",
            )
            .with_platform_detail(detail),
            UIA_E_ELEMENTNOTAVAILABLE => AdapterError::new(
                ErrorCode::ElementNotFound,
                "The UI element is no longer available",
            )
            .with_suggestion("Run 'snapshot' to refresh refs, then retry")
            .with_platform_detail(detail),
            _ => AdapterError::internal("UI Automation call failed").with_platform_detail(detail),
        }
    }
}

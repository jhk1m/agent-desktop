use agent_desktop_core::{adapter::ImageBuffer, error::AdapterError};

#[cfg(target_os = "windows")]
pub(crate) use imp::{capture_app, capture_screen};

#[cfg(not(target_os = "windows"))]
pub(crate) fn capture_app(_pid: i32) -> Result<ImageBuffer, AdapterError> {
    Err(AdapterError::not_supported("capture_app"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn capture_screen(_idx: usize) -> Result<ImageBuffer, AdapterError> {
    Err(AdapterError::not_supported("capture_screen"))
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use agent_desktop_core::adapter::ImageFormat;
    use agent_desktop_core::error::ErrorCode;
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, HWND, LPARAM, RECT, TRUE};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, HBITMAP, HDC, HGDIOBJ,
        HMONITOR, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, PW_RENDERFULLCONTENT};

    fn hwnd(value: isize) -> HWND {
        HWND(value as *mut c_void)
    }

    struct ScreenDc(HDC);
    impl Drop for ScreenDc {
        fn drop(&mut self) {
            unsafe { ReleaseDC(None, self.0) };
        }
    }

    struct MemDc(HDC);
    impl Drop for MemDc {
        fn drop(&mut self) {
            unsafe {
                let _ = DeleteDC(self.0);
            }
        }
    }

    struct Dib {
        bitmap: HBITMAP,
        bits: *mut c_void,
    }
    impl Drop for Dib {
        fn drop(&mut self) {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
        }
    }

    struct Surface {
        _screen: ScreenDc,
        mem: MemDc,
        dib: Dib,
        width: i32,
        height: i32,
    }

    fn make_surface(width: i32, height: i32) -> Result<Surface, AdapterError> {
        if width <= 0 || height <= 0 {
            return Err(AdapterError::internal(format!(
                "capture target has non-positive size {width}x{height}"
            )));
        }
        crate::com::ensure_dpi_awareness();
        let screen = ScreenDc(unsafe { GetDC(None) });
        if screen.0.is_invalid() {
            return Err(AdapterError::internal("GetDC(screen) returned a null DC"));
        }
        let mem_hdc = unsafe { CreateCompatibleDC(Some(screen.0)) };
        if mem_hdc.is_invalid() {
            return Err(AdapterError::internal("CreateCompatibleDC failed"));
        }
        let mem = MemDc(mem_hdc);

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut c_void = std::ptr::null_mut();
        let bitmap =
            unsafe { CreateDIBSection(Some(screen.0), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }
                .map_err(|e| {
                AdapterError::internal("CreateDIBSection failed")
                    .with_platform_detail(format!("{e}"))
            })?;
        if bits.is_null() {
            let _ = unsafe { DeleteObject(HGDIOBJ(bitmap.0)) };
            return Err(AdapterError::internal(
                "CreateDIBSection produced a null pixel buffer",
            ));
        }

        unsafe { SelectObject(mem.0, HGDIOBJ(bitmap.0)) };

        Ok(Surface {
            _screen: screen,
            mem,
            dib: Dib { bitmap, bits },
            width,
            height,
        })
    }

    fn encode(surface: &Surface) -> Result<ImageBuffer, AdapterError> {
        let width = surface.width as u32;
        let height = surface.height as u32;
        let count = (surface.width as usize) * (surface.height as usize) * 4;
        let src = unsafe { std::slice::from_raw_parts(surface.dib.bits as *const u8, count) };

        let mut rgba = vec![0u8; count];
        for (dst, px) in rgba.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            dst[0] = px[2];
            dst[1] = px[1];
            dst[2] = px[0];
            dst[3] = 255;
        }

        let mut data = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut data, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| {
                AdapterError::internal("png header").with_platform_detail(format!("{e}"))
            })?;
            writer.write_image_data(&rgba).map_err(|e| {
                AdapterError::internal("png encode").with_platform_detail(format!("{e}"))
            })?;
        }

        Ok(ImageBuffer {
            data,
            format: ImageFormat::Png,
            width,
            height,
        })
    }

    fn window_rect(value: isize) -> Option<RECT> {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(hwnd(value), &mut rect).ok()? };
        Some(rect)
    }

    fn area(rect: &RECT) -> i64 {
        (rect.right - rect.left) as i64 * (rect.bottom - rect.top) as i64
    }

    fn pick_window(pid: i32) -> Result<isize, AdapterError> {
        let candidates = crate::system::window_list::top_level_windows_for_pid(pid as u32);
        let mut best: Option<(isize, i64)> = None;
        let mut fallback: Option<isize> = None;
        for value in candidates {
            fallback.get_or_insert(value);
            if unsafe { IsIconic(hwnd(value)) }.as_bool() {
                continue;
            }
            let a = window_rect(value).map(|r| area(&r)).unwrap_or(0);
            if best.map(|(_, ba)| a > ba).unwrap_or(true) {
                best = Some((value, a));
            }
        }
        best.map(|(v, _)| v)
            .or(fallback)
            .ok_or_else(|| AdapterError::internal(format!("no capturable window for pid {pid}")))
    }

    pub(crate) fn capture_app(pid: i32) -> Result<ImageBuffer, AdapterError> {
        tracing::debug!("system: screenshot app pid={pid}");
        let value = pick_window(pid)?;
        let rect = window_rect(value)
            .ok_or_else(|| AdapterError::internal("GetWindowRect failed for capture target"))?;
        let surface = make_surface(rect.right - rect.left, rect.bottom - rect.top)?;

        let ok = unsafe {
            PrintWindow(
                hwnd(value),
                surface.mem.0,
                PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT),
            )
        };
        if ok != TRUE {
            let last = unsafe { GetLastError() };
            if last == ERROR_ACCESS_DENIED {
                return Err(AdapterError::new(
                    ErrorCode::PermDenied,
                    "Access denied capturing the target window",
                )
                .with_suggestion(
                    "The target application may be elevated; retry from an elevated terminal",
                )
                .with_platform_detail(format!(
                    "PrintWindow failed, GetLastError=0x{:08X}",
                    last.0
                )));
            }
            return Err(
                AdapterError::internal("PrintWindow returned FALSE").with_platform_detail(format!(
                    "window may be minimized or GPU-composited; GetLastError=0x{:08X}",
                    last.0
                )),
            );
        }

        encode(&surface)
    }

    unsafe extern "system" fn collect_monitors(
        _monitor: HMONITOR,
        _dc: HDC,
        rect: *mut RECT,
        lparam: LPARAM,
    ) -> windows::core::BOOL {
        let list = unsafe { &mut *(lparam.0 as *mut Vec<RECT>) };
        list.push(unsafe { *rect });
        TRUE
    }

    fn monitor_rects() -> Vec<RECT> {
        crate::com::ensure_dpi_awareness();
        let mut list: Vec<RECT> = Vec::new();
        let ptr = &mut list as *mut Vec<RECT> as isize;
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(collect_monitors), LPARAM(ptr));
        }
        list
    }

    pub(crate) fn capture_screen(idx: usize) -> Result<ImageBuffer, AdapterError> {
        tracing::debug!("system: screenshot screen idx={idx}");
        let monitors = monitor_rects();
        let rect = monitors.get(idx).ok_or_else(|| {
            AdapterError::new(
                ErrorCode::InvalidArgs,
                format!(
                    "screen index {idx} out of range ({} monitor(s))",
                    monitors.len()
                ),
            )
            .with_suggestion(
                "Use a screen index within range, or omit --screen for the primary display",
            )
        })?;

        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let surface = make_surface(width, height)?;

        unsafe {
            BitBlt(
                surface.mem.0,
                0,
                0,
                width,
                height,
                Some(surface._screen.0),
                rect.left,
                rect.top,
                SRCCOPY,
            )
        }
        .map_err(|e| {
            AdapterError::internal("BitBlt failed").with_platform_detail(format!("{e}"))
        })?;

        encode(&surface)
    }
}

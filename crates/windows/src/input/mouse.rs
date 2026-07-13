#![allow(dead_code)]

use agent_desktop_core::{action::MouseButton, action::Point, error::AdapterError};

/// Raw SendInput mouse synthesis normalized over the virtual desktop. Milestone 5
/// consumes [`send_click`] and [`send_move`] for the policy-gated physical
/// fallback; Milestone 6 extends this module with wheel, drag, and button
/// down/up primitives for the top-level mouse commands.
#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use agent_desktop_core::error::ErrorCode;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN,
        MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
        MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    pub(crate) fn send_move(point: &Point) -> Result<(), AdapterError> {
        let (dx, dy) = normalize(point);
        dispatch(&[mouse_input(
            dx,
            dy,
            MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
        )])
    }

    pub(crate) fn send_click(
        point: &Point,
        button: MouseButton,
        count: u32,
    ) -> Result<(), AdapterError> {
        let (dx, dy) = normalize(point);
        let (down, up) = button_flags(&button);
        let move_flags = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        let mut inputs = vec![mouse_input(dx, dy, move_flags)];
        for _ in 0..count.max(1) {
            inputs.push(mouse_input(
                dx,
                dy,
                down | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            ));
            inputs.push(mouse_input(
                dx,
                dy,
                up | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            ));
        }
        dispatch(&inputs)
    }

    fn button_flags(button: &MouseButton) -> (MOUSE_EVENT_FLAGS, MOUSE_EVENT_FLAGS) {
        match button {
            MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
            MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        }
    }

    fn normalize(point: &Point) -> (i32, i32) {
        let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }.max(1);
        let height = unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }.max(1);
        let nx = ((point.x - left as f64) * 65535.0 / width as f64).round();
        let ny = ((point.y - top as f64) * 65535.0 / height as f64).round();
        (nx.clamp(0.0, 65535.0) as i32, ny.clamp(0.0, 65535.0) as i32)
    }

    fn mouse_input(dx: i32, dy: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn dispatch(inputs: &[INPUT]) -> Result<(), AdapterError> {
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err(AdapterError::new(
                ErrorCode::ActionFailed,
                "SendInput rejected one or more mouse events",
            ))
        }
    }
}

#[cfg(target_os = "windows")]
pub(crate) use imp::{send_click, send_move};

#[cfg(not(target_os = "windows"))]
pub(crate) fn send_move(_point: &Point) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("mouse move"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn send_click(
    _point: &Point,
    _button: MouseButton,
    _count: u32,
) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("mouse click"))
}

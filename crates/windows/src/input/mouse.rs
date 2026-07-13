#![allow(dead_code)]

use agent_desktop_core::{
    action::{Direction, DragParams, MouseButton, MouseEvent, Point},
    error::AdapterError,
};

/// Raw SendInput mouse synthesis normalized over the virtual desktop. Milestone 5
/// consumes [`send_click`] and [`send_move`] for the policy-gated physical
/// fallback; Milestone 6 extends this module with wheel, drag, and button
/// down/up primitives for the top-level mouse commands.
#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use agent_desktop_core::action::MouseEventKind;
    use agent_desktop_core::error::ErrorCode;
    use std::thread::sleep;
    use std::time::Duration;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL,
        MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP,
        MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK,
        MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };

    const WHEEL_DELTA: i32 = 120;

    pub(crate) fn mouse_event(event: MouseEvent) -> Result<(), AdapterError> {
        match event.kind {
            MouseEventKind::Move => send_move(&event.point),
            MouseEventKind::Down => send_button_down(&event.point, &event.button),
            MouseEventKind::Up => send_button_up(&event.point, &event.button),
            MouseEventKind::Click { count } => send_click(&event.point, event.button, count),
        }
    }

    pub(crate) fn send_button_down(
        point: &Point,
        button: &MouseButton,
    ) -> Result<(), AdapterError> {
        let (dx, dy) = normalize(point);
        let (down, _up) = button_flags(button);
        let abs = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        dispatch(&[
            mouse_input(dx, dy, MOUSEEVENTF_MOVE | abs),
            mouse_input(dx, dy, down | abs),
        ])
    }

    pub(crate) fn send_button_up(point: &Point, button: &MouseButton) -> Result<(), AdapterError> {
        let (dx, dy) = normalize(point);
        let (_down, up) = button_flags(button);
        let abs = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
        dispatch(&[
            mouse_input(dx, dy, MOUSEEVENTF_MOVE | abs),
            mouse_input(dx, dy, up | abs),
        ])
    }

    pub(crate) fn send_wheel(
        point: &Point,
        direction: &Direction,
        amount: u32,
    ) -> Result<(), AdapterError> {
        send_move(point)?;
        let delta = (amount.max(1) as i32) * WHEEL_DELTA;
        let (flags, data) = match direction {
            Direction::Down => (MOUSEEVENTF_WHEEL, -delta),
            Direction::Up => (MOUSEEVENTF_WHEEL, delta),
            Direction::Right => (MOUSEEVENTF_HWHEEL, delta),
            Direction::Left => (MOUSEEVENTF_HWHEEL, -delta),
        };
        dispatch(&[mouse_input_data(0, 0, data as u32, flags)])
    }

    pub(crate) fn synthesize_drag(params: DragParams) -> Result<(), AdapterError> {
        let duration_ms = params.duration_ms.unwrap_or(300);
        let steps = (duration_ms / 16).max(4) as usize;
        let step_delay = Duration::from_millis((duration_ms / steps as u64).max(1));

        send_button_down(&params.from, &MouseButton::Left)?;
        sleep(Duration::from_millis(200));

        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let x = params.from.x + (params.to.x - params.from.x) * t;
            let y = params.from.y + (params.to.y - params.from.y) * t;
            send_move(&Point { x, y })?;
            sleep(step_delay);
        }

        sleep(Duration::from_millis(500));
        send_button_up(&params.to, &MouseButton::Left)
    }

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
        mouse_input_data(dx, dy, 0, flags)
    }

    fn mouse_input_data(dx: i32, dy: i32, mouse_data: u32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: mouse_data,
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
pub(crate) use imp::{mouse_event, send_click, send_move, send_wheel, synthesize_drag};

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

#[cfg(not(target_os = "windows"))]
pub(crate) fn mouse_event(_event: MouseEvent) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("mouse_event"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn send_wheel(
    _point: &Point,
    _direction: &Direction,
    _amount: u32,
) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("scroll"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn synthesize_drag(_params: DragParams) -> Result<(), AdapterError> {
    Err(AdapterError::not_supported("drag"))
}

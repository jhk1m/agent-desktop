#![allow(dead_code)]

/// Formats a window handle value into the cross-platform window id scheme
/// (`"w-{hwnd}"`). The value is the raw `HWND` reinterpreted as `isize`.
pub(crate) fn window_id_from_hwnd_value(hwnd: isize) -> String {
    format!("w-{hwnd}")
}

/// Parses a `"w-{hwnd}"` window id back into its handle value. Returns `None`
/// for ids that do not carry a valid integer handle.
pub(crate) fn hwnd_value_from_window_id(id: &str) -> Option<isize> {
    id.strip_prefix("w-")?.parse().ok()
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

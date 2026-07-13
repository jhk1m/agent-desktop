use agent_desktop_core::{
    action::{ActionResult, KeyCombo},
    error::AdapterError,
};

pub(crate) fn press_for_app_impl(
    app_name: &str,
    combo: &KeyCombo,
) -> Result<ActionResult, AdapterError> {
    #[cfg(target_os = "windows")]
    {
        imp::press_for_app(app_name, combo)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (app_name, combo);
        Err(AdapterError::not_supported("press_for_app"))
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use agent_desktop_core::{
        action::{ActionResult, KeyCombo},
        adapter::WindowFilter,
        error::{AdapterError, ErrorCode},
        node::WindowInfo,
    };

    /// Brings the target application's first foreground-able window to the
    /// foreground (best-effort, like the `focus-window` command), lets it settle,
    /// then synthesizes the key combo. Windows can only target apps that own a
    /// visible window; a windowless process yields `APP_NOT_FOUND`.
    pub(crate) fn press_for_app(
        app_name: &str,
        combo: &KeyCombo,
    ) -> Result<ActionResult, AdapterError> {
        tracing::debug!("system: press_for_app app={app_name:?} key={:?}", combo.key);
        let win = first_window_for_app(app_name)?;
        let _ = crate::system::app_ops::focus_window_impl(&win);
        std::thread::sleep(std::time::Duration::from_millis(50));
        crate::input::keyboard::press_combo(combo)?;
        Ok(ActionResult::new("press_key"))
    }

    fn first_window_for_app(app_name: &str) -> Result<WindowInfo, AdapterError> {
        let filter = WindowFilter {
            focused_only: false,
            app: Some(app_name.to_string()),
        };
        crate::system::window_list::list_windows_impl(&filter)?
            .into_iter()
            .next()
            .ok_or_else(|| {
                AdapterError::new(
                    ErrorCode::AppNotFound,
                    format!("App '{app_name}' not found"),
                )
                .with_suggestion(
                    "Verify the app is running with a visible window. Use 'list-apps' to see running applications.",
                )
            })
    }
}

use agent_desktop_core::{PermissionReport, adapter::PlatformAdapter};

pub struct WindowsAdapter;

impl WindowsAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WindowsAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformAdapter for WindowsAdapter {
    fn permission_report(&self) -> PermissionReport {
        crate::system::permissions::report()
    }

    fn request_permissions(&self) -> PermissionReport {
        crate::system::permissions::request_report()
    }

    fn unknown_accessibility_means_unsupported(&self) -> bool {
        false
    }
}

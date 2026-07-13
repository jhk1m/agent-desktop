use agent_desktop_core::{PermissionReport, PermissionState};

/// Windows exposes the UI Automation tree to any process in the same session
/// without a per-app privacy toggle, so accessibility is always granted and
/// the macOS-specific screen-recording / automation prompts are not required.
pub fn report() -> PermissionReport {
    PermissionReport {
        accessibility: PermissionState::Granted,
        screen_recording: PermissionState::NotRequired,
        automation: PermissionState::NotRequired,
    }
}

pub fn request_report() -> PermissionReport {
    report()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_grants_accessibility_and_skips_the_rest() {
        let report = report();
        assert!(matches!(report.accessibility, PermissionState::Granted));
        assert!(matches!(
            report.screen_recording,
            PermissionState::NotRequired
        ));
        assert!(matches!(report.automation, PermissionState::NotRequired));
    }

    #[test]
    fn request_matches_report() {
        assert!(matches!(
            request_report().accessibility,
            PermissionState::Granted
        ));
    }
}

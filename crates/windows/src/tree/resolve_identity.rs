#![allow(dead_code)]

use agent_desktop_core::refs::RefEntry;

pub(crate) fn has_meaningful_identity(entry: &RefEntry) -> bool {
    meaningful_text(entry.name.as_deref()).is_some()
        || meaningful_text(entry.value.as_deref()).is_some()
        || meaningful_text(entry.description.as_deref()).is_some()
}

pub(crate) fn identity_matches(
    entry: &RefEntry,
    actual_name: Option<&str>,
    actual_value: Option<&str>,
    actual_description: Option<&str>,
) -> bool {
    let expected_name = meaningful_text(entry.name.as_deref());
    let expected_value = meaningful_text(entry.value.as_deref());
    let expected_description = meaningful_text(entry.description.as_deref());
    let actual_name = meaningful_text(actual_name);
    let actual_value = meaningful_text(actual_value);
    let actual_description = meaningful_text(actual_description);

    if let Some(expected) = expected_name {
        return match_primary_identity(expected, actual_name, actual_value);
    }
    if let Some(expected) = expected_value {
        return match_primary_identity(expected, actual_value, actual_name);
    }
    if let Some(expected) = expected_description {
        return match_primary_identity(expected, actual_description, actual_name);
    }

    actual_name.is_none() && actual_value.is_none() && actual_description.is_none()
}

fn match_primary_identity(
    expected: &str,
    actual_primary: Option<&str>,
    actual_fallback: Option<&str>,
) -> bool {
    match actual_primary {
        Some(actual) => actual == expected,
        None => actual_fallback == Some(expected),
    }
}

fn meaningful_text(value: Option<&str>) -> Option<&str> {
    value.filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_desktop_core::adapter::SnapshotSurface;

    fn entry() -> RefEntry {
        RefEntry {
            pid: 1,
            role: "button".into(),
            name: None,
            value: None,
            description: None,
            states: vec![],
            bounds: None,
            bounds_hash: None,
            available_actions: vec![],
            source_app: None,
            source_window_id: None,
            source_window_title: None,
            source_surface: SnapshotSurface::Window,
            root_ref: None,
            path_is_absolute: false,
            path: Default::default(),
        }
    }

    #[test]
    fn empty_identity_matches_missing_or_empty_text() {
        let mut entry = entry();
        entry.role = "menubutton".into();
        entry.name = Some(String::new());

        assert!(!has_meaningful_identity(&entry));
        assert!(identity_matches(&entry, None, None, None));
        assert!(identity_matches(&entry, Some(""), None, None));
        assert!(identity_matches(&entry, None, Some(""), None));
        assert!(!identity_matches(&entry, Some("Insert Shape"), None, None));
    }

    #[test]
    fn description_identity_matches_blank_title_controls() {
        let mut entry = entry();
        entry.description = Some("Insert Text Box".into());

        assert!(has_meaningful_identity(&entry));
        assert!(identity_matches(
            &entry,
            Some(""),
            None,
            Some("Insert Text Box")
        ));
        assert!(identity_matches(
            &entry,
            Some("Insert Text Box"),
            None,
            None
        ));
        assert!(!identity_matches(&entry, Some(""), None, None));
        assert!(!identity_matches(
            &entry,
            Some(""),
            None,
            Some("Insert Shape")
        ));
    }

    #[test]
    fn name_identity_cannot_be_rescued_by_matching_description() {
        let mut entry = entry();
        entry.name = Some("Primary".into());
        entry.description = Some("Generic".into());

        assert!(identity_matches(&entry, Some("Primary"), None, None));
        assert!(identity_matches(&entry, None, Some("Primary"), None));
        assert!(!identity_matches(
            &entry,
            Some("Other"),
            None,
            Some("Primary")
        ));
        assert!(!identity_matches(&entry, Some("Generic"), None, None));
    }

    #[test]
    fn value_identity_cannot_be_rescued_when_value_mismatches() {
        let mut entry = entry();
        entry.value = Some("On".into());

        assert!(identity_matches(&entry, None, Some("On"), None));
        assert!(identity_matches(&entry, Some("On"), None, None));
        assert!(!identity_matches(&entry, Some("On"), Some("Off"), None));
    }
}

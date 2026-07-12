#![allow(dead_code)]

/// Maps a UI Automation `ControlType` id (50000-50040) to the canonical
/// cross-platform role vocabulary. Ids outside the known range map to
/// `"unknown"`, matching the macOS adapter's fallback.
pub fn control_type_to_role(id: i32) -> &'static str {
    match id {
        50000 => "button",
        50001 => "group",
        50002 => "checkbox",
        50003 => "combobox",
        50004 => "textfield",
        50005 => "link",
        50006 => "image",
        50007 => "cell",
        50008 => "list",
        50009 => "menu",
        50010 => "menu",
        50011 => "menuitem",
        50012 => "progressbar",
        50013 => "radiobutton",
        50014 => "scrollarea",
        50015 => "slider",
        50016 => "incrementor",
        50017 => "group",
        50018 => "tab",
        50019 => "tab",
        50020 => "statictext",
        50021 => "toolbar",
        50022 => "group",
        50023 => "outline",
        50024 => "treeitem",
        50025 => "group",
        50026 => "group",
        50027 => "handle",
        50028 => "table",
        50029 => "cell",
        50030 => "document",
        50031 => "menubutton",
        50032 => "window",
        50033 => "group",
        50034 => "group",
        50035 => "cell",
        50036 => "table",
        50037 => "group",
        50038 => "splitter",
        50039 => "group",
        50040 => "toolbar",
        _ => "unknown",
    }
}

/// Promotes a plain `button` to `checkbox` when the element exposes the
/// UIA Toggle pattern. Toggle buttons are structurally buttons but carry a
/// checked/unchecked state, so they belong with the toggleable roles.
pub fn promote_toggle_button(role: &'static str, supports_toggle: bool) -> &'static str {
    if role == "button" && supports_toggle {
        "checkbox"
    } else {
        role
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_desktop_core::roles::{INTERACTIVE_ROLES, is_interactive_role};

    #[test]
    fn table_spot_checks() {
        assert_eq!(control_type_to_role(50000), "button");
        assert_eq!(control_type_to_role(50002), "checkbox");
        assert_eq!(control_type_to_role(50004), "textfield");
        assert_eq!(control_type_to_role(50011), "menuitem");
        assert_eq!(control_type_to_role(50015), "slider");
        assert_eq!(control_type_to_role(50024), "treeitem");
        assert_eq!(control_type_to_role(50031), "menubutton");
        assert_eq!(control_type_to_role(50040), "toolbar");
    }

    #[test]
    fn unknown_ids_map_to_unknown() {
        assert_eq!(control_type_to_role(0), "unknown");
        assert_eq!(control_type_to_role(49999), "unknown");
        assert_eq!(control_type_to_role(50041), "unknown");
        assert_eq!(control_type_to_role(i32::MAX), "unknown");
    }

    #[test]
    fn every_emitted_interactive_role_is_a_core_role() {
        for id in 50000..=50040 {
            let role = control_type_to_role(id);
            if is_interactive_role(role) {
                assert!(
                    INTERACTIVE_ROLES.contains(&role),
                    "id {id} emitted interactive role {role} missing from core vocabulary"
                );
            }
        }
    }

    #[test]
    fn known_interactive_control_types_map_into_core_vocabulary() {
        let expected = [
            (50000, "button"),
            (50002, "checkbox"),
            (50003, "combobox"),
            (50004, "textfield"),
            (50005, "link"),
            (50007, "cell"),
            (50011, "menuitem"),
            (50013, "radiobutton"),
            (50015, "slider"),
            (50016, "incrementor"),
            (50018, "tab"),
            (50024, "treeitem"),
            (50031, "menubutton"),
        ];
        for (id, role) in expected {
            assert_eq!(control_type_to_role(id), role, "id {id}");
            assert!(INTERACTIVE_ROLES.contains(&role), "role {role}");
        }
    }

    #[test]
    fn toggle_button_promotes_only_buttons() {
        assert_eq!(promote_toggle_button("button", true), "checkbox");
        assert_eq!(promote_toggle_button("button", false), "button");
        assert_eq!(promote_toggle_button("menuitem", true), "menuitem");
        assert!(INTERACTIVE_ROLES.contains(&promote_toggle_button("button", true)));
    }
}

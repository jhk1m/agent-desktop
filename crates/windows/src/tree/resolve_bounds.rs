#![allow(dead_code)]

use agent_desktop_core::{node::Rect, refs::RefEntry};

/// Returns true when the candidate's bounds match the ref entry's recorded
/// `bounds_hash`. A ref entry without a hash matches unconditionally.
pub(crate) fn bounds_match(actual: Option<&Rect>, entry: &RefEntry) -> bool {
    match entry.bounds_hash {
        Some(expected) => actual.map(|b| b.bounds_hash()) == Some(expected),
        None => true,
    }
}

/// Returns true when a subtree can be skipped because the candidate's bounds
/// do not overlap the target's recorded bounds. Only prunes below the root and
/// only when both a target rect and hash are known.
pub(crate) fn should_prune_by_bounds(actual: Option<&Rect>, entry: &RefEntry, depth: u8) -> bool {
    if depth == 0 || entry.bounds.is_none() || entry.bounds_hash.is_none() {
        return false;
    }
    let Some(candidate) = actual else {
        return false;
    };
    let Some(target) = entry.bounds.as_ref() else {
        return false;
    };
    !rects_overlap(candidate, target)
}

fn rects_overlap(candidate: &Rect, target: &Rect) -> bool {
    let candidate_right = candidate.x + candidate.width;
    let candidate_bottom = candidate.y + candidate.height;
    let target_right = target.x + target.width;
    let target_bottom = target.y + target.height;
    candidate.x <= target_right
        && candidate_right >= target.x
        && candidate.y <= target_bottom
        && candidate_bottom >= target.y
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_desktop_core::adapter::SnapshotSurface;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    fn entry_with(bounds: Option<Rect>, hash: Option<u64>) -> RefEntry {
        RefEntry {
            pid: 1,
            role: "button".into(),
            name: None,
            value: None,
            description: None,
            states: vec![],
            bounds,
            bounds_hash: hash,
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
    fn bounds_match_uses_hash() {
        let target = rect(10.0, 20.0, 30.0, 40.0);
        let entry = entry_with(Some(target), Some(target.bounds_hash()));
        assert!(bounds_match(Some(&target), &entry));
        assert!(!bounds_match(Some(&rect(0.0, 0.0, 1.0, 1.0)), &entry));
        assert!(!bounds_match(None, &entry));
    }

    #[test]
    fn bounds_match_without_hash_always_matches() {
        let entry = entry_with(None, None);
        assert!(bounds_match(None, &entry));
        assert!(bounds_match(Some(&rect(1.0, 2.0, 3.0, 4.0)), &entry));
    }

    #[test]
    fn prune_only_below_root_with_full_target() {
        let target = rect(100.0, 100.0, 50.0, 50.0);
        let entry = entry_with(Some(target), Some(target.bounds_hash()));

        assert!(!should_prune_by_bounds(
            Some(&rect(0.0, 0.0, 10.0, 10.0)),
            &entry,
            0
        ));
        assert!(should_prune_by_bounds(
            Some(&rect(0.0, 0.0, 10.0, 10.0)),
            &entry,
            3
        ));
        assert!(!should_prune_by_bounds(
            Some(&rect(120.0, 120.0, 10.0, 10.0)),
            &entry,
            3
        ));
        assert!(!should_prune_by_bounds(None, &entry, 3));
    }

    #[test]
    fn prune_disabled_without_target_bounds() {
        let entry = entry_with(None, Some(42));
        assert!(!should_prune_by_bounds(
            Some(&rect(0.0, 0.0, 1.0, 1.0)),
            &entry,
            5
        ));
    }
}

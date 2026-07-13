mod builder;
mod capabilities;
pub(crate) mod element;
mod live;
mod resolve;
mod resolve_bounds;
mod resolve_identity;
pub mod roles;
mod surfaces;

pub(crate) use builder::build_subtree_from_handle;
pub(crate) use live::{element_bounds, live_state, live_value};
pub(crate) use resolve::resolve_element_impl;
pub(crate) use surfaces::{build_window_tree, list_surfaces_for_pid};
#[cfg(target_os = "windows")]
pub(crate) use surfaces::is_menu_open;

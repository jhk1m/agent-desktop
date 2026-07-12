mod builder;
mod capabilities;
mod element;
mod resolve_bounds;
mod resolve_identity;
pub mod roles;
mod surfaces;

#[allow(unused_imports)]
pub(crate) use builder::build_subtree_from_handle;
#[allow(unused_imports)]
pub(crate) use surfaces::{build_window_tree, is_menu_open, list_surfaces_for_pid};

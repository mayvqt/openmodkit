//! Game definitions and mod management logic shared by every front end.

mod archive;
mod game;
mod layout;
pub mod links;
mod merged_arc;
#[cfg(target_os = "linux")]
pub mod overlay;
pub mod plan;
#[cfg(target_os = "linux")]
mod proton;
pub mod steam;
pub mod store;
#[cfg(windows)]
pub mod usvfs;
#[cfg(any(target_os = "linux", windows))]
mod view;

pub use game::{Engine, GameDef, GameDefError, bundled_games};

//! Game definitions and mod management logic shared by every front end.

mod game;

pub use game::{Engine, GameDef, GameDefError, bundled_games};

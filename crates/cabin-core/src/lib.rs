//! The cabin itself: its model, edits, measurements, building rules and 3D shapes.
//! No user interface here, so the app (and later the MCP server) share one tested core.

pub mod command;
pub mod geometry;
pub mod guide;
pub mod measure;
pub mod model;
pub mod rules;
pub mod store;
pub mod text;
pub mod walk;

pub use command::{Command, History};
pub use model::*;
pub use text::Lang;

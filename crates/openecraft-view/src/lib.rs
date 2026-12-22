//! Read-only views of a project, shared by the editor (its navigator) and the web page
//! of the project server: the pages by section or grouped by structure, the devices
//! grouped by structure with the places they are shown on, the icons of the page
//! kinds; and the views stored as definitions, evaluated to rows and trees ([`rows`],
//! [`tree()`], [`shipped()`]). No UI: the editor draws the views with egui, the project
//! server sends them to its web page as JSON ([`ProjectView`]).

mod messages;
mod project;
mod shipped;
mod tree;

pub use messages::*;
pub use project::*;
pub use shipped::shipped;
pub use tree::*;

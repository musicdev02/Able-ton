//! Shell UI for Able-ton.

pub mod geometry;
pub mod shell;
pub mod shortcuts;

pub use geometry::{layout, DetailPage, Regions, Screen};
pub use shell::Shell;
pub use shortcuts::Action;

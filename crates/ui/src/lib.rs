//! Shell UI for Able-ton.

pub mod a11y;
pub mod geometry;
pub mod shell;
pub mod shortcuts;

pub use a11y::{tree as a11y_tree, Node as A11yNode, Role as A11yRole};
pub use geometry::{layout, layout_with_mixer, DetailPage, Regions, Screen};
pub use shell::{open_set, FocusArea, Shell, TextEntry, TextPurpose};
pub use shortcuts::Action;

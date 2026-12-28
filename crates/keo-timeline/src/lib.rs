//! The project model and every editing operation.
//!
//! A [`Project`] is plain data describing how source media is arranged. All edits - from the
//! interface, templates or AI - go through [`EditCommand`], which validates before it changes anything.
pub mod command;
pub mod graphics;
pub mod model;
pub mod ops;
pub mod time;

pub use command::*;
pub use model::*;

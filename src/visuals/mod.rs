//! The lichen colony: simulation without rendering.
//!
//! The colony advances its own state and exposes grey levels. `ui` decides how
//! a terminal draws them, and the browser decides how a canvas does. This
//! module knows nothing about ratatui, crossterm or the DOM.

pub mod lichen;
pub mod pacer;

pub use lichen::Lichen;

//! The browser, terminal and SSH frontends share one [`App`] and one renderer.

pub mod app;
pub mod content;
pub mod frontends;
pub mod text;
pub mod ui;
pub mod visuals;

pub use app::{App, View};
pub use content::Document;

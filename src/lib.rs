//! PJmind – ein schneller, nativer Mindmap-Editor in Rust.

pub mod app;
pub mod engine;
pub mod export;
pub mod import;
pub mod layout;
pub mod mcp;
pub mod mm;
pub mod model;
pub mod templates;
pub mod theme;

pub use app::PjMind;

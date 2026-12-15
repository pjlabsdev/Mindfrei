//! PJmind – ein schneller, nativer Mindmap-Editor in Rust.

pub mod app;
pub mod engine;
pub mod export;
pub mod fonts;
pub mod import;
pub mod layout;
pub mod mcp;
pub mod mm;
pub mod office;
pub mod page;
pub mod model;
pub mod templates;
pub mod theme;
#[cfg(not(target_arch = "wasm32"))]
pub mod update;

pub use app::PjMind;

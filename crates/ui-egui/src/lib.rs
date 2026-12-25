//! Mindfrei-Oberfläche mit egui: Menüband nach GridCraft, Zeichenfläche, Gliederung, Gantt, Präsentation.

// Kernmodule unter ihren gewohnten Namen, damit `crate::model` usw. hier weiter gelten
pub use mindfrei_core::{crypt, engine, export, fonts, formula, import, layout, media, mm, model, more, office, page, plan, route, router, templates, theme};

pub mod app;
mod devlog;
#[cfg(not(target_arch = "wasm32"))]
pub mod app_icon;
pub mod i18n;
#[cfg(not(target_arch = "wasm32"))]
mod launch;
#[cfg(not(target_arch = "wasm32"))]
pub mod printer;
#[cfg(not(target_arch = "wasm32"))]
pub mod ui_font;
#[cfg(not(target_arch = "wasm32"))]
pub mod update;

pub use app::Mindfrei;
#[cfg(not(target_arch = "wasm32"))]
pub use app::register_renderer;
#[cfg(not(target_arch = "wasm32"))]
pub use app::install_crash_log;
#[cfg(not(target_arch = "wasm32"))]
pub use app::{handed_over, listen_for_files, window, Windows};
#[cfg(not(target_arch = "wasm32"))]
pub use launch::run;

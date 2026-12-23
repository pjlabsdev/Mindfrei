//! Aussehen nach Betriebssystem: macOS, Windows 11, GNOME (libadwaita) und KDE (Breeze).
//! Dialoge, Fortschrittsbalken, Kästchen, Optionsfelder, Regler, Ladesymbol, Menüs und
//! Hinweise fragen hier, wie sie sich zeichnen. Für Bildschirmfotos und Tests mit
//! `MINDFREI_DIALOGS=mac|win|gnome|kde` umschaltbar.

use egui::CornerRadius;

mod controls;
mod dropdown;
mod gate;
mod menus;
mod pane;
mod size_box;
mod spin;
mod spinner;
mod tips;
pub use controls::*;
pub use dropdown::*;
pub use gate::*;
pub use menus::*;
pub use pane::*;
pub use size_box::*;
pub use spin::*;
pub use spinner::*;
pub use tips::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Mac,
    Windows,
    Gnome,
    Kde,
}

impl Look {
    pub fn system() -> Self {
        match std::env::var("MINDFREI_DIALOGS").as_deref() {
            Ok("mac") => return Look::Mac,
            Ok("win") => return Look::Windows,
            Ok("gnome") | Ok("linux") => return Look::Gnome,
            Ok("kde") => return Look::Kde,
            _ => {}
        }
        if cfg!(target_os = "macos") {
            Look::Mac
        } else if cfg!(windows) {
            Look::Windows
        } else if std::env::var("XDG_CURRENT_DESKTOP").map(|d| d.to_ascii_uppercase().contains("KDE")).unwrap_or(false) {
            Look::Kde
        } else {
            Look::Gnome
        }
    }

    /// Abbrechen links von OK (macOS, GNOME); sonst OK links von Abbrechen (Windows, KDE)
    pub fn cancel_first(self) -> bool {
        matches!(self, Look::Mac | Look::Gnome)
    }

    /// Rundung der Dialogfenster
    pub fn dialog_radius(self) -> u8 {
        match self {
            Look::Mac => 14,
            Look::Windows => 8,
            Look::Gnome => 14,
            Look::Kde => 6,
        }
    }

    /// Rundung von Schaltflächen bei Höhe `h`
    pub fn button_radius(self, h: f32) -> CornerRadius {
        CornerRadius::same(match self {
            Look::Mac => (h / 2.0) as u8,
            Look::Windows => 4,
            Look::Gnome => 6,
            Look::Kde => 3,
        })
    }

    /// Rundung von Eingabefeldern und Aufklappfeldern
    pub fn field_radius(self) -> u8 {
        match self {
            Look::Mac => 5,
            Look::Windows => 4,
            Look::Gnome => 6,
            Look::Kde => 3,
        }
    }

    /// Rundung von Menüs und Hinweisen
    pub fn menu_radius(self) -> u8 {
        match self {
            Look::Mac => 6,
            Look::Windows => 8,
            Look::Gnome => 12,
            Look::Kde => 5,
        }
    }
}

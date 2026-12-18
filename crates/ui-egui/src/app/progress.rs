//! Fortschrittsbalken im Aussehen des Systems, wie ihn die Programme dort selbst zeigen:
//! macOS ein dünner runder Balken, Windows 11 die feine Linie mit dickerem Balken darüber,
//! GNOME ein runder 8-px-Balken, KDE ein flacher runder Balken; immer in der Akzentfarbe
//! (siehe accent.rs). Ist die Größe unbekannt, läuft
//! ein Abschnitt hin und her. Darunter steht wie im Dateimanager des Systems
//! „12,3 MB von 45,6 MB“.

use super::ribbon::Tok;
use egui::{pos2, vec2, Color32, CornerRadius, Rect, Sense, Stroke, Ui};

/// Aussehen nach System.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Mac,
    Windows,
    Gnome,
    Kde,
}

impl Look {
    /// Für Bildschirmfotos und Tests mit `MINDFREI_DIALOGS=mac|win|gnome|kde` umschaltbar.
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

    /// Höhe des Balkens, Höhe der Spur (Windows: Linie), Rundung
    fn metrics(self) -> (f32, f32, f32) {
        match self {
            Look::Mac => (6.0, 6.0, 3.0),
            Look::Windows => (3.0, 1.0, 1.5),
            Look::Gnome => (8.0, 8.0, 4.0),
            Look::Kde => (6.0, 6.0, 3.0),
        }
    }

    /// Farbe der Spur (unausgefüllter Teil)
    fn track(self, dark: bool) -> Color32 {
        let c = |l: [u8; 4], d: [u8; 4]| {
            let v = if dark { d } else { l };
            Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3])
        };
        match self {
            Look::Mac => c([0, 0, 0, 26], [255, 255, 255, 31]),
            // ControlStrongStrokeColorDefault
            Look::Windows => c([0, 0, 0, 114], [255, 255, 255, 139]),
            // alpha(currentColor, .15)
            Look::Gnome => c([0, 0, 6, 38], [255, 255, 255, 38]),
            Look::Kde => c([0, 0, 0, 36], [255, 255, 255, 36]),
        }
    }
}

/// Größe in MB mit einer Nachkommastelle, Komma außer im Englischen
pub fn megabytes(bytes: u64) -> String {
    let s = format!("{:.1}", bytes as f64 / 1_000_000.0);
    if crate::i18n::current().code == "en" {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Zeichnet den Balken über die volle Breite. `fraction` = None: Größe unbekannt.
pub fn bar(ui: &mut Ui, fraction: Option<f32>, look: Look) {
    let k = Tok::palette(ui.visuals().dark_mode);
    let (h, track_h, r) = look.metrics();
    let w = ui.available_width().max(60.0);
    // etwas Luft über und unter dem Balken, damit er nicht am Text klebt
    let (rect, _) = ui.allocate_exact_size(vec2(w, h + 6.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mid = rect.center().y;
    let p = ui.painter();
    let track = Rect::from_min_max(pos2(rect.left(), mid - track_h / 2.0), pos2(rect.right(), mid + track_h / 2.0));
    p.rect_filled(track, CornerRadius::same(track_h.min(r * 2.0) as u8 / 2), look.track(k.dark));
    // Akzentfarbe wie überall: aus dem System oder Datei › Optionen (siehe accent.rs)
    let fill = k.accent;
    let full = Rect::from_min_max(pos2(rect.left(), mid - h / 2.0), pos2(rect.right(), mid + h / 2.0));
    let seg = match fraction {
        Some(f) => {
            // weich nachziehen wie die Systembalken
            let f = ui.ctx().animate_value_with_time(egui::Id::unique("pj_progress"), f.clamp(0.0, 1.0), 0.25);
            if f <= 0.0 {
                return;
            }
            Rect::from_min_max(full.min, pos2(full.left() + (full.width() * f).max(h), full.bottom()))
        }
        None => {
            // unbestimmt: ein Drittel der Breite läuft durch
            let t = ui.input(|i| i.time) as f32;
            let len = full.width() * 0.33;
            let x = ((t * 0.7).fract() * (full.width() + len)) - len;
            ui.ctx().request_repaint();
            Rect::from_min_max(pos2(full.left() + x.max(0.0), full.top()), pos2((full.left() + x + len).min(full.right()), full.bottom()))
        }
    };
    if seg.width() > 0.0 {
        p.rect(seg, CornerRadius::same(r as u8), fill, Stroke::NONE, egui::StrokeKind::Inside);
    }
}

/// Balken mit Beschriftung „12,3 MB von 45,6 MB“ darunter (wie im Dateimanager).
pub fn download(ui: &mut Ui, done: u64, total: u64) {
    let look = Look::system();
    let fraction = (total > 0).then(|| done as f32 / total as f32);
    bar(ui, fraction, look);
    let text = if total > 0 {
        crate::i18n::trf("{} MB von {} MB", &[&megabytes(done), &megabytes(total)])
    } else {
        crate::i18n::trf("{} MB", &[&megabytes(done)])
    };
    let k = Tok::palette(ui.visuals().dark_mode);
    let small = egui::RichText::new(text).size(11.0).color(k.dim);
    if look == Look::Windows {
        // Windows: Prozent rechts neben der Größe
        ui.horizontal(|ui| {
            ui.label(small);
            if let Some(f) = fraction {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(format!("{} %", (f * 100.0).round() as u32)).size(11.0).color(k.dim));
                });
            }
        });
    } else {
        ui.label(small);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn megabytes_rounds() {
        assert!(megabytes(12_345_678).starts_with("12"));
        assert_eq!(megabytes(0).len(), 3);
    }

    #[test]
    fn every_look_has_a_visible_bar() {
        for look in [Look::Mac, Look::Windows, Look::Gnome, Look::Kde] {
            let (h, track, r) = look.metrics();
            assert!(h >= 3.0 && track > 0.0 && track <= h && r * 2.0 <= h);
            assert!(look.track(false).a() > 0 && look.track(true).a() > 0);
        }
    }
}

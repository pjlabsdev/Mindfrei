//! Ampel-Knöpfe von macOS mittig in die eigene Titelleiste setzen.
//!
//! Das System setzt sie auf die Mitte seiner eigenen, niedrigeren Leiste (28 pt, seit macOS 26 32 pt).
//! Word setzt sie wie hier auf die Höhe der Symbolleiste.

use super::MAC_TITLE_BAR;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::NSPoint;

/// Mitte des ersten Knopfs vom linken Rand, wie in Word
const FIRST_X: f64 = 19.0;

/// In jedem Bild aufgerufen: Das System ordnet die Knöpfe bei neuer Größe, neuem Titel und nach dem
/// Vollbild neu an. Bewegt wird nur, was nicht schon richtig sitzt.
pub fn center(ctx: &egui::Context) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let middle = f64::from(MAC_TITLE_BAR * ctx.zoom_factor()) / 2.0;
    for window in NSApplication::sharedApplication(mtm).windows() {
        let mask = window.styleMask();
        // nur das eigene Fenster, nicht die Dateifenster des Systems; im Vollbild gibt es keine Leiste
        if mask.contains(NSWindowStyleMask::FullSizeContentView) && !mask.contains(NSWindowStyleMask::FullScreen) && window.titlebarAppearsTransparent() {
            place(&window, middle);
        }
    }
}

fn place(window: &NSWindow, middle: f64) {
    let kinds = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton];
    let mut shift = None;
    for button in kinds.into_iter().filter_map(|k| window.standardWindowButton(k)) {
        // SAFETY: gelesen wird nur, solange der Knopf im Fenster hängt (Hauptthread, kein Umbau dazwischen)
        let Some(bar) = (unsafe { button.superview() }) else { continue };
        let f = button.frame();
        // alle drei um denselben Weg, damit der Abstand des Systems bleibt
        let dx = *shift.get_or_insert((FIRST_X - f.origin.x - f.size.width / 2.0).max(0.0));
        let y = if bar.isFlipped() { middle } else { bar.bounds().size.height - middle } - f.size.height / 2.0;
        if dx > 0.5 || (f.origin.y - y).abs() > 0.5 {
            button.setFrameOrigin(NSPoint::new(f.origin.x + dx, y));
        }
    }
}

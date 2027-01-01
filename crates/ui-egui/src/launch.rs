//! Fenster öffnen, auch ohne Grafiktreiber.
//!
//! Mindfrei zeichnet mit OpenGL. Unter Windows bringt aber erst der Grafiktreiber ein brauchbares
//! OpenGL mit: In virtuellen Maschinen und über Remotedesktop gibt es oft nur Version 1.1. Dort
//! zeichnet Mindfrei mit Direct3D 12; ohne Grafikkarte rechnet das der Prozessor (WARP, Teil von
//! Windows). Zusätzliche Dateien sind dafür nicht nötig. Klappt beides nicht, sagt es Mindfrei,
//! statt sich ohne ein Wort zu beenden.

use crate::Windows;

/// `MINDFREI_GRAFIK=direct3d` überspringt OpenGL (zum Ausprobieren und bei fehlerhaften Treibern).
#[cfg(windows)]
const VARIABLE: &str = "MINDFREI_GRAFIK";

/// Startet die Oberfläche und kehrt zurück, wenn das Fenster zu ist.
pub fn run(mut options: eframe::NativeOptions) -> eframe::Result {
    crate::app::settings_file::guard(&options);
    options.renderer = eframe::Renderer::Glow;
    #[cfg(windows)]
    let result = with_fallback(options);
    #[cfg(not(windows))]
    let result = open(options);
    if let Err(e) = &result {
        report(&e.to_string());
    }
    result
}

fn open(options: eframe::NativeOptions) -> eframe::Result {
    eframe::run_native("Mindfrei", options, Box::new(|cc| Ok(Box::new(Windows::new(cc)))))
}

#[cfg(windows)]
fn with_fallback(options: eframe::NativeOptions) -> eframe::Result {
    if std::env::var(VARIABLE).is_ok_and(|v| v.eq_ignore_ascii_case("direct3d")) {
        return open(direct3d(options));
    }
    match open(options.clone()) {
        // Diese Fehler kommen vor dem Anlegen der Oberfläche: Es ist noch nichts geladen
        Err(first @ (eframe::Error::OpenGL(_) | eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..))) => {
            open(direct3d(options)).inspect_err(|_| eprintln!("OpenGL: {first}"))
        }
        result => result,
    }
}

#[cfg(windows)]
fn direct3d(mut options: eframe::NativeOptions) -> eframe::NativeOptions {
    options.renderer = eframe::Renderer::Wgpu;
    options
}

/// Meldung ohne eigene Oberfläche, denn die gibt es in diesem Fall nicht.
#[cfg(windows)]
fn report(error: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    // Die Einstellungen sind noch nicht gelesen: Sprache des Systems
    crate::i18n::set(None);
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let text = wide(&crate::i18n::trf("Mindfrei kann kein Fenster öffnen. Aktualisiere den Grafiktreiber und starte Mindfrei neu.\n\nMeldung: {}", &[&error]));
    let title = wide("Mindfrei");
    // SAFETY: beide Texte enden mit 0 und leben bis zum Ende des Aufrufs
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
}

#[cfg(not(windows))]
fn report(error: &str) {
    eprintln!("Mindfrei: {error}");
}

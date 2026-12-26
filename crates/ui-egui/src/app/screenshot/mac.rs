//! Bildschirmfoto unter macOS: `screencapture -i` wie Umschalt+⌘+4, mit Fadenkreuz und Fensterwahl.

use super::Taken;

pub(super) fn take() -> Taken {
    let file = std::env::temp_dir().join(format!("mindfrei-foto-{}.png", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let done = std::process::Command::new("/usr/sbin/screencapture").args(["-i", "-o", "-x"]).arg(&file).status();
    if let Err(e) = done {
        return Err(format!("Bildschirmfoto fehlgeschlagen: {e}"));
    }
    // mit Esc abgebrochen: Es gibt keine Datei
    if !file.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&file).map_err(|e| format!("Bildschirmfoto fehlgeschlagen: {e}"));
    let _ = std::fs::remove_file(&file);
    bytes.map(Some)
}

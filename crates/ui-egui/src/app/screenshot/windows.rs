//! Bildschirmfoto unter Windows: Das Snipping Tool lässt einen Ausschnitt wählen und legt ihn in die
//! Zwischenablage. Wann es fertig ist, zeigt der Wechsel des vorderen Fensters.

use super::Taken;
use std::os::windows::process::CommandExt as _;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const NO_WINDOW: u32 = 0x0800_0000;
/// So lange wartet Mindfrei auf das Werkzeug und danach auf den Ausschnitt
const COME: Duration = Duration::from_secs(6);
const CHOOSE: Duration = Duration::from_secs(120);

fn front() -> usize {
    // SAFETY: fragt nur ab
    unsafe { GetForegroundWindow() as usize }
}

fn clips() -> u32 {
    // SAFETY: fragt nur ab
    unsafe { GetClipboardSequenceNumber() }
}

pub(super) fn take() -> Taken {
    let (before, count) = (front(), clips());
    std::process::Command::new("explorer.exe").arg("ms-screenclip:").creation_flags(NO_WINDOW).spawn().map_err(|e| format!("Bildschirmfoto fehlgeschlagen: {e}"))?;
    let start = Instant::now();
    let mut tool = None;
    loop {
        std::thread::sleep(Duration::from_millis(80));
        if clips() != count {
            // das Bild steht kurz nach dem ersten Zeichen vollständig bereit
            std::thread::sleep(Duration::from_millis(200));
            return read();
        }
        match tool {
            None if front() != before && front() != 0 => tool = Some(front()),
            None if start.elapsed() > COME => return Err("Das Snipping Tool ist auf diesem Rechner nicht verfügbar".into()),
            // wieder weg, ohne dass etwas in der Zwischenablage liegt: abgebrochen
            Some(t) if front() != t => {
                std::thread::sleep(Duration::from_millis(1200));
                return if clips() != count { read() } else { Ok(None) };
            }
            _ if start.elapsed() > CHOOSE => return Ok(None),
            _ => {}
        }
    }
}

fn read() -> Taken {
    let fail = |e: String| format!("Bildschirmfoto fehlgeschlagen: {e}");
    let img = arboard::Clipboard::new().and_then(|mut c| c.get_image());
    // etwas anderes ist in die Zwischenablage gekommen
    let Ok(img) = img else { return Ok(None) };
    let (w, h) = (img.width as u32, img.height as u32);
    let img = image::RgbaImage::from_raw(w, h, img.bytes.into_owned()).ok_or_else(|| fail("Bild nicht lesbar".into()))?;
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).map_err(|e| fail(e.to_string()))?;
    Ok(Some(png.into_inner()))
}

//! Programm-Icon passend zum System: hell oder dunkel, beim Umschalten des Systems sofort.
//! Die Hell/Dunkel-Einstellung der Oberfläche in Mindfrei ändert das Icon bewusst nicht.
//!
//! Linux: Fenster-Icon über `ViewportCommand::Icon`.
//! Windows: Titelleiste und Taskleiste bekommen je die passende Größe aus der `.ico` (`mod win`).
//! macOS: Dock-Icon über `NSApplication.applicationIconImage` (winit setzt dort kein Fenster-Icon).
//! Das Icon im Finder und im Dock vor dem Start bleibt das helle aus der `.icns`.

#[cfg(target_os = "macos")]
const LIGHT: &[u8] = include_bytes!("../../../assets/app-icon/mindfrei-macos-512.png");
#[cfg(target_os = "macos")]
const DARK: &[u8] = include_bytes!("../../../assets/app-icon/mindfrei-dark-macos-512.png");
#[cfg(windows)]
const LIGHT: &[u8] = include_bytes!("../../../assets/app-icon/mindfrei.ico");
#[cfg(windows)]
const DARK: &[u8] = include_bytes!("../../../assets/app-icon/mindfrei-dark.ico");
#[cfg(not(any(target_os = "macos", windows)))]
const LIGHT: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/dev.pjlabs.mindfrei.png");
#[cfg(not(any(target_os = "macos", windows)))]
const DARK: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/dev.pjlabs.mindfrei-dark.png");

/// Ist das System dunkel? Unbekannt (manche Linux-Desktops) gilt als hell.
/// Mindfrei setzt kein Fenster-Theme, deshalb meldet egui hier das Erscheinungsbild des Systems.
pub fn system_dark(ctx: &egui::Context) -> bool {
    // unter Linux weiß egui es nicht
    ctx.system_theme().map(|t| t == egui::Theme::Dark).or(crate::app::system_says_dark()).unwrap_or(false)
}

/// PNG-Daten des Icons für das helle bzw. dunkle System.
pub fn png(dark: bool) -> &'static [u8] {
    let data = if dark { DARK } else { LIGHT };
    // eframe verkleinert das Start-Icon selbst; aus 64 Pixeln bleibt es dabei am klarsten
    #[cfg(windows)]
    let data = ico_png(data, 64).unwrap_or_default();
    data
}

/// PNG aus einer `.ico`: die kleinste Größe ab `want` Pixeln, sonst die größte vorhandene.
#[cfg(any(windows, test))]
fn ico_png(ico: &[u8], want: u32) -> Option<&[u8]> {
    let count = u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?) as usize;
    let size = |e: &[u8; 16]| if e[0] == 0 { 256 } else { u32::from(e[0]) };
    let entries = ico.get(6..6 + 16 * count)?.as_chunks::<16>().0;
    let e = entries.iter().min_by_key(|e| (size(e) < want, size(e).abs_diff(want)))?;
    let len = u32::from_le_bytes(e[8..12].try_into().ok()?) as usize;
    let start = u32::from_le_bytes(e[12..16].try_into().ok()?) as usize;
    ico.get(start..start.checked_add(len)?)
}

/// Setzt das Programm-Icon (hell oder dunkel). `false`: Das Fenster ist noch nicht so weit, später nochmal.
pub fn set(ctx: &egui::Context, dark: bool) -> bool {
    #[cfg(windows)]
    {
        let _ = ctx;
        win::set_window_icons(if dark { DARK } else { LIGHT })
    }
    #[cfg(not(windows))]
    {
        let Ok(icon) = eframe::icon_data::from_png_bytes(png(dark)) else { return true };
        #[cfg(target_os = "macos")]
        {
            let _ = ctx;
            mac::set_dock_icon(&icon);
        }
        #[cfg(not(target_os = "macos"))]
        ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
        true
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SendMessageW,
        WM_SETICON,
    };

    /// Icon in genau `size` Pixeln, aus der nächstgrößeren Zeichnung der `.ico`.
    pub fn create(ico: &[u8], size: i32) -> Option<HICON> {
        let png = super::ico_png(ico, u32::try_from(size).ok()?)?;
        let len = u32::try_from(png.len()).ok()?;
        // SAFETY: Zeiger und Länge gehören zu `png`; Windows liest nur und kopiert die Daten.
        let icon = unsafe { CreateIconFromResourceEx(png.as_ptr(), len, 1, 0x0003_0000, size, size, LR_DEFAULTCOLOR) };
        (!icon.is_null()).then_some(icon)
    }

    /// winit setzt nur das kleine Icon und lässt Windows ein großes Bild grob verkleinern. Die
    /// Taskleiste nimmt das große, deshalb hier beide in der Größe, die der Bildschirm verlangt.
    /// Die Taskleiste zeigt 24 Pixel (bei 100 %), nicht die 32 aus `SM_CXICON`; sonst verkleinert sie selbst.
    pub fn set_window_icons(ico: &[u8]) -> bool {
        // SAFETY: Abfragen ohne Zeiger. Das Fenster gehört zu diesem Thread und lebt während des Aufrufs.
        let (window, small, big) = unsafe {
            let window = GetActiveWindow();
            if window.is_null() {
                return false;
            }
            let dpi = GetDpiForWindow(window);
            (window, GetSystemMetricsForDpi(SM_CXSMICON, dpi), GetSystemMetricsForDpi(SM_CXICON, dpi) * 3 / 4)
        };
        for (kind, size) in [(ICON_BIG, big), (ICON_SMALL, small)] {
            if let Some(icon) = create(ico, size) {
                // SAFETY: gültiges Fenster und Icon. Das Icon bleibt am Leben, weil das Fenster es
                // weiter benutzt; das sind wenige KB je Umschalten von hell auf dunkel.
                unsafe { SendMessageW(window, WM_SETICON, kind as usize, icon as isize) };
            }
        }
        true
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac {
    use objc2::AnyThread as _;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage};
    use objc2_foundation::NSSize;

    /// Wie eframe (`app_icon.rs`): aus Rohdaten statt PNG, damit macOS keine fremde libpng lädt.
    pub fn set_dock_icon(icon: &egui::IconData) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let (w, h) = (icon.width as isize, icon.height as isize);
        if w <= 0 || h <= 0 || icon.rgba.len() != (w * h * 4) as usize {
            return;
        }
        let mut rgba = icon.rgba.clone();
        let mut planes = [rgba.as_mut_ptr()];
        // SAFETY: `planes` zeigt auf w*h*4 Bytes RGBA; NSBitmapImageRep kopiert die Daten nicht,
        // deshalb wird das Bild unten über addRepresentation an NSImage gebunden und `rgba`
        // bleibt bis nach setApplicationIconImage (das das Bild rendert und hält) am Leben.
        unsafe {
            let Some(rep) = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                planes.as_mut_ptr(),
                w,
                h,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                w * 4,
                32,
            ) else {
                return;
            };
            let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(w as f64, h as f64));
            image.addRepresentation(&rep);
            NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image));
        }
        // Die Pixel müssen leben, solange das Bild sie braucht: einmal je Umschalten, also klein.
        std::mem::forget(rgba);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICOS: [&[u8]; 2] = [
        include_bytes!("../../../assets/app-icon/mindfrei.ico"),
        include_bytes!("../../../assets/app-icon/mindfrei-dark.ico"),
    ];

    /// Jede Größe, die Windows bei 100 bis 400 % verlangt, liegt als eigene Zeichnung vor.
    #[test]
    fn ico_has_every_windows_size() {
        for ico in ICOS {
            for want in [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256] {
                let icon = eframe::icon_data::from_png_bytes(ico_png(ico, want).unwrap()).unwrap();
                assert_eq!((icon.width, icon.height), (want, want));
            }
            let width = |want| eframe::icon_data::from_png_bytes(ico_png(ico, want).unwrap()).unwrap().width;
            assert_eq!((width(33), width(500)), (36, 256));
        }
        assert!(ico_png(&[], 16).is_none());
        assert!(ico_png(&ICOS[0][..40], 16).is_none());
    }

    #[test]
    fn start_icon_decodes() {
        for dark in [false, true] {
            assert!(eframe::icon_data::from_png_bytes(png(dark)).is_ok());
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_accepts_the_icons() {
        for ico in ICOS {
            for size in [16, 24, 32, 44, 64, 256] {
                assert!(win::create(ico, size).is_some(), "{size}");
            }
        }
    }
}

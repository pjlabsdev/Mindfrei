//! Programm-Icon passend zum System: hell oder dunkel, beim Umschalten des Systems sofort.
//! Die Hell/Dunkel-Einstellung der Oberfläche in Mindfrei ändert das Icon bewusst nicht.
//!
//! Windows und Linux: Fenster- und Taskleisten-Icon über `ViewportCommand::Icon`.
//! macOS: Dock-Icon über `NSApplication.applicationIconImage` (winit setzt dort kein Fenster-Icon).
//! Das Icon im Finder und im Dock vor dem Start bleibt das helle aus der `.icns`.

#[cfg(target_os = "macos")]
const LIGHT: &[u8] = include_bytes!("../../../assets/app-icon/mindfrei-macos-512.png");
#[cfg(target_os = "macos")]
const DARK: &[u8] = include_bytes!("../../../assets/app-icon/mindfrei-dark-macos-512.png");
#[cfg(not(target_os = "macos"))]
const LIGHT: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/dev.pjlabs.mindfrei.png");
#[cfg(not(target_os = "macos"))]
const DARK: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/dev.pjlabs.mindfrei-dark.png");

/// Ist das System dunkel? Unbekannt (manche Linux-Desktops) gilt als hell.
/// Mindfrei setzt kein Fenster-Theme, deshalb meldet egui hier das Erscheinungsbild des Systems.
pub fn system_dark(ctx: &egui::Context) -> bool {
    ctx.system_theme() == Some(egui::Theme::Dark)
}

/// PNG-Daten des Icons für das helle bzw. dunkle System.
pub fn png(dark: bool) -> &'static [u8] {
    if dark {
        DARK
    } else {
        LIGHT
    }
}

/// Setzt das Programm-Icon (hell oder dunkel).
pub fn set(ctx: &egui::Context, dark: bool) {
    let Ok(icon) = eframe::icon_data::from_png_bytes(png(dark)) else { return };
    #[cfg(target_os = "macos")]
    {
        let _ = ctx;
        mac::set_dock_icon(&icon);
    }
    #[cfg(not(target_os = "macos"))]
    ctx.send_viewport_cmd(egui::ViewportCommand::Icon(Some(std::sync::Arc::new(icon))));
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

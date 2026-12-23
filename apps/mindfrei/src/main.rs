#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // Absturzbericht in den Datenordner, Hinweis beim nächsten Start
    mindfrei_ui_egui::install_crash_log();
    // Wie GridCraft: eigene Titelleiste. macOS zeichnet die Ampel-Knöpfe in die Leiste,
    // Windows und Linux bekommen ein Fenster ohne Systemrahmen mit eigenen Knöpfen.
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Mindfrei")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([760.0, 500.0]);
    // App-Icon (Fenster, Taskleiste, Dock) – auf macOS die Kachel auf Apples Raster
    let png: &[u8] = if cfg!(target_os = "macos") {
        include_bytes!("../../../assets/app-icon/mindfrei-macos-512.png")
    } else {
        include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/dev.pjlabs.mindfrei.png")
    };
    if let Ok(icon) = eframe::icon_data::from_png_bytes(png) {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }
    if cfg!(target_os = "macos") {
        viewport = viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false);
    } else {
        viewport = viewport.with_decorations(false);
    }
    // Portable Fassung: auch die Einstellungen bleiben neben dem Programm
    let persistence_path = mindfrei_core::portable::data_dir().map(|d| d.join("app.ron"));
    let options = eframe::NativeOptions { viewport, persistence_path, ..Default::default() };
    eframe::run_native("Mindfrei", options, Box::new(|cc| Ok(Box::new(mindfrei_ui_egui::Mindfrei::new(cc)))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().expect("kein Fenster").document().expect("kein Dokument");
        let canvas = document
            .get_element_by_id("mindfrei_canvas")
            .expect("Canvas fehlt")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("kein Canvas");
        let _ = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(mindfrei_ui_egui::Mindfrei::new(cc)))))
            .await;
    });
}

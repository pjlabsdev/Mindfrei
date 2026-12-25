#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // Absturzbericht in den Datenordner, Hinweis beim nächsten Start
    mindfrei_ui_egui::install_crash_log();
    // Doppelklick auf eine Mindmap, während Mindfrei schon läuft (Windows, Linux)
    if mindfrei_ui_egui::handed_over() {
        return Ok(());
    }
    // Doppelklick auf eine Mindmap im Finder
    mindfrei_ui_egui::listen_for_files();
    // Portable Fassung: auch die Einstellungen bleiben neben dem Programm
    let persistence_path = mindfrei_core::portable::data_dir().map(|d| d.join("app.ron"));
    let options = eframe::NativeOptions { viewport: mindfrei_ui_egui::window(), persistence_path, ..Default::default() };
    eframe::run_native("Mindfrei", options, Box::new(|cc| Ok(Box::new(mindfrei_ui_egui::Windows::new(cc)))))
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

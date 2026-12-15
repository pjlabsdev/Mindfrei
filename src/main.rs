#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PJmind")
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native("PJmind", options, Box::new(|cc| Ok(Box::new(pjmind::PjMind::new(cc)))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;
    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window().expect("kein Fenster").document().expect("kein Dokument");
        let canvas = document
            .get_element_by_id("pjmind_canvas")
            .expect("Canvas fehlt")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("kein Canvas");
        let _ = eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(pjmind::PjMind::new(cc)))))
            .await;
    });
}

//! Kopierte Themen als verschachtelte Liste (HTML) neben dem Text: Textverarbeitungen nehmen die Liste,
//! alle anderen Programme den Text. egui selbst kennt nur Text.

/// Legt Text und, wenn es geht, die Liste in die Zwischenablage des Systems; `true`, wenn egui dafür
/// nicht gebraucht wurde.
pub(super) fn copy(ctx: &egui::Context, text: &str, html: Option<&str>) -> bool {
    #[cfg(test)]
    LAST.with(|l| *l.borrow_mut() = html.map(String::from));
    #[cfg(all(not(test), not(target_arch = "wasm32")))]
    if let Some(html) = html {
        match put(text, html) {
            Ok(()) => return true,
            Err(e) => log::info!("Zwischenablage ohne Liste, nur Text: {e}"),
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = html;
    ctx.copy_text(text.to_string());
    false
}

#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn put(text: &str, html: &str) -> Result<(), String> {
    use std::cell::RefCell;
    thread_local! {
        // unter Linux gehört der Inhalt dem Programm: Er bleibt nur, solange es die Zwischenablage offen hält
        static BOARD: RefCell<Option<arboard::Clipboard>> = const { RefCell::new(None) };
    }
    if cfg!(target_os = "linux") && crate::app::windows::on_wayland() {
        return Err("Wayland".into());
    }
    BOARD.with_borrow_mut(|b| {
        if b.is_none() {
            *b = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        let Some(board) = b.as_mut() else { return Err("nicht geöffnet".into()) };
        let done = board.set().html(html, Some(text)).map_err(|e| e.to_string());
        if done.is_err() {
            *b = None;
        }
        done
    })
}

#[cfg(test)]
thread_local! {
    static LAST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Liste der letzten Kopie; Tests lassen die Zwischenablage des Systems in Ruhe.
#[cfg(test)]
pub(in crate::app) fn last_html() -> Option<String> {
    LAST.with(|l| l.borrow().clone())
}

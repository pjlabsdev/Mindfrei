//! Mitteilungen über das System (Mitteilungszentrale auf macOS, Infobereich unter Windows,
//! Benachrichtigungsdienst unter Linux), z. B. für fällige Erinnerungen. Läuft im Hintergrund,
//! damit ein langsamer Dienst die Oberfläche nicht aufhält; schlägt es fehl, bleibt es beim
//! Hinweis in der App.

/// Zeigt eine Mitteilung des Systems.
pub fn send(title: String, body: String) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if std::env::var_os("MINDFREI_NO_NOTIFY").is_some() || cfg!(test) {
            return;
        }
        std::thread::spawn(move || {
            #[cfg(target_os = "macos")]
            {
                // unter dem Namen und Symbol der App, wenn sie als .app läuft
                static APP: std::sync::Once = std::sync::Once::new();
                APP.call_once(|| {
                    let _ = notify_rust::set_application("dev.pjlabs.mindfrei");
                });
            }
            crate::devlog::check("Mitteilung des Systems", notify_rust::Notification::new().summary(&title).body(&body).appname("Mindfrei").show());
        });
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (title, body);
}

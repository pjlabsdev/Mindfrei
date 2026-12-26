//! Was eine Handlung außerhalb der Mindmap bewirkt: Zwischenablage, Browser, das Programmfenster.
//! egui sammelt solche Aufträge und führt sie nach dem Bild aus.

use super::*;
use egui::{OutputCommand, ViewportCommand};

/// Kopie, die an egui vorbei in die Zwischenablage ging.
pub(in crate::app) fn note_copied(app: &Mindfrei, text: &str) {
    devlog::add(Level::Info, Kind::Effect, trf("Text in der Zwischenablage: {}", &[&app.written(text)]));
}

impl Mindfrei {
    /// Schreibt die Aufträge dieses Bilds ins Protokoll.
    pub(super) fn dev_orders(&self, ctx: &egui::Context) {
        let mut out: Vec<String> = Vec::new();
        ctx.output(|o| {
            for c in &o.commands {
                match c {
                    OutputCommand::CopyText(t) => out.push(trf("Text in der Zwischenablage: {}", &[&self.written(t)])),
                    OutputCommand::CopyImage(i) => out.push(trf("Bild in der Zwischenablage: {}×{}", &[&i.width(), &i.height()])),
                    OutputCommand::OpenUrl(u) => out.push(trf("Im Browser geöffnet: {}", &[&if u.url.contains("pjlabs") { u.url.clone() } else { self.written(&u.url) }])),
                    OutputCommand::TextSelectionSettled(_) => {}
                }
            }
        });
        ctx.viewport(|v| {
            for c in &v.commands {
                out.push(tr(match c {
                    ViewportCommand::Close => "Programmfenster schließen",
                    ViewportCommand::CancelClose => "Programmfenster bleibt offen",
                    ViewportCommand::Minimized(true) => "Programmfenster minimieren",
                    ViewportCommand::Maximized(true) => "Programmfenster maximieren",
                    ViewportCommand::Maximized(false) => "Programmfenster verkleinern",
                    ViewportCommand::Fullscreen(true) => "Vollbild ein",
                    ViewportCommand::Fullscreen(false) => "Vollbild aus",
                    ViewportCommand::StartDrag => "Programmfenster verschieben",
                    ViewportCommand::BeginResize(_) => "Größe des Programmfensters ändern",
                    ViewportCommand::RequestPaste => "Zwischenablage angefordert",
                    _ => continue,
                }).into());
            }
        });
        for t in out {
            devlog::add(Level::Info, Kind::Effect, t);
        }
    }

    /// Text eines Benutzers: ohne Erlaubnis nur seine Länge.
    fn written(&self, t: &str) -> String {
        if self.beh.dev.content { t.to_string() } else { devlog::hidden(t) }
    }
}

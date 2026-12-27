//! Tempo im Protokoll: langsame Bilder mit Einzelheiten und einmal je Minute ein Überblick mit
//! Größe der Mindmap und Speicherverbrauch.

use super::*;
use std::time::Duration;

/// ab dieser Dauer steht ein Bild als langsam im Protokoll
const SLOW: Duration = Duration::from_millis(250);
/// Ruckelt es eine Weile, stehen Zustand und Größe der Mindmap nicht bei jedem Bild (Sekunden).
const DETAILS: f64 = 10.0;

impl Mindfrei {
    pub(super) fn dev_times(&mut self, ctx: &egui::Context, took: Duration, times: &devlog::Times, asked: bool) {
        if let Some(a) = &mut self.dev.act {
            a.times.join(times);
        }
        if took > SLOW && !asked {
            devlog::add_time(Level::Warn, format!("{}: {}", trf("Langsam: Ein Bild hat {} gedauert", &[&devlog::ms(took)]), times.parts(false)));
            let now = ctx.input(|i| i.time);
            if self.dev.slow_at.is_none_or(|t| now - t >= DETAILS) {
                self.dev.slow_at = Some(now);
                devlog::add_time(Level::Warn, format!("{} · {}", state::describe(self, ctx), self.weight()));
            }
        }
        if let Some(t) = self.dev.minute.add(times) {
            self.add_overview(t);
        }
    }

    /// Beim Beenden: der Überblick über die angefangene Minute.
    pub(super) fn close_devlog_times(&mut self) {
        if let Some(t) = self.dev.minute.finish() {
            self.add_overview(t);
        }
    }

    fn add_overview(&self, times: String) {
        devlog::add_time(Level::Debug, format!("{times} · {}", self.weight()));
    }

    /// Größe der Mindmap samt den anderen Seiten und belegter Speicher.
    fn weight(&self) -> String {
        let m = &self.s.map;
        let maps = || std::iter::once(m).chain(m.pages.iter().map(|p| &p.map));
        let nodes = || maps().flat_map(|m| m.nodes.iter()).filter(|n| n.alive);
        let (mut pictures, mut bytes) = (0, 0);
        for p in nodes().filter_map(|n| n.image.as_ref()) {
            (pictures, bytes) = (pictures + 1, bytes + p.len() as u64);
        }
        let mut out = vec![format!("{}: {}", tr("Punkte"), nodes().count()), format!("{}: {}", tr("Beziehungen"), maps().map(|m| m.arrows.len()).sum::<usize>()), format!("{}: {}", tr("Seiten"), m.page_count())];
        if pictures > 0 {
            out.push(format!("{}: {pictures} ({})", tr("Bilder"), devlog::mb(bytes)));
        }
        out.push(format!("{}: {}", tr("Schritte für Rückgängig"), self.s.undo.len()));
        out.push(format!("{}: {}", tr("Arbeitsspeicher"), devlog::memory().map_or("–".into(), devlog::mb)));
        out.join(" · ")
    }
}

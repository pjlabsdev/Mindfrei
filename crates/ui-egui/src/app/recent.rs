//! Zuletzt geöffnete Mindmaps: merken, anzeigen und öffnen. Die Liste steht auf den Seiten Start
//! und Öffnen, auf Wunsch in der Symbolleiste und auf dem Mac im Menü Ablage. Unter
//! Einstellungen › Anzeige lässt sie sich ausschalten. Favoriten wählt man selbst mit dem Stern;
//! sie bleiben, auch wenn die Liste geleert oder ausgeschaltet wird.

use super::*;

#[cfg(not(target_arch = "wasm32"))]
pub(super) mod there;
#[cfg(not(target_arch = "wasm32"))]
pub(super) mod previews;

impl Mindfrei {
    /// Datei oben in die Liste setzen; ausgeschaltet merkt sich Mindfrei nichts.
    pub(super) fn remember(&mut self, path: &std::path::Path) {
        if !self.beh.recent_on {
            return;
        }
        // beim Start im Terminal kommt der Pfad oft relativ zum damaligen Ordner
        let s = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().to_string();
        self.recent.retain(|r| r != &s);
        #[cfg(not(target_arch = "wasm32"))]
        self.recent_times.insert(s.clone(), chrono::Utc::now().timestamp());
        self.recent.insert(0, s);
        self.recent.truncate(self.beh.recent_max);
        self.prune_recent_times();
    }

    /// Zeitpunkte nur für Dateien behalten, die noch in einer der beiden Listen stehen.
    fn prune_recent_times(&mut self) {
        let (files, favorites) = (&self.recent, &self.favorites);
        self.recent_times.retain(|p, _| files.contains(p) || favorites.contains(p));
    }

    pub(super) fn is_favorite(&self, path: &str) -> bool {
        self.favorites.iter().any(|p| p == path)
    }

    /// Stern neben einer Datei: neue Favoriten stehen oben, die Datei selbst bleibt, wie sie ist.
    pub(super) fn toggle_favorite(&mut self, path: &str) {
        if self.is_favorite(path) {
            self.favorites.retain(|p| p != path);
            self.prune_recent_times();
        } else {
            self.favorites.insert(0, path.to_string());
        }
    }

    /// Einen Eintrag aus der Liste nehmen; die Datei bleibt.
    pub(super) fn forget_recent(&mut self, path: &str) {
        self.recent.retain(|r| r != path);
        self.prune_recent_times();
    }

    pub(super) fn clear_recent(&mut self) {
        self.recent.clear();
        self.returning = Default::default();
        self.prune_recent_times();
    }

    /// „Liste leeren“: Die Einträge kommen nicht wieder, deshalb wie in Word erst fragen.
    pub(super) fn ask_clear_recent(&mut self) {
        self.clearing = !self.recent.is_empty();
    }

    /// Fenster zu den zuletzt geöffneten Mindmaps.
    pub(super) fn recent_windows(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        self.missing_window(ctx);
        if !self.clearing {
            return;
        }
        let r = Dialog::new(crate::i18n::tr("Liste leeren")).id("liste_leeren").width(380.0).button("Liste leeren", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Möchten Sie alle Einträge aus der Liste entfernen?")));
            ui.add_space(2.0);
            dialog::hint(ui, crate::i18n::tr("Die Dateien selbst und Ihre Favoriten bleiben erhalten."));
        });
        if r.is("Liste leeren") {
            self.clear_recent();
        }
        self.clearing = !(r.cancel || r.pressed.is_some());
    }

    /// Dateien, die gezeigt werden dürfen: neueste zuerst, leer bei ausgeschalteter Liste.
    pub(super) fn recent_files(&self) -> &[String] {
        if self.beh.recent_on { &self.recent } else { &[] }
    }

    /// Eintrag `i` aus einem Menü öffnen, mit Rückfrage bei ungespeicherten Änderungen.
    pub(super) fn open_recent(&mut self, i: usize) {
        if let Some(p) = self.recent_files().get(i).cloned() {
            #[cfg(not(target_arch = "wasm32"))]
            if !std::path::Path::new(&p).exists() {
                self.missing = Some(p);
                return;
            }
            self.backstage = None;
            self.request(Pending::OpenPath(p));
        }
    }

    /// Fenster wie in Word, wenn es eine Datei der Liste nicht mehr gibt; auf Wunsch verschwindet ihr
    /// Eintrag.
    fn missing_window(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        let Some(path) = self.missing.clone() else { return };
        let r = Dialog::new(crate::i18n::tr("Datei nicht gefunden")).width(420.0).button("Aus Liste entfernen", Role::Plain).button("OK", Role::Default).show(ctx, |ui| {
            ui.label(crate::app::dialog::lead(ui, &path));
            ui.add_space(4.0);
            ui.label(crate::i18n::tr("Die Datei wurde verschoben, umbenannt oder gelöscht."));
        });
        if r.is("Aus Liste entfernen") {
            self.favorites.retain(|p| p != &path);
            self.forget_recent(&path);
        }
        if r.cancel || r.pressed.is_some() {
            self.missing = None;
        }
    }

    /// Inhalt des Aufklappmenüs in der Symbolleiste.
    pub(super) fn recent_menu(&mut self, ui: &mut egui::Ui) {
        syslook::menu_head(ui, crate::i18n::tr("Zuletzt geöffnete Mindmaps"));
        let names = labels(self.recent_files());
        if names.is_empty() {
            ui.weak(crate::i18n::tr("Noch keine Dateien geöffnet."));
            return;
        }
        let mut open = None;
        egui::ScrollArea::vertical().max_height(420.0).follow(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                if ui.button(name).tip(&self.recent[i]).clicked() {
                    open = Some(i);
                }
            }
        });
        ui.separator();
        if ui.button(crate::i18n::tr("Liste leeren")).clicked() {
            self.ask_clear_recent();
        }
        if let Some(i) = open {
            self.open_recent(i);
        }
    }
}

/// „Heute, 22:34“, „Gestern, 9:05“ oder das Datum in der Schreibweise der Sprache.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn opened_at(secs: i64, now: chrono::NaiveDateTime) -> String {
    use chrono::TimeZone as _;
    let Some(t) = chrono::Local.timestamp_opt(secs, 0).single().map(|t| t.naive_local()) else { return String::new() };
    let time = t.format("%H:%M").to_string();
    match (now.date() - t.date()).num_days() {
        0 => crate::i18n::trf("Heute, {}", &[&time]),
        1 => crate::i18n::trf("Gestern, {}", &[&time]),
        _ => crate::i18n::date(&t.format("%Y-%m-%d").to_string()),
    }
}

/// Überschrift, unter der eine Datei in der Liste steht, wie in Word.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn day_group(secs: Option<i64>, now: chrono::NaiveDateTime) -> &'static str {
    use chrono::{Datelike as _, TimeZone as _};
    let Some(day) = secs.and_then(|s| chrono::Local.timestamp_opt(s, 0).single()).map(|t| t.date_naive()) else { return "Älter" };
    match (now.date() - day).num_days() {
        ..=0 => "Heute",
        1 => "Gestern",
        _ if now.date().iso_week() == day.iso_week() => "Diese Woche",
        _ => "Älter",
    }
}

/// Dateien, in deren Name oder Ordner jedes Wort von `find` vorkommt. Der Mac schreibt Umlaute in
/// Namen manchmal als zwei Zeichen, das zählt gleich.
pub(super) fn matching(files: Vec<String>, find: &str) -> Vec<String> {
    let words: Vec<String> = mindfrei_core::model::composed(find).split_whitespace().map(str::to_lowercase).collect();
    let fits = |f: &String| {
        let f = mindfrei_core::model::composed(f).to_lowercase();
        words.iter().all(|w| f.contains(w))
    };
    files.into_iter().filter(fits).collect()
}

/// Dateinamen für Menüs; gleiche Namen bekommen ihren Ordner dazu.
pub(super) fn labels(files: &[String]) -> Vec<String> {
    let name = |p: &str| std::path::Path::new(p).file_name().map_or_else(|| p.to_string(), |n| mindfrei_core::model::composed(&n.to_string_lossy()).into_owned());
    let names: Vec<String> = files.iter().map(|p| name(p)).collect();
    files
        .iter()
        .zip(&names)
        .map(|(p, n)| {
            let dir = std::path::Path::new(p).parent().map(|d| d.display().to_string()).unwrap_or_default();
            if names.iter().filter(|o| *o == n).count() > 1 && !dir.is_empty() { format!("{n} – {dir}") } else { n.clone() }
        })
        .collect()
}

#[cfg(test)]
mod tests;

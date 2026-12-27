//! Dateifenster und Rückfragen des Systems an einer Stelle. In Tests öffnet sich nichts: die
//! Anfrage wird samt Parametern aufgezeichnet und mit einer vorgegebenen Antwort beantwortet
//! (Standard: Abbruch). So laufen die Klicktests auch ohne Bildschirm und Hauptthread.

use std::path::PathBuf;

/// Art des angefragten Fensters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum Kind {
    PickFile,
    PickFiles,
    PickFolder,
    SaveFile,
    Confirm,
    /// mit dem zugeordneten Programm öffnen (siehe `outside`)
    Open,
    /// im Dateimanager zeigen
    Folder,
    /// als Anhang ins E-Mail-Programm
    Mail,
}

/// Eine aufgezeichnete Anfrage (nur in Tests gelesen).
#[derive(Clone, Debug, Default)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Request {
    pub kind: Option<Kind>,
    pub title: String,
    pub file_name: String,
    pub folder: Option<PathBuf>,
    pub filters: Vec<String>,
}

#[cfg(test)]
thread_local! {
    static LOG: std::cell::RefCell<Vec<Request>> = const { std::cell::RefCell::new(Vec::new()) };
    static PATHS: std::cell::RefCell<Option<Vec<PathBuf>>> = const { std::cell::RefCell::new(None) };
    static YES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Test: bisher angefragte Fenster abholen.
#[cfg(test)]
pub(crate) fn take_requests() -> Vec<Request> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// Test: Antwort der nächsten Dateifenster (`None` = Abbruch) und Rückfragen.
#[cfg(test)]
pub(crate) fn answer(paths: Option<Vec<PathBuf>>, yes: bool) {
    PATHS.with(|p| *p.borrow_mut() = paths);
    YES.with(|y| y.set(yes));
}

thread_local! {
    /// in diesem Bild war ein Fenster des Systems offen
    static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// War seit der letzten Frage ein Dateifenster oder eine Rückfrage des Systems offen?
pub(crate) fn take_asked() -> bool {
    ASKED.replace(false)
}

/// Solange ein Fenster des Systems offen ist, wartet Mindfrei und ist nicht eingefroren.
#[cfg(not(test))]
fn wait<R>(show: impl FnOnce() -> R) -> R {
    crate::devlog::busy(false);
    let answer = show();
    crate::devlog::busy(true);
    answer
}

/// Schreibt ins Protokoll, was im Fenster gewählt wurde.
fn note(what: &str, answer: Option<String>) {
    use crate::devlog::{add, Kind, Level};
    use crate::i18n::tr;
    ASKED.set(true);
    add(Level::Info, Kind::Window, format!("{}: {}", tr(what), answer.unwrap_or_else(|| tr("abgebrochen").into())));
}

/// Wie `rfd::FileDialog`, aber im Test ohne Fenster.
pub(crate) struct FileDlg {
    req: Request,
    /// alle Endungen der Dateitypen im Fenster
    ext: Vec<String>,
    #[cfg(not(test))]
    inner: rfd::FileDialog,
}

impl FileDlg {
    pub(crate) fn new() -> Self {
        FileDlg {
            req: Request::default(),
            ext: Vec::new(),
            #[cfg(not(test))]
            inner: rfd::FileDialog::new(),
        }
    }

    pub(crate) fn add_filter(mut self, name: impl Into<String>, ext: &[impl ToString]) -> Self {
        let name = name.into();
        let ext: Vec<String> = ext.iter().map(ToString::to_string).collect();
        self.req.filters.push(format!("{name}: {}", ext.join(",")));
        self.ext.extend(ext.iter().cloned());
        #[cfg(not(test))]
        {
            self.inner = self.inner.add_filter(name, &ext);
        }
        self
    }

    pub(crate) fn set_file_name(mut self, name: impl Into<String>) -> Self {
        self.req.file_name = name.into();
        #[cfg(not(test))]
        {
            self.inner = self.inner.set_file_name(self.req.file_name.clone());
        }
        self
    }

    /// Ordner, in dem das Fenster beginnt; gibt es ihn nicht, entscheidet das System.
    pub(crate) fn set_directory(mut self, dir: Option<PathBuf>) -> Self {
        self.req.folder = dir.filter(|d| d.is_dir());
        #[cfg(not(test))]
        if let Some(d) = &self.req.folder {
            self.inner = self.inner.set_directory(d);
        }
        self
    }

    pub(crate) fn set_title(mut self, title: impl Into<String>) -> Self {
        self.req.title = title.into();
        #[cfg(not(test))]
        {
            self.inner = self.inner.set_title(self.req.title.clone());
        }
        self
    }

    #[cfg(test)]
    fn ask(mut self, kind: Kind) -> Option<Vec<PathBuf>> {
        self.req.kind = Some(kind);
        LOG.with(|l| l.borrow_mut().push(self.req));
        PATHS.with(|p| p.borrow().clone())
    }

    pub(crate) fn pick_file(self) -> Option<PathBuf> {
        #[cfg(test)]
        let r = self.ask(Kind::PickFile).and_then(|v| v.into_iter().next());
        #[cfg(not(test))]
        let r = wait(|| self.inner.pick_file());
        note("Datei öffnen", r.as_ref().map(|p| p.display().to_string()));
        r
    }

    pub(crate) fn pick_files(self) -> Option<Vec<PathBuf>> {
        #[cfg(test)]
        let r = self.ask(Kind::PickFiles);
        #[cfg(not(test))]
        let r = wait(|| self.inner.pick_files());
        note("Dateien öffnen", r.as_ref().map(|v| v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")));
        r
    }

    pub(crate) fn pick_folder(self) -> Option<PathBuf> {
        #[cfg(test)]
        let r = self.ask(Kind::PickFolder).and_then(|v| v.into_iter().next());
        #[cfg(not(test))]
        let r = wait(|| self.inner.pick_folder());
        note("Ordner wählen", r.as_ref().map(|p| p.display().to_string()));
        r
    }

    /// Die gewählte Datei hat immer eine Endung aus dem Fenster; dass sie eine vorhandene ersetzt,
    /// ist bestätigt.
    pub(crate) fn save_file(self) -> Option<PathBuf> {
        let ext = self.ext.clone();
        let usual = std::path::Path::new(&self.req.file_name).extension().map(|e| e.to_string_lossy().into_owned());
        #[cfg(test)]
        let chosen = self.ask(Kind::SaveFile).and_then(|v| v.into_iter().next());
        #[cfg(not(test))]
        let chosen = wait(|| self.inner.save_file());
        note("Datei speichern", chosen.as_ref().map(|p| p.display().to_string()));
        let chosen = chosen?;
        let Some(full) = with_extension(&chosen, usual.as_deref(), &ext) else { return Some(chosen) };
        // nach diesem Namen hat das Fenster nicht gefragt
        let name = full.file_name().unwrap_or_default().to_string_lossy();
        let free = !full.exists() || confirm(crate::i18n::tr("Speichern unter"), &crate::i18n::trf("„{}“ gibt es in diesem Ordner schon. Ersetzen?", &[&name]));
        free.then_some(full)
    }
}

/// Unter Linux ergänzt das Dateifenster keine Endung: „Plan“ wird zu „Plan.pdf“, „Stand 1.5“ zu
/// „Stand 1.5.pdf“. `None`, wenn der Name schon passt oder das Fenster keinen Dateityp kennt.
fn with_extension(path: &std::path::Path, usual: Option<&str>, known: &[String]) -> Option<PathBuf> {
    if path.extension().is_some_and(|e| known.iter().any(|k| e.eq_ignore_ascii_case(k))) {
        return None;
    }
    let ext = usual.filter(|u| known.iter().any(|k| k == u)).or(known.first().map(String::as_str))?;
    let mut name = path.file_name()?.to_os_string();
    name.push(format!(".{ext}"));
    Some(path.with_file_name(name))
}

/// Schreibt ins Protokoll, dass `path` außerhalb der App geöffnet wird. `true` im Test: Dort
/// öffnet sich nichts.
pub(crate) fn record(kind: Kind, path: &std::path::Path) -> bool {
    use crate::devlog::{add, Kind as Line, Level};
    let what = match kind {
        Kind::Folder => "Zeigen im Dateimanager: {}",
        Kind::Mail => "Anhang für das E-Mail-Programm: {}",
        _ => "Öffnen im zugeordneten Programm: {}",
    };
    add(Level::Info, Line::Effect, crate::i18n::trf(what, &[&path.display()]));
    #[cfg(test)]
    LOG.with(|l| l.borrow_mut().push(Request { kind: Some(kind), file_name: path.display().to_string(), ..Default::default() }));
    cfg!(test)
}

/// Warnende Ja/Nein-Rückfrage; `true` bei Ja.
pub(crate) fn confirm(title: &str, text: &str) -> bool {
    #[cfg(test)]
    let yes = {
        LOG.with(|l| l.borrow_mut().push(Request { kind: Some(Kind::Confirm), title: title.into(), file_name: text.into(), ..Default::default() }));
        YES.with(|y| y.get())
    };
    #[cfg(not(test))]
    let yes = {
        let ask = rfd::MessageDialog::new().set_level(rfd::MessageLevel::Warning).set_title(title).set_description(text).set_buttons(rfd::MessageButtons::YesNo);
        wait(|| ask.show()) == rfd::MessageDialogResult::Yes
    };
    note(title, Some(crate::i18n::tr(if yes { "ja" } else { "nein" }).into()));
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_file_always_gets_its_extension() {
        let dir = std::env::temp_dir().join(format!("mindfrei-endung-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ask = |typed: &str, yes: bool| {
            answer(Some(vec![dir.join(typed)]), yes);
            let p = FileDlg::new().add_filter("Excel", &["xlsx"]).add_filter("Tabelle", &["csv"]).set_file_name("Plan.xlsx").save_file();
            p.map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        };
        for (typed, saved) in [("Plan", "Plan.xlsx"), ("Stand 1.5", "Stand 1.5.xlsx"), ("Plan.csv", "Plan.csv"), ("Plan.XLSX", "Plan.XLSX")] {
            assert_eq!(ask(typed, false).as_deref(), Some(saved));
        }
        take_requests();
        // die ergänzte Datei gibt es schon: Danach hat das Fenster nicht gefragt
        std::fs::write(dir.join("Alt.xlsx"), "alt").unwrap();
        assert_eq!(ask("Alt", false), None);
        assert_eq!(ask("Alt", true).as_deref(), Some("Alt.xlsx"));
        assert_eq!(take_requests().iter().filter(|r| r.kind == Some(Kind::Confirm)).count(), 2);
        // ohne Dateityp (Anhänge) bleibt der Name, wie er ist
        answer(Some(vec![dir.join("README")]), false);
        assert_eq!(FileDlg::new().set_file_name("README").save_file(), Some(dir.join("README")));
        answer(None, false);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Ein direkter rfd-Aufruf öffnet im Test ein echtes Fenster: unter Windows
    /// hängt der Build dann bis zum Zeitlimit, unter macOS stürzt er ab.
    #[test]
    fn rfd_only_here() {
        fn walk(dir: &std::path::Path, hits: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, hits);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("app/native.rs") {
                    let s = std::fs::read_to_string(&p).unwrap();
                    if s.contains("rfd::") {
                        hits.push(p.display().to_string());
                    }
                }
            }
        }
        let mut hits = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut hits);
        assert!(hits.is_empty(), "rfd direkt statt native::FileDlg/confirm: {hits:?}");
    }
}

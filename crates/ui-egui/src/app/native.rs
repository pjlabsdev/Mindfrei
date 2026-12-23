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

/// Wie `rfd::FileDialog`, aber im Test ohne Fenster.
pub(crate) struct FileDlg {
    req: Request,
    #[cfg(not(test))]
    inner: rfd::FileDialog,
}

impl FileDlg {
    pub(crate) fn new() -> Self {
        FileDlg {
            req: Request::default(),
            #[cfg(not(test))]
            inner: rfd::FileDialog::new(),
        }
    }

    pub(crate) fn add_filter(mut self, name: impl Into<String>, ext: &[impl ToString]) -> Self {
        let name = name.into();
        let ext: Vec<String> = ext.iter().map(ToString::to_string).collect();
        self.req.filters.push(format!("{name}: {}", ext.join(",")));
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
        return self.ask(Kind::PickFile).and_then(|v| v.into_iter().next());
        #[cfg(not(test))]
        self.inner.pick_file()
    }

    pub(crate) fn pick_files(self) -> Option<Vec<PathBuf>> {
        #[cfg(test)]
        return self.ask(Kind::PickFiles);
        #[cfg(not(test))]
        self.inner.pick_files()
    }

    pub(crate) fn pick_folder(self) -> Option<PathBuf> {
        #[cfg(test)]
        return self.ask(Kind::PickFolder).and_then(|v| v.into_iter().next());
        #[cfg(not(test))]
        self.inner.pick_folder()
    }

    pub(crate) fn save_file(self) -> Option<PathBuf> {
        #[cfg(test)]
        return self.ask(Kind::SaveFile).and_then(|v| v.into_iter().next());
        #[cfg(not(test))]
        self.inner.save_file()
    }
}

/// Test: hält fest, dass `path` außerhalb der App geöffnet würde, und sagt `true`; sonst `false`.
pub(crate) fn record(kind: Kind, path: &std::path::Path) -> bool {
    #[cfg(test)]
    LOG.with(|l| l.borrow_mut().push(Request { kind: Some(kind), file_name: path.display().to_string(), ..Default::default() }));
    #[cfg(not(test))]
    let _ = (kind, path);
    cfg!(test)
}

/// Warnende Ja/Nein-Rückfrage; `true` bei Ja.
pub(crate) fn confirm(title: &str, text: &str) -> bool {
    #[cfg(test)]
    {
        LOG.with(|l| l.borrow_mut().push(Request { kind: Some(Kind::Confirm), title: title.into(), file_name: text.into(), ..Default::default() }));
        YES.with(|y| y.get())
    }
    #[cfg(not(test))]
    {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Warning).set_title(title).set_description(text).set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes
    }
}

#[cfg(test)]
mod tests {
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

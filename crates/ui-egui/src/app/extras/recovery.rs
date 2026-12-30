//! Sicherungen und Wiederherstellung nach Absturz.

use super::*;

/// Name der Sicherung eines Fensters: je Prozess und Fenster ein eigener, damit sich keine zwei
/// überschreiben.
fn backup_name(kind: &str, window: u64) -> String {
    let pid = std::process::id();
    if window == 0 {
        format!("{kind}-{pid}.mm")
    } else {
        format!("{kind}-{pid}-{window}.mm")
    }
}

fn backup_dir() -> Option<PathBuf> {
    Some(data_dir()?.join("Wiederherstellung"))
}

/// Sicherung und Begleitdatei dieses Fensters.
pub(super) fn recovery_paths(window: u64) -> Option<(PathBuf, PathBuf)> {
    let mm = backup_dir()?.join(backup_name("sitzung", window));
    let meta = mm.with_extension("txt");
    Some((mm, meta))
}

/// Prozessnummer im Namen einer Sicherung: „sitzung-123.mm“, „nach-update-123-2.mm“.
fn pid_of(mm: &std::path::Path) -> Option<u32> {
    mm.file_stem()?.to_str()?.split('-').find_map(|p| p.parse().ok())
}

/// Sicherung einer laufenden oder abgebrochenen Sitzung, nicht vor einem Neustart abgelegt.
fn of_session(mm: &std::path::Path) -> bool {
    mm.file_name().is_some_and(|n| n.to_string_lossy().starts_with("sitzung-"))
}

/// Inhalt der Begleitdatei: das Original und die Prüfsumme des Inhalts, den die Sitzung darin zuletzt kannte.
fn meta_text(orig: &str, print: Option<u64>) -> String {
    print.map_or(orig.to_string(), |p| format!("{orig}\n{p:016x}"))
}

fn read_meta(mm: &std::path::Path) -> (String, Option<u64>) {
    let text = std::fs::read_to_string(mm.with_extension("txt")).unwrap_or_default();
    let print = text.rsplit_once('\n').filter(|(_, p)| p.len() == 16).and_then(|(orig, p)| Some((orig.to_string(), u64::from_str_radix(p, 16).ok()?)));
    match print {
        Some((orig, p)) => (orig, Some(p)),
        // Sicherungen älterer Versionen
        None => (text, None),
    }
}

thread_local! {
    /// Sicherungen, nach denen dieser Lauf schon gefragt hat
    static ASKED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Name des Programms, das unter dieser Nummer läuft; `None` = keines (oder nicht feststellbar).
fn process_name(pid: u32) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let o = std::process::Command::new("ps").args(["-p", &pid.to_string(), "-o", "comm="]).stderr(std::process::Stdio::null()).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|n| !n.is_empty())
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // ohne aufblitzendes Konsolenfenster
        let o = std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"]).creation_flags(0x0800_0000).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).into_owned()).filter(|t| t.contains(&format!("\"{pid}\"")))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

/// Läuft unter dieser Nummer noch ein Mindfrei? Nach einem Neustart des Rechners gehört sie oft
/// einem anderen Programm; die Sicherung wäre sonst für immer unsichtbar.
pub(super) fn process_alive(pid: u32) -> bool {
    let own = std::env::current_exe().ok().and_then(|e| e.file_stem().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default();
    // Linux kürzt den Namen auf 15 Zeichen
    let own: String = own.chars().take(15).collect();
    process_name(pid).is_some_and(|n| {
        let n = n.to_lowercase();
        n.contains("mindfrei") || (!own.is_empty() && n.contains(&own))
    })
}

/// Eine Sicherung unter der eigenen Prozessnummer stammt beim Start von einem früheren Lauf: Sie
/// bekommt einen eigenen Namen, sonst überschriebe sie die erste neue Sicherung.
fn set_aside(mm: &std::path::Path) {
    if !mm.exists() {
        return;
    }
    let free = (1..1000).map(|n| mm.with_file_name(format!("frueher-{}-{n}.mm", std::process::id()))).find(|p| !p.exists());
    let Some(to) = free else { return };
    if std::fs::rename(mm, &to).is_ok() {
        let _ = std::fs::rename(mm.with_extension("txt"), to.with_extension("txt"));
        let _ = std::fs::remove_file(lock_path(mm));
    }
}

pub(super) fn lock_path(mm: &std::path::Path) -> PathBuf {
    mm.with_extension("lebt")
}

/// Sicherungen, deren Instanz nicht mehr läuft (Lebenszeichen älter als 2 Minuten), neueste zuerst.
pub(super) fn orphaned_backups() -> Vec<PathBuf> {
    let Some(d) = data_dir().map(|d| d.join("Wiederherstellung")) else { return Vec::new() };
    let Ok(rd) = std::fs::read_dir(&d) else { return Vec::new() };
    let now = std::time::SystemTime::now();
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "mm"))
        .filter(|p| {
            // eigene Sicherung nie anbieten; fremde nur, wenn deren Prozess nicht mehr läuft
            let pid = pid_of(p).filter(|_| of_session(p));
            if pid == Some(std::process::id()) {
                return false;
            }
            let fresh = std::fs::metadata(lock_path(p))
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).map(|d| d.as_secs() < 120).unwrap_or(true));
            match pid {
                Some(pid) if pid > 0 => !process_alive(pid),
                _ => !fresh,
            }
        })
        .filter_map(|p| Some((std::fs::metadata(&p).and_then(|m| m.modified()).ok()?, p)))
        .collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    v.into_iter().map(|(_, p)| p).collect()
}

impl Mindfrei {
    /// Minütliche Sicherungskopie; beim Speichern bzw. Beenden ohne Änderungen wird sie gelöscht.
    pub(in crate::app) fn backup_tick(&mut self, ctx: &egui::Context) {
        let Some((mm, meta)) = recovery_paths(self.window) else { return };
        let now = ctx.input(|i| i.time);
        // mehrere Fenster derselben Mindmap: Das erste sichert sie
        #[cfg(not(target_arch = "wasm32"))]
        let dirty = self.s.dirty && !windows::kept_by_another(self.twin, self.window);
        #[cfg(target_arch = "wasm32")]
        let dirty = self.s.dirty;
        // auch ohne Mausbewegung rechtzeitig sichern (egui zeichnet im Leerlauf nicht neu)
        if dirty {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((self.backup_secs as f64 - (now - self.last_backup)).clamp(1.0, 900.0)));
        }
        // Lebenszeichen, solange eine Sicherung existiert
        if self.backup_written && now - self.last_heartbeat > 30.0 {
            self.last_heartbeat = now;
            let _ = std::fs::write(lock_path(&mm), std::process::id().to_string());
        }
        if !dirty {
            if self.backup_written {
                let _ = std::fs::remove_file(&mm);
                let _ = std::fs::remove_file(&meta);
                let _ = std::fs::remove_file(lock_path(&mm));
                self.backup_written = false;
            }
            return;
        }
        if now - self.last_backup < self.backup_secs as f64 {
            return;
        }
        self.last_backup = now;
        if let Some(dir) = mm.parent() {
            crate::devlog::check("Sicherungskopie", std::fs::create_dir_all(dir));
        }
        let tmp = mm.with_extension("tmp");
        let write = || self.s.file_bytes().and_then(|b| std::fs::write(&tmp, b).and_then(|()| std::fs::rename(&tmp, &mm)).map_err(|e| e.to_string()));
        let written = mindfrei_core::watch::task("Sicherungskopie", write, |_| None);
        if crate::devlog::check("Sicherungskopie", written).is_some() {
            let orig = self.s.path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            crate::devlog::check("Sicherungskopie", std::fs::write(&meta, meta_text(&orig, self.s.disk_print())));
            self.backup_written = true;
        }
    }

    /// Sicherungskopie sofort statt erst nach der eingestellten Zeit.
    #[cfg(any(target_os = "macos", windows, test))]
    pub(in crate::app) fn backup_now(&mut self, ctx: &egui::Context) {
        self.last_backup = f64::NEG_INFINITY;
        self.backup_tick(ctx);
    }

    /// Vor dem Neustart nach einem Update: Änderungen ohne Rückfrage sichern. Hat die Mindmap
    /// eine Datei, wird sie dort gespeichert; sonst landet sie als Sicherung ohne Lebenszeichen
    /// im Wiederherstellungsordner, und die neue Version bietet sie beim Start an.
    pub(in crate::app) fn keep_changes_for_restart(&mut self) -> bool {
        if !self.commit_document_edits() {
            return false;
        }
        self.post_drafts();
        if !self.s.dirty {
            return true;
        }
        // Eine wiederhergestellte Map darf vor dem ausdrücklichen Speichern
        // auch bei einem Update die ursprüngliche Datei nicht überschreiben.
        if self.s.path.is_some() && self.recovery_file.is_none() {
            return self.save(false);
        }
        let mm = if let Some(backup) = self.recovery_file.clone() {
            // Die bereits wiederhergestellte Sicherung aktualisieren; ihre Begleitdatei
            // verweist weiter auf das noch unberührte Original.
            backup
        } else {
            let Some(d) = data_dir().map(|d| d.join("Wiederherstellung")) else { return false };
            if std::fs::create_dir_all(&d).is_err() {
                return false;
            }
            // eigener Name je Fenster (mehrere können gleichzeitig neu starten); ohne „sitzung-<pid>“
            // gilt sie nicht als Sicherung einer laufenden Instanz, sondern wird beim Start angeboten
            let backup = d.join(backup_name("nach-update", self.window));
            if std::fs::write(backup.with_extension("txt"), "").is_err() {
                return false;
            }
            backup
        };
        // Eine Kopie schreiben (mit demselben Kennwortschutz), ohne Pfad oder Änderungsstatus
        // des geöffneten Dokuments zu verändern, falls der Neustart anschließend scheitert.
        let mut copy = Session::new(self.s.map.clone());
        copy.password = self.s.password.clone();
        if copy.save_to(mm.clone()).is_err() {
            return false;
        }
        let _ = std::fs::remove_file(lock_path(&mm));
        // die eigene minütliche Sicherung wäre doppelt
        if self.backup_written {
            if let Some((own, _)) = recovery_paths(self.window) {
                Self::remove_backup(&own);
            }
            self.backup_written = false;
        }
        true
    }

    /// Beim Start: gibt es eine Sicherung aus einer abgebrochenen Sitzung?
    pub(in crate::app) fn check_recovery(&mut self) {
        // auch die Datei älterer Versionen berücksichtigen
        if let Some(d) = data_dir().map(|d| d.join("Wiederherstellung")) {
            let old = d.join("letzte-sitzung.mm");
            if old.exists() {
                let _ = std::fs::rename(&old, d.join("sitzung-0.mm"));
                let _ = std::fs::rename(d.join("letzte-sitzung.txt"), d.join("sitzung-0.txt"));
            }
        }
        // auch die Sicherungen weiterer Fenster eines früheren Laufs mit derselben Nummer
        let old = backup_dir().and_then(|d| std::fs::read_dir(d).ok());
        for mm in old.into_iter().flatten().flatten().map(|e| e.path()) {
            if mm.extension().is_some_and(|e| e == "mm") && of_session(&mm) && pid_of(&mm) == Some(std::process::id()) {
                set_aside(&mm);
            }
        }
        self.offer_recovery();
    }

    /// Fragt nach der nächsten Sicherung. Nach der ersten nur noch nach denen derselben Sitzung: Das
    /// waren deren andere Fenster.
    pub(in crate::app) fn offer_recovery(&mut self) {
        let next = ASKED.with_borrow_mut(|asked| {
            let session = asked.first().and_then(|p| pid_of(p));
            let mm = orphaned_backups().into_iter().find(|p| !asked.contains(p) && (asked.is_empty() || session.is_some() && pid_of(p) == session))?;
            asked.push(mm.clone());
            Some(mm)
        });
        if let Some(mm) = next {
            self.recovery = Some(read_meta(&mm).0);
            self.recovery_file = Some(mm);
        }
    }

    pub(in crate::app) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(orig) = self.recovery.clone() else { return };
        use super::super::dialog::{Dialog, Role};
        let error = self.dialog_error.clone();
        // mehrere Sicherungen fragen nacheinander: Am Zeitpunkt sieht man, dass es die nächste ist
        let saved = self.recovery_file.as_ref().and_then(|f| super::super::backstage::when(std::fs::metadata(f).and_then(|m| m.modified())));
        let r = Dialog::new(crate::i18n::tr("Dokumentwiederherstellung"))
            .width(380.0)
            .button("Wiederherstellen", Role::Default)
            .button("Verwerfen", Role::Plain)
            .button("Später", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(crate::app::dialog::lead(ui, crate::i18n::tr("Mindfrei wurde zuletzt mit ungespeicherten Änderungen beendet.")));
                if !orig.is_empty() {
                    super::super::dialog::hint(ui, &crate::i18n::trf("Datei: {}", &[&orig]));
                }
                if let Some(at) = &saved {
                    super::super::dialog::hint(ui, &crate::i18n::trf("Gesichert: {}", &[at]));
                }
                super::super::dialog::hint(ui, crate::i18n::tr("Mit „Später“ bleibt die Sicherung bis zum nächsten Start erhalten."));
                if let Some(e) = &error {
                    ui.add_space(4.0);
                    let red = if ui.visuals().dark_mode { Color32::from_rgb(255, 153, 153) } else { Color32::from_rgb(164, 38, 44) };
                    ui.add(egui::Label::new(RichText::new(e).color(red)).wrap());
                }
            });
        let choice = if r.cancel {
            Some(Decision::Cancel)
        } else if r.is("Wiederherstellen") {
            Some(Decision::Accept)
        } else if r.is("Verwerfen") {
            Some(Decision::Discard)
        } else {
            None
        };
        if let Some(c) = choice {
            self.resolve_recovery(c);
        }
    }

    /// Wiederherstellen lässt die Sicherung liegen, bis die Map ausdrücklich gespeichert ist
    /// (bis dahin kein AutoSpeichern aufs Original). Scheitert das Lesen, bleibt die Rückfrage
    /// mit der Fehlermeldung offen und die Sicherung erhalten.
    pub(in crate::app) fn resolve_recovery(&mut self, choice: Decision) {
        let Some(orig) = self.recovery.clone() else { return };
        let Some(mm) = self.recovery_file.clone() else {
            self.recovery = None;
            return;
        };
        match choice {
            Decision::Accept => {
                let bytes = match std::fs::read(&mm) {
                    Ok(b) => b,
                    Err(e) => {
                        self.dialog_error = Some(crate::i18n::trf("Wiederherstellung fehlgeschlagen: {}", &[&e.to_string()]));
                        return;
                    }
                };
                match Session::from_bytes(&bytes, None) {
                    Ok(s) => self.restored(s, &orig),
                    // Sicherung einer geschützten Datei: nach dem Kennwort fragen (Inhalt bleibt im Speicher)
                    Err(e) if e == crate::crypt::NEEDS_PASSWORD => self.password_dlg = Some(super::super::protect::PasswordDlg::new(super::super::protect::PwKind::Recover { bytes, orig: orig.clone() })),
                    Err(e) => {
                        self.dialog_error = Some(crate::i18n::trf("Wiederherstellung fehlgeschlagen: {}", &[&e]));
                        return;
                    }
                }
            }
            Decision::Discard => {
                Self::remove_backup(&mm);
                self.recovery_file = None;
            }
            // Sicherung behalten und beim nächsten Start wieder fragen
            Decision::Cancel | Decision::Merge => self.recovery_file = None,
        }
        self.recovery = None;
        self.dialog_error = None;
        #[cfg(not(target_arch = "wasm32"))]
        if windows::running() {
            if choice == Decision::Accept {
                windows::open(windows::Start::Recovery);
            } else {
                self.offer_recovery();
                if let Some(ctx) = self.ctx.clone() {
                    self.leave_if_empty(&ctx);
                }
            }
        }
    }

    pub(super) fn remove_backup(mm: &std::path::Path) {
        let _ = std::fs::remove_file(mm);
        let _ = std::fs::remove_file(mm.with_extension("txt"));
        let _ = std::fs::remove_file(lock_path(mm));
    }

    /// Nur nach erfolgreichem Speichern oder bestätigtem Dokumentwechsel aufrufen:
    /// eine wiederhergestellte Sicherung und die eigene Sitzungssicherung sind dann überholt.
    pub(in crate::app) fn clear_saved_backups(&mut self) {
        if self.recovery.is_none() {
            if let Some(mm) = self.recovery_file.take() {
                if self.s.path.as_ref() != Some(&mm) {
                    Self::remove_backup(&mm);
                }
            }
        }
        if self.backup_written {
            if let Some((mm, _)) = recovery_paths(self.window) {
                if self.s.path.as_ref() != Some(&mm) {
                    Self::remove_backup(&mm);
                }
            }
            self.backup_written = false;
        }
    }

    pub(in crate::app) fn restored(&mut self, mut s: Session, orig: &str) {
        self.carry_recording(&mut s);
        self.s = s;
        self.s.path = if orig.is_empty() { None } else { Some(PathBuf::from(orig)) };
        self.s.dirty = true;
        // hat inzwischen jemand anders in die Datei gespeichert, fragt Mindfrei beim Speichern
        if let (Some(path), Some(print)) = (self.s.path.clone(), self.recovery_file.as_deref().and_then(|mm| read_meta(mm).1)) {
            self.s.last_knew(path, print);
        }
        self.after_document_change();
        self.status = "Wiederhergestellt – bitte speichern".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foreign_process_does_not_hide_a_backup() {
        assert!(process_alive(std::process::id()), "der eigene Lauf");
        // Prozess 1 gibt es auf Mac und Linux immer, und er ist nie Mindfrei
        #[cfg(unix)]
        assert!(!process_alive(1));
    }

    #[test]
    fn every_window_has_its_own_backup() {
        let pid = std::process::id();
        assert_eq!(backup_name("sitzung", 0), format!("sitzung-{pid}.mm"));
        for name in [backup_name("sitzung", 0), backup_name("sitzung", 7), backup_name("nach-update", 7), format!("frueher-{pid}-1.mm")] {
            assert_eq!(pid_of(std::path::Path::new(&name)), Some(pid), "{name}");
            assert_eq!(of_session(std::path::Path::new(&name)), name.starts_with("sitzung"));
        }
        assert_eq!(pid_of(std::path::Path::new("Plan.mm")), None);
    }

    #[test]
    fn a_restored_backup_does_not_overwrite_what_others_saved() {
        let d = std::env::temp_dir().join(format!("mindfrei-fortsetzen-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (file, mm) = (d.join("Plan.mm"), d.join("sicherung.mm"));
        let mut mine = Session::new(Map::new("Plan"));
        mine.save_to(file.clone()).unwrap();
        let mut theirs = Session::open(&file).unwrap();
        mine.execute("node.addMain", json!({"text": "von mir"})).unwrap();
        std::fs::write(&mm, mine.file_bytes().unwrap()).unwrap();
        std::fs::write(mm.with_extension("txt"), meta_text(&file.to_string_lossy(), mine.disk_print())).unwrap();
        theirs.execute("node.addMain", json!({"text": "von Anna"})).unwrap();
        theirs.save_to(file.clone()).unwrap();

        let mut a = super::super::super::headless::app(Map::new("Leer"));
        let (orig, print) = read_meta(&mm);
        assert_eq!((orig.as_str(), print), (&*file.to_string_lossy(), mine.disk_print()));
        a.recovery = Some(orig);
        a.recovery_file = Some(mm.clone());
        a.resolve_recovery(Decision::Accept);
        assert!(!a.save(false) && a.disk_conflict && a.disk_merge, "erst fragen, Zusammenführen geht");
        assert_eq!(Session::open(&file).unwrap().map, theirs.map);
        // Begleitdatei einer älteren Version: nur der Pfad
        std::fs::write(mm.with_extension("txt"), "/x/Plan.mm").unwrap();
        assert_eq!(read_meta(&mm), ("/x/Plan.mm".to_string(), None));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_backup_under_the_own_number_is_kept() {
        let d = std::env::temp_dir().join(format!("mindfrei-beiseite-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mm = d.join(format!("sitzung-{}.mm", std::process::id()));
        for n in 1..=2 {
            std::fs::write(&mm, format!("Stand {n}")).unwrap();
            std::fs::write(mm.with_extension("txt"), "/x/Plan.mm").unwrap();
            set_aside(&mm);
            assert!(!mm.exists());
            let kept = d.join(format!("frueher-{}-{n}.mm", std::process::id()));
            assert_eq!(std::fs::read_to_string(&kept).unwrap(), format!("Stand {n}"));
            assert_eq!(std::fs::read_to_string(kept.with_extension("txt")).unwrap(), "/x/Plan.mm");
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}

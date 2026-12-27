//! Alle Protokolle gezippt als Anhang einer E-Mail, im eingestellten E-Mail-Programm. Abgeschickt
//! wird sie dort: Mindfrei selbst verschickt nichts. Kann das Programm keinen Anhang übernehmen,
//! öffnet sich eine Nachricht ohne ihn, und der Dateimanager zeigt die Datei zum Hineinziehen.

use super::*;
use crate::i18n::{tr, trf};
use mindfrei_core::logs::Packed;
#[cfg(any(test, target_os = "macos"))]
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows_mail;

pub(super) const TO: &str = "info@pjlabs.dev";
const WHAT: &str = "Protokolle per E-Mail senden";

/// Was das E-Mail-Programm bekommt.
struct Letter {
    subject: String,
    body: String,
    file: PathBuf,
}

enum Stage {
    Packing(Receiver<Result<Packed, String>>),
    /// `true`, sobald das E-Mail-Programm Nachricht und Anhang hat
    Handing(Receiver<bool>, Letter),
}

#[derive(Default)]
pub(super) struct Mail(Option<Stage>);

impl Mindfrei {
    pub(super) fn mail_logs(&mut self) {
        if self.mail.0.is_some() {
            return;
        }
        let Some(dir) = devmode::folder(&self.beh.dev) else { return self.refuse(Some(WHAT), mindfrei_core::logs::NONE) };
        let (tx, rx) = channel();
        let wake = self.ctx.as_ref().map(windows::waker);
        let work = move || {
            let _ = tx.send(mindfrei_core::logs::pack(&dir, &mindfrei_core::logs::crash_reports(), None));
            if let Some(w) = wake {
                w();
            }
        };
        if cfg!(test) {
            work();
        } else {
            std::thread::spawn(work);
        }
        self.status = tr("Protokolle werden gepackt …").into();
        self.mail.0 = Some(Stage::Packing(rx));
    }

    /// In jedem Bild: weiter, sobald gepackt ist oder das E-Mail-Programm geantwortet hat.
    pub(super) fn mail_tick(&mut self) {
        self.mail.0 = match self.mail.0.take() {
            None => None,
            Some(Stage::Packing(rx)) => match rx.try_recv() {
                Err(TryRecvError::Empty) => Some(Stage::Packing(rx)),
                Err(TryRecvError::Disconnected) => None,
                Ok(Err(e)) => {
                    self.refuse(Some(WHAT), &e);
                    None
                }
                Ok(Ok(p)) => self.hand_mail(&p),
            },
            Some(Stage::Handing(rx, letter)) => match rx.try_recv() {
                Err(TryRecvError::Empty) => Some(Stage::Handing(rx, letter)),
                Ok(true) => None,
                Ok(false) | Err(TryRecvError::Disconnected) => {
                    self.mail_by_hand(&letter);
                    None
                }
            },
        };
    }

    fn hand_mail(&mut self, p: &Packed) -> Option<Stage> {
        let size = crate::devlog::mb(p.bytes as u64);
        self.status = trf("E-Mail mit {} Dateien ({}) vorbereitet: im E-Mail-Programm auf „Senden“ klicken", &[&p.files, &size]);
        if p.left_out > 0 {
            self.tell(notice::Kind::Partly, Some(WHAT), &trf("Der Anhang wäre zu groß geworden: Die {} ältesten Protokolle fehlen darin.", &[&p.left_out]));
        }
        if native::record(native::Kind::Mail, &p.path) {
            return None;
        }
        let version = mindfrei_core::build::full();
        let letter = Letter {
            subject: trf("Protokolle von Mindfrei {}", &[&version]),
            body: format!("{}\n\n\n{}\n", tr("Was ist passiert, und was hätte passieren sollen?"), trf("Mindfrei {}, {} {}", &[&version, &std::env::consts::OS, &std::env::consts::ARCH])),
            file: p.path.clone(),
        };
        let wake = self.ctx.as_ref().map(windows::waker);
        let (tx, rx) = channel();
        let tell = move |ok: bool| {
            let _ = tx.send(ok);
            if let Some(w) = wake {
                w();
            }
        };
        compose(&letter, tell);
        Some(Stage::Handing(rx, letter))
    }

    /// Ohne Anhang: Nachricht öffnen und die Datei zeigen.
    fn mail_by_hand(&mut self, l: &Letter) {
        let name = l.file.file_name().unwrap_or_default().to_string_lossy();
        let body = format!("{}\n\n{}", trf("Bitte die Datei „{}“ anhängen.", &[&name]), l.body);
        let url = format!("mailto:{TO}?subject={}&body={}", escaped(&l.subject), escaped(&body));
        if let Some(ctx) = &self.ctx {
            ctx.open_url(egui::OpenUrl::same_tab(url));
        }
        self.show_in_folder(&l.file);
        self.tell(notice::Kind::Partly, Some(WHAT), &trf("Das E-Mail-Programm hat den Anhang nicht übernommen. Bitte „{}“ aus dem Ordner in die Nachricht ziehen.", &[&name]));
    }
}

/// Für eine Adresse: alles außer Buchstaben, Ziffern und wenigen Zeichen als `%…`.
fn escaped(s: &str) -> String {
    let mut out = String::new();
    for b in s.replace('\n', "\r\n").bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Startet `command` in einem eigenen Thread; `tell(true)`, wenn es ohne Fehler endet.
#[cfg(target_os = "linux")]
fn run(mut command: std::process::Command, tell: impl FnOnce(bool) + Send + 'static) {
    std::thread::spawn(move || tell(command.status().is_ok_and(|s| s.success())));
}

/// Öffnet im E-Mail-Programm eine fertige Nachricht mit Anhang.
#[cfg(target_os = "linux")]
fn compose(l: &Letter, tell: impl FnOnce(bool) + Send + 'static) {
    let mut c = std::process::Command::new("xdg-email");
    c.args(["--utf8", "--subject", &l.subject, "--body", &l.body, "--attach"]).arg(&l.file).arg(TO);
    run(c, tell);
}

#[cfg(target_os = "macos")]
fn compose(l: &Letter, tell: impl FnOnce(bool) + Send + 'static) {
    tell(mac::compose(&l.subject, &l.body, &l.file));
}

#[cfg(windows)]
fn compose(l: &Letter, tell: impl FnOnce(bool) + Send + 'static) {
    let (subject, body, file) = (l.subject.clone(), l.body.clone(), l.file.clone());
    // der Aufruf kehrt erst zurück, wenn die Nachricht geschlossen ist
    std::thread::spawn(move || tell(windows_mail::compose(&subject, &body, &file)));
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn compose(_: &Letter, tell: impl FnOnce(bool) + Send + 'static) {
    tell(false);
}

/// Adresse einer Datei
#[cfg(target_os = "macos")]
fn file_url(p: &Path) -> String {
    format!("file://{}", p.to_string_lossy().split('/').map(escaped).collect::<Vec<_>>().join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_escaped() {
        assert_eq!(escaped("Zeit & Ort\nä?"), "Zeit%20%26%20Ort%0D%0A%C3%A4%3F");
    }

    #[test]
    fn all_logs_go_into_one_attachment() {
        let d = std::env::temp_dir().join(format!("mindfrei-post-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut a = Mindfrei::with_settings(&egui::Context::default(), Settings::default());
        a.beh.dev.dir = Some(d.clone());
        a.run("dev.mail");
        a.mail_tick();
        assert!(native::take_requests().is_empty() && a.notice.take().unwrap().why.contains("kein Protokoll"));
        std::fs::write(d.join("Mindfrei_a.log"), "x").unwrap();
        a.run("dev.mail");
        a.mail_tick();
        let sent = native::take_requests();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].kind == Some(native::Kind::Mail) && Path::new(&sent[0].file_name).is_file() && a.status.contains("Senden"), "{sent:?} {}", a.status);
        let _ = std::fs::remove_dir_all(d);
    }
}

//! Dateien mit den Programmen des Systems öffnen oder im Dateimanager zeigen. Das andere Programm
//! läuft für sich; scheitert sein Start, sagt es ein Hinweis.

use super::*;
use std::path::Path;
use std::sync::PoisonError;

const NO_PROGRAM: &str = "„{}“ ließ sich nicht öffnen. Vielleicht ist auf diesem Gerät kein Programm dafür eingerichtet.";
const NO_FOLDER: &str = "Der Dateimanager ließ sich nicht öffnen.";

impl Mindfrei {
    /// Öffnet `path` mit dem zugeordneten Programm.
    pub(super) fn open_outside(&mut self, path: &Path) {
        if native::record(native::Kind::Open, path) {
            return;
        }
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
        let why = crate::i18n::trf(NO_PROGRAM, &[&name]);
        #[cfg(target_os = "windows")]
        if !shell_open(path) {
            self.failed(&why);
        }
        #[cfg(not(target_os = "windows"))]
        self.launch(std::process::Command::new(OPENER).arg(path), why);
    }

    /// Zeigt `path` im Dateimanager.
    pub(super) fn show_in_folder(&mut self, path: &Path) {
        if !path.exists() {
            return self.refuse(Some("Im Ordner zeigen"), &crate::i18n::trf("Datei nicht gefunden: {}", &[&path.display()]));
        }
        if native::record(native::Kind::Folder, path) {
            return;
        }
        let why = crate::i18n::tr(NO_FOLDER).to_string();
        #[cfg(target_os = "macos")]
        self.launch(std::process::Command::new(OPENER).arg("-R").arg(path), why);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt as _;
            // der Explorer liest den Pfad nur, wenn allein er in Anführungszeichen steht, und endet
            // auch dann mit 1, wenn alles geklappt hat
            if std::process::Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn().is_err() {
                self.failed(&why);
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        self.launch(std::process::Command::new(OPENER).arg(path.parent().unwrap_or(path)), why);
    }

    /// Startet `command`; `why` erscheint, wenn es das Programm nicht gibt oder es gleich scheitert.
    #[cfg(not(target_os = "windows"))]
    fn launch(&mut self, command: &mut std::process::Command, why: String) {
        let Ok(mut child) = command.spawn() else { return self.failed(&why) };
        let Some(ctx) = self.ctx.clone() else { return };
        let (slot, wake) = (self.outside.clone(), windows::waker(&ctx));
        let start = std::time::Instant::now();
        std::thread::spawn(move || {
            // endet ein Betrachter erst später mit einem Fehler, war die Datei schon zu sehen
            if child.wait().is_ok_and(|s| !s.success()) && start.elapsed().as_secs() < 8 {
                *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
                wake();
            }
        });
    }

    /// Holt ab, was seit dem letzten Bild gescheitert ist.
    pub(super) fn take_outside(&mut self) {
        let why = self.outside.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(why) = why {
            self.failed(&why);
        }
        self.mail_tick();
    }
}

#[cfg(target_os = "macos")]
const OPENER: &str = "open";
#[cfg(all(unix, not(target_os = "macos")))]
const OPENER: &str = "xdg-open";

/// Öffnet eine Datei mit dem zugeordneten Programm; `false`, wenn es keines gibt. Nicht über
/// `cmd /C start`: dort hätten Zeichen wie `&` oder `%` im Dateinamen eine eigene Bedeutung.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn shell_open(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(hwnd: *mut std::ffi::c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> *mut std::ffi::c_void;
    }
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, file) = (wide("open".as_ref()), wide(path.as_os_str()));
    // SAFETY: beide Zeichenketten sind mit 0 abgeschlossen und leben bis nach dem Aufruf.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
    // Werte bis 32 sind Fehler
    r as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_failed_start_is_reported() {
        let ctx = egui::Context::default();
        let mut a = Mindfrei::with_settings(&ctx, Settings::default());
        a.ctx = Some(ctx.clone());
        // das Programm gibt es nicht
        a.launch(&mut std::process::Command::new("mindfrei-gibt-es-nicht"), "nicht da".into());
        assert_eq!(a.notice.take().unwrap().why, "Nicht da.");
        // es beginnt, scheitert aber gleich
        a.launch(std::process::Command::new("sh").args(["-c", "exit 3"]), "gescheitert".into());
        for _ in 0..200 {
            a.take_outside();
            if a.notice.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(a.notice.unwrap().why, "Gescheitert.");
    }

    #[test]
    fn a_missing_file_is_not_shown_in_the_folder() {
        let mut a = Mindfrei::with_settings(&egui::Context::default(), Settings::default());
        a.show_in_folder(Path::new("/gibt/es/nicht.pdf"));
        assert!(a.notice.unwrap().why.contains("Datei nicht gefunden"));
        assert!(native::take_requests().is_empty());
    }
}

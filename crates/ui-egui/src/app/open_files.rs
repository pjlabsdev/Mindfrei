//! Dateien, die das System der laufenden App gibt: Doppelklick im Finder, „Öffnen mit“, Ablegen auf
//! das Symbol im Dock. macOS nennt sie nicht als Startargument, sondern schickt ein Ereignis
//! („odoc“), auch beim ersten Start. Windows und Linux starten dafür Mindfrei noch einmal, und dieser
//! Start reicht den Pfad an das laufende Programm weiter ([`one_program`]).

use super::*;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// So viele Dateien auf einmal bekommen höchstens ein eigenes Fenster.
const MAX_WINDOWS: usize = 10;

/// Dateien, die das nächste Bild abholt, und die App, die dafür aufwachen soll
struct Inbox {
    files: Vec<PathBuf>,
    /// noch einmal gestartet, ohne Datei: ein weiteres Fenster
    window: bool,
    wake: Option<egui::Context>,
}

static INBOX: Mutex<Inbox> = Mutex::new(Inbox { files: Vec::new(), window: false, wake: None });

fn inbox() -> MutexGuard<'static, Inbox> {
    INBOX.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Wartet etwas auf ein Bild?
pub(super) fn waiting() -> bool {
    let i = inbox();
    i.window || !i.files.is_empty()
}

/// Weitere Dateien vom Start: Die erste öffnet das erste Fenster, diese hier bekommen eigene.
pub(super) fn more_from_start(files: &[PathBuf]) {
    inbox().files.extend_from_slice(files);
}

/// Mindfrei wurde noch einmal gestartet und gibt weiter, was es öffnen sollte. Aus einem anderen Thread;
/// wartet, bis die Oberfläche es gesehen hat.
pub(super) fn from_other_start(files: Vec<PathBuf>) -> one_program::Answer {
    let seen = windows::looked();
    let count = files.len();
    let started = {
        let mut i = inbox();
        i.window |= files.is_empty();
        i.files.extend(files);
        i.wake.clone()
    };
    let ready = started.is_some();
    if let Some(ctx) = started {
        windows::wake_front(&ctx);
    }
    // ohne erstes Bild startet das Programm noch
    let until = std::time::Instant::now() + std::time::Duration::from_secs(if ready { 2 } else { 15 });
    while std::time::Instant::now() < until {
        if windows::looked() != seen {
            return one_program::Answer::Taken;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // das andere Programm öffnet sie nun selbst
    let mut i = inbox();
    let keep = i.files.len().saturating_sub(count);
    i.files.truncate(keep);
    i.window &= count > 0;
    one_program::Answer::Busy
}

#[cfg(target_os = "macos")]
fn deliver(files: Vec<PathBuf>) {
    let wake = {
        let mut i = inbox();
        i.files.extend(files);
        i.wake.clone()
    };
    if let Some(ctx) = wake {
        windows::wake_front(&ctx);
    }
}

/// Klick auf das Symbol im Dock. Ist noch ein Fenster zu sehen, holt das System es nach vorne.
#[cfg(target_os = "macos")]
fn reopen() {
    let Some(main) = objc2::MainThreadMarker::new() else { return };
    let seen = objc2_app_kit::NSApplication::sharedApplication(main).windows().iter().any(|w| w.isVisible());
    let wake = inbox().wake.clone();
    if let Some(ctx) = wake.filter(|_| !seen) {
        windows::reopen(&ctx);
    }
}

/// Vor dem Start der Oberfläche aufrufen: Das erste Ereignis kommt, bevor es ein Fenster gibt.
pub fn listen_for_files() {
    #[cfg(target_os = "macos")]
    mac::listen();
}

impl Mindfrei {
    /// Öffnet, was das System seit dem letzten Bild geschickt hat, mit der üblichen Rückfrage bei
    /// ungespeicherten Änderungen.
    pub(super) fn take_opened_files(&mut self, ctx: &egui::Context) {
        // eine offene Frage geht vor; die Dateien warten so lange
        if self.confirm || self.disk_conflict || self.recovery.is_some() || self.password_dlg.is_some() {
            return;
        }
        let (files, window) = {
            let mut i = inbox();
            if i.wake.is_none() {
                i.wake = Some(ctx.clone());
            }
            (std::mem::take(&mut i.files), std::mem::take(&mut i.window))
        };
        if window {
            windows::open(windows::Start::Again);
        }
        self.open_from_system(files);
    }

    pub(super) fn open_from_system(&mut self, files: Vec<PathBuf>) {
        let mut files = files.into_iter();
        let Some(first) = files.next() else { return };
        self.backstage = None;
        // Doppelklick im Finder startet Mindfrei erst: Die Datei kommt kurz danach und verdrängt, was
        // sich beim Start von selbst geöffnet hat
        let fresh = self.auto_opened && !self.s.dirty && self.s.undo.is_empty() && self.ctx.as_ref().is_some_and(|c| c.input(|i| i.time) < 5.0);
        self.auto_opened = false;
        if fresh && windows::running() {
            self.do_pending(Pending::OpenPath(first.to_string_lossy().into_owned()));
        } else {
            self.request(Pending::OpenPath(first.to_string_lossy().into_owned()));
        }
        // je Fenster eine Mindmap: weitere Dateien bekommen ein eigenes
        let ctx = self.ctx.clone().unwrap_or_default();
        for f in files.take(MAX_WINDOWS) {
            if !windows::show_open(&ctx, &f) {
                windows::open(windows::Start::File(f));
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{define_class, msg_send, sel, AnyThread};
    use objc2_app_kit::NSApplicationWillFinishLaunchingNotification;
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSNotification, NSNotificationCenter};

    /// kCoreEventClass, kAEOpenDocuments, keyDirectObject
    const CORE: u32 = u32::from_be_bytes(*b"aevt");
    const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    /// kAEReopenApplication: Klick auf das Symbol im Dock
    const REOPEN: u32 = u32::from_be_bytes(*b"rapp");
    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        // SAFETY: NSObject stellt keine Bedingungen an Unterklassen, und es gibt kein Drop
        #[unsafe(super(NSObject))]
        #[name = "MindfreiOpenFiles"]
        struct Listener;

        impl Listener {
            // AppKit trägt beim Start seinen eigenen Empfänger ein; erst danach gilt unserer
            #[unsafe(method(willFinishLaunching:))]
            fn will_finish_launching(&self, _: &NSNotification) {
                let me: &AnyObject = self;
                // SAFETY: Empfänger und Methode gehören zusammen, die Kennungen sind je vier Byte (OSType)
                let _: () = unsafe {
                    msg_send![&*NSAppleEventManager::sharedAppleEventManager(), setEventHandler: me, andSelector: sel!(openDocuments:withReply:), forEventClass: CORE, andEventID: OPEN_DOCUMENTS]
                };
                // SAFETY: wie oben
                let _: () = unsafe {
                    msg_send![&*NSAppleEventManager::sharedAppleEventManager(), setEventHandler: me, andSelector: sel!(reopen:withReply:), forEventClass: CORE, andEventID: REOPEN]
                };
            }

            #[unsafe(method(reopen:withReply:))]
            fn reopen(&self, _: &NSAppleEventDescriptor, _: &NSAppleEventDescriptor) {
                super::reopen();
            }

            #[unsafe(method(openDocuments:withReply:))]
            fn open_documents(&self, event: &NSAppleEventDescriptor, _: &NSAppleEventDescriptor) {
                // SAFETY: Kennung aus vier Byte, zurück kommt eine Beschreibung oder nil
                let list: Option<Retained<NSAppleEventDescriptor>> = unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
                let Some(list) = list else { return };
                // eine einzelne Datei darf auch ohne Liste kommen
                let items: Vec<Retained<NSAppleEventDescriptor>> = match list.numberOfItems() {
                    0 => vec![list],
                    n => (1..=n).filter_map(|i| list.descriptorAtIndex(i)).collect(),
                };
                super::deliver(items.iter().filter_map(|d| Some(d.fileURLValue()?.path()?.to_string().into())).collect());
            }
        }
    );

    pub(super) fn listen() {
        // SAFETY: init von NSObject
        let me: Retained<Listener> = unsafe { msg_send![Listener::alloc(), init] };
        // SAFETY: Die Methode nimmt eine Mitteilung, der Name ist eine Konstante von AppKit
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(&me, sel!(willFinishLaunching:), Some(NSApplicationWillFinishLaunchingNotification), None);
        }
        // Beide Verwalter halten den Empfänger nicht fest; er lebt, solange die App läuft
        std::mem::forget(me);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_from_the_system_asks_before_it_replaces_changes() {
        let dir = std::env::temp_dir().join(format!("mindfrei-finder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("Plan.mm");
        Session::new(Map::new("Aus dem Finder")).save_to(f.clone()).unwrap();

        let mut a = headless::app(Map::new("Offen"));
        a.backstage = Some(backstage::Page::Home);
        a.open_from_system(vec![f.clone()]);
        assert_eq!(a.s.path.as_ref(), Some(&f));
        assert!(a.backstage.is_none());

        let mut a = headless::app(Map::new("Offen"));
        a.exec("node.addMain", json!({"text": "neu"}));
        a.open_from_system(vec![f.clone()]);
        assert!(a.confirm && a.s.path.is_none());
        a.resolve_confirmation(Decision::Discard);
        assert_eq!(a.s.path.as_ref(), Some(&f));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

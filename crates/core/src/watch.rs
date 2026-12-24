//! Beobachter der Befehle, z. B. für das Protokoll des Entwicklermodus. Der Kern schreibt selbst
//! nichts: Die Oberfläche meldet ihren Beobachter an wie den Zeichenkern. Ohne ihn kostet das nichts.

use serde_json::Value as Json;
use std::cell::Cell;
use std::sync::OnceLock;
use std::time::Duration;

/// Ein Befehl nach dem Versuch, ihn auszuführen.
pub struct Ran<'a> {
    pub id: &'a str,
    pub params: &'a Json,
    /// für wie viele Punkte er gelten sollte
    pub count: usize,
    /// Teil eines größeren Schritts (Dialog, Makro, gezogener Regler)
    pub part: bool,
    /// gar nicht erst begonnen: unbekannt, hier nicht möglich oder gesperrt
    pub blocked: bool,
    /// sollte die Map ändern und hat es nicht getan
    pub idle: bool,
    /// warum nicht, soweit der Kern es weiß
    pub why: Option<&'static str>,
    pub took: Duration,
    pub error: Option<&'a str>,
}

pub enum Event<'a> {
    Command(Ran<'a>),
    /// Die Oberfläche hat die Map ohne Befehl geändert (Name des Schritts im Verlauf).
    Direct(&'a str),
}

pub struct Watcher {
    /// will er gerade etwas wissen?
    pub active: fn() -> bool,
    pub event: fn(&Event),
}

static WATCHER: OnceLock<Watcher> = OnceLock::new();

thread_local! {
    static MUTED: Cell<bool> = const { Cell::new(false) };
    static BLOCKED: Cell<bool> = const { Cell::new(false) };
    static IDLE: Cell<(bool, Option<&'static str>)> = const { Cell::new((false, None)) };
}

pub fn set_watcher(w: Watcher) {
    let _ = WATCHER.set(w);
}

/// Führt `f` unbeobachtet aus: Probeläufe auf einer Kopie der Map sind keine Handlung des Benutzers.
pub fn unwatched<R>(f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            MUTED.set(self.0);
        }
    }
    let _back = Back(MUTED.replace(true));
    f()
}

fn watcher() -> Option<&'static Watcher> {
    WATCHER.get().filter(|w| !MUTED.get() && (w.active)())
}

/// Der Befehl hat begonnen; bis dahin gilt er als nicht ausgelöst.
pub(crate) fn begun() {
    BLOCKED.set(false);
}

/// Hätte der Befehl die Map ändern sollen und hat es nicht getan? Dazu der Grund, wo er feststeht.
pub(crate) fn idle(yes: bool, why: Option<&'static str>) {
    IDLE.set((yes, why.filter(|_| yes)));
}

pub(crate) fn direct(label: &str) {
    if let Some(w) = watcher() {
        (w.event)(&Event::Direct(label));
    }
}

/// Führt einen Befehl aus und meldet dem Beobachter, was daraus wurde.
pub(crate) fn command<R>(id: &str, params: Json, count: usize, part: bool, run: impl FnOnce(Json) -> Result<R, String>) -> Result<R, String> {
    let Some(w) = watcher() else { return run(params) };
    let copy = params.clone();
    BLOCKED.set(true);
    IDLE.set((false, None));
    #[cfg(not(target_arch = "wasm32"))]
    let start = std::time::Instant::now();
    let r = run(params);
    #[cfg(not(target_arch = "wasm32"))]
    let took = start.elapsed();
    #[cfg(target_arch = "wasm32")]
    let took = Duration::ZERO;
    let error = r.as_ref().err().map(String::as_str);
    let (idle, why) = if error.is_none() { IDLE.get() } else { (false, None) };
    let ran = Ran { id, params: &copy, count, part, blocked: error.is_some() && BLOCKED.get(), idle, why, took, error };
    (w.event)(&Event::Command(ran));
    // ein Befehl im Befehl hat eigene Angaben hinterlassen: der äußere hat jedenfalls begonnen
    BLOCKED.set(false);
    r
}

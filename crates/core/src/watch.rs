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
    /// Ein Rechenschritt ist fertig (siehe [`step`]).
    Step(Step),
}

/// Ein Rechenschritt und wie lange er gedauert hat.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    /// deutscher Name; die Oberfläche übersetzt ihn
    pub name: &'static str,
    /// ohne die Schritte, die darin steckten: Die Zeiten eines Bilds lassen sich zusammenzählen
    pub own: Duration,
    /// mit ihnen
    pub took: Duration,
    /// einzelne Arbeit mit eigener Zeile (Öffnen, Speichern, Export) statt eines Teils jedes Bilds
    pub single: bool,
    /// Größe des Ergebnisses in Bytes
    pub bytes: Option<usize>,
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
    /// Zeit der Schritte, die im laufenden schon fertig sind
    static INNER: Cell<Duration> = const { Cell::new(Duration::ZERO) };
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

/// Misst einen Rechenschritt, der in jedem Bild vorkommen kann. Nur für große Schritte gedacht, nie
/// für einzelne Punkte oder Linien: Das würde bremsen und die Messung verfälschen.
pub fn step<R>(name: &'static str, f: impl FnOnce() -> R) -> R {
    timed(name, false, f, |_| None)
}

/// Misst eine einzelne größere Arbeit; `bytes` nennt die Größe ihres Ergebnisses.
pub fn task<R>(name: &'static str, f: impl FnOnce() -> R, bytes: impl FnOnce(&R) -> Option<usize>) -> R {
    timed(name, true, f, bytes)
}

/// Alle Namen für [`step`] und [`task`]; die Oberfläche braucht für jeden eine Übersetzung.
pub const NAMES: &[&str] = &[
    "Befehle", "Textumbruch", "Anordnung", "Linienführung", "Zeichnen", "Rechtschreibung", "Oberfläche", "Abfragen beim System", "Importieren", "Datei lesen", "Mindmap aufbauen", "Mindmap zum Speichern aufbereiten", "Datei schreiben",
    "Fassungen zusammenführen", "Wörterbuch laden", "Rechtschreibung prüfen", "Export berechnen", "Export schreiben", "AutoSpeichern", "Sicherungskopie",
];

fn timed<R>(name: &'static str, single: bool, f: impl FnOnce() -> R, bytes: impl FnOnce(&R) -> Option<usize>) -> R {
    debug_assert!(NAMES.contains(&name), "„{name}“ fehlt in NAMES");
    // auch in einem Probelauf vergeht Zeit
    let Some(w) = WATCHER.get().filter(|w| (w.active)()) else { return f() };
    let (r, own, took) = measured(f);
    (w.event)(&Event::Step(Step { name, own, took, single, bytes: bytes(&r) }));
    r
}

/// Ergebnis, eigene Zeit ohne innere Schritte und ganze Zeit.
fn measured<R>(f: impl FnOnce() -> R) -> (R, Duration, Duration) {
    #[cfg(target_arch = "wasm32")]
    return (f(), Duration::ZERO, Duration::ZERO);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let outer = INNER.replace(Duration::ZERO);
        let start = std::time::Instant::now();
        let r = f();
        let took = start.elapsed();
        let own = took.saturating_sub(INNER.get());
        INNER.set(outer + took);
        (r, own, took)
    }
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
    let (r, own, took) = measured(|| run(params));
    let error = r.as_ref().err().map(String::as_str);
    let (idle, why) = if error.is_none() { IDLE.get() } else { (false, None) };
    let ran = Ran { id, params: &copy, count, part, blocked: error.is_some() && BLOCKED.get(), idle, why, took, error };
    (w.event)(&Event::Command(ran));
    (w.event)(&Event::Step(Step { name: "Befehle", own, took, single: false, bytes: None }));
    // ein Befehl im Befehl hat eigene Angaben hinterlassen: der äußere hat jedenfalls begonnen
    BLOCKED.set(false);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die eigene Zeit enthält nicht, was in inneren Schritten verging; Summen stimmen auch auf einem langsamen Rechner.
    #[test]
    fn inner_steps_are_not_counted_twice() {
        let nap = || std::thread::sleep(Duration::from_millis(3));
        let mut inner = Vec::new();
        let ((), own, took) = measured(|| {
            for _ in 0..2 {
                inner.push(measured(nap));
            }
        });
        let sum: Duration = inner.iter().map(|i| i.2).sum();
        assert!(inner.iter().all(|i| i.1 == i.2 && i.2 >= Duration::from_millis(3)), "{inner:?}");
        assert_eq!(own, took - sum);
    }
}

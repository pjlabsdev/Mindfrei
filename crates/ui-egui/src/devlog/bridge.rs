//! Was von außen ins Protokoll kommt: Befehle des Kerns, Meldungen der Bibliotheken, Abstürze.

use super::*;
use mindfrei_core::watch::{self, Event, Ran};

/// Meldet das Protokoll beim Kern und bei den Bibliotheken an; mehrfach aufrufen schadet nicht.
pub(crate) fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        watch::set_watcher(watch::Watcher { active: on, event });
        let _ = log::set_logger(&Libraries);
    });
}

fn event(e: &Event) {
    match e {
        // sieht jede Minute von selbst nach; was fällig ist, meldet sich mit einem Fenster
        Event::Command(r) if r.id == "reminders.due" && r.error.is_none() => {}
        Event::Direct(label) => add_repeating(Level::Info, Kind::Command, &format!("direkt {label}"), || trf("Map direkt geändert: {}", &[&tr(label)])),
        Event::Command(r) => command(r),
        Event::Step(s) => times::step(s),
    }
}

fn command(r: &Ran) {
    let label = crate::engine::find_command(r.id).map(|c| tr(c.label)).unwrap_or_default();
    let details = || {
        let mut t = if label.is_empty() { r.id.to_string() } else { format!("{} ({label})", r.id) };
        if r.count != 1 {
            t.push_str(&format!(" ×{}", r.count));
        }
        t
    };
    let tail = || {
        let p = params(r.params, content());
        let p = if p.as_object().is_none_or(serde_json::Map::is_empty) { String::new() } else { format!(" {p}") };
        format!("{} ms{p}", crate::i18n::number(r.took.as_secs_f64() * 1000.0, 1))
    };
    match r.error {
        Some(e) => {
            // der Befehl steht schon vorn
            let e = e.strip_prefix(r.id).and_then(|e| e.strip_prefix(": ")).unwrap_or(e);
            let why = crate::i18n::tr_dyn(e);
            // eine Absage ist kein Fehler; eine kaputte Datei oder ein Fehler im Programm schon
            let broken = !r.blocked && (r.id.starts_with("file.") || e == "interner Fehler");
            if !broken {
                add(Level::Warn, Kind::Blocked, format!("{}: {why} · {}", details(), tail()));
            } else {
                add(Level::Error, Kind::Error, format!("{}: {why} · {}", details(), tail()));
            }
        }
        None => {
            // Abfragen und Teilschritte nur im ausführlichen Protokoll
            let query = r.id.starts_with("inspect.");
            let result = match r.why {
                Some(why) => format!("{}: {}", tr("ausgeführt, Map unverändert"), crate::i18n::tr_dyn(why)),
                None if r.idle => tr("ausgeführt, Map unverändert").into(),
                None => tr("ausgeführt").into(),
            };
            let text = || format!("{} {result} · {}", details(), tail());
            if r.part || query {
                add_repeating(Level::Debug, Kind::Command, r.id, text);
            } else {
                add(Level::Info, Kind::Command, text());
            }
        }
    }
}

/// Meldungen von eframe, winit, ureq und anderen Bibliotheken.
struct Libraries;

impl log::Log for Libraries {
    fn enabled(&self, m: &log::Metadata) -> bool {
        on() && m.level() <= log::max_level()
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let level = match r.level() {
            log::Level::Error => Level::Error,
            // für fehlende Zeichen nimmt die Vorschau eine andere Schrift und sagt das jedes Mal
            log::Level::Warn if r.target().starts_with("usvg") => Level::Debug,
            log::Level::Warn => Level::Warn,
            _ => Level::Debug,
        };
        add_repeating(level, Kind::System, &format!("{} {}", r.target(), r.args()), || format!("{}: {}", r.target(), r.args()));
    }

    fn flush(&self) {}
}

/// Ein Absturz: letzte Zeile des Protokolls. Ergebnis: die Zeilen davor für den Absturzbericht.
/// Hält gerade jemand das Protokoll fest (Absturz beim Schreiben), wird nicht gewartet.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn panicked(text: &str) -> Option<String> {
    if !on() {
        return None;
    }
    let text = scrub(text);
    let f = |l: &mut Option<Log>| {
        let l = l.as_mut()?;
        l.flush_repeat();
        l.release();
        l.tally.told += 1;
        l.push(Level::Error, Kind::Error, format!("{}: {text}", tr("Absturz")));
        let from = l.ring.len().saturating_sub(TRAIL);
        Some(l.ring.iter().skip(from).map(|e| e.line() + "\n").collect())
    };
    #[cfg(test)]
    return with(f).flatten();
    #[cfg(not(test))]
    match LOG.try_lock() {
        Ok(mut l) => f(&mut l),
        Err(std::sync::TryLockError::Poisoned(p)) => f(&mut p.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

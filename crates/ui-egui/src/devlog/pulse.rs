//! Friert Mindfrei ein, kommt kein Bild mehr, das es melden könnte. Ein eigener Thread sieht nach,
//! wie lange das laufende Bild schon dauert.

use super::*;
use std::sync::atomic::AtomicU64;

/// ab so vielen Sekunden steht ein Bild als eingefroren im Protokoll
const FROZEN: u64 = 5;

/// Millisekunden seit dem Programmstart, in denen das laufende Bild begann; 0 = Mindfrei wartet
static BUSY: AtomicU64 = AtomicU64::new(0);

fn clock() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1
}

/// Ein Bild beginnt (`true`) oder ist fertig. Auch wer ein Fenster des Systems öffnet, das alles
/// anhält, sagt hier Bescheid.
pub(crate) fn busy(on: bool) {
    BUSY.store(if on { clock() } else { 0 }, Ordering::Relaxed);
}

/// Sieht nach, bis das Protokoll endet oder ein neues beginnt.
pub(super) fn watch() {
    static RUN: AtomicU64 = AtomicU64::new(0);
    let run = RUN.fetch_add(1, Ordering::Relaxed) + 1;
    busy(false);
    let look = move || {
        let mut told = 0;
        while on() && RUN.load(Ordering::Relaxed) == run {
            if let Some(secs) = frozen(BUSY.load(Ordering::Relaxed), clock(), &mut told) {
                add(Level::Warn, Kind::System, trf("Mindfrei reagiert seit {} s nicht", &[&secs]));
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    };
    // ohne Thread läuft das Protokoll trotzdem
    let _ = std::thread::Builder::new().name("Protokoll".into()).spawn(look);
}

/// Sekunden, die das Bild von `since` schon dauert, einmal je Bild (`told`).
pub(super) fn frozen(since: u64, now: u64, told: &mut u64) -> Option<u64> {
    let secs = now.saturating_sub(since) / 1000;
    (since != 0 && *told != since && secs >= FROZEN).then(|| {
        *told = since;
        secs
    })
}

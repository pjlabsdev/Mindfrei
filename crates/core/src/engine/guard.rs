//! Fehler in einem Befehl abfangen: Die Map geht auf den Stand davor zurück, die App läuft weiter.

use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Führt `f` aus und fängt einen Programmfehler darin ab.
pub(crate) fn caught<T>(f: impl FnOnce() -> T) -> std::thread::Result<T> {
    DEPTH.set(DEPTH.get() + 1);
    let r = catch_unwind(AssertUnwindSafe(f));
    DEPTH.set(DEPTH.get() - 1);
    r
}

/// Wird ein Fehler in diesem Thread gerade abgefangen? Dann ist er kein Absturz des Programms.
pub fn catching() -> bool {
    DEPTH.get() > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caught_error_is_no_crash() {
        assert!(!catching());
        assert!(caught(|| {
            assert!(catching());
            let _ = caught(|| ());
            assert!(catching());
            panic!("Probe");
        })
        .is_err());
        assert!(!catching());
    }
}

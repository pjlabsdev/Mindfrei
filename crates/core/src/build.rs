//! Version und Buildnummer. Die Version zählt für Updates; die Buildnummer unterscheidet Programme,
//! die dieselbe Version tragen. Beide bestimmt `build.rs` beim Übersetzen.

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Zeitpunkt des Commits oder, bei geändertem Quelltext, des Bauens: `261223.2104` (UTC)
pub const NUMBER: &str = env!("MINDFREI_BUILD");
/// Kurzer Commit; `+` am Ende: Der Quelltext war geändert. Leer, wenn unbekannt.
pub const COMMIT: &str = env!("MINDFREI_COMMIT");

/// `261223.2104 · cf7d68f`
pub fn number() -> String {
    if COMMIT.is_empty() { NUMBER.to_string() } else { format!("{NUMBER} · {COMMIT}") }
}

/// `0.6.1 (Build 261223.2104 · cf7d68f)`
pub fn full() -> String {
    format!("{VERSION} (Build {})", number())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_is_a_time() {
        let (day, time) = NUMBER.split_once('.').unwrap();
        assert!(day.len() == 6 && time.len() == 4 && (day.to_string() + time).chars().all(|c| c.is_ascii_digit()), "{NUMBER}");
        assert!(full().starts_with(&format!("{VERSION} (Build {day}.")));
    }
}

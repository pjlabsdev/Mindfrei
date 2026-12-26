//! Zuletzt gesetzte Symbole: Sie stehen oben im Menü „Symbole“ und im Kontextmenü, in allen Fenstern
//! dieselben.

use mindfrei_core::model::icons;

/// Eine Reihe im Menü
const MAX: usize = 9;

thread_local! {
    static RECENT: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn list() -> Vec<&'static str> {
    RECENT.with_borrow(Clone::clone)
}

/// Für die Einstellungen.
pub(super) fn names() -> Vec<String> {
    list().into_iter().map(String::from).collect()
}

/// Aus den Einstellungen; was es nicht (mehr) gibt, fällt weg.
pub(super) fn set(names: &[String]) {
    let known = names.iter().filter_map(|n| icons().find(|i| i == n)).take(MAX).collect();
    RECENT.set(known);
}

pub(super) fn remember(name: &str) {
    let Some(name) = icons().find(|i| *i == name) else { return };
    RECENT.with_borrow_mut(|r| {
        r.retain(|i| *i != name);
        r.insert(0, name);
        r.truncate(MAX);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_symbols_come_first_and_only_once() {
        let mut a = super::super::headless::app(crate::model::Map::new("Mitte"));
        for name in ["flag", "idea", "flag"] {
            a.run(&format!("node.icon.{name}"));
        }
        assert_eq!(list()[..2], ["flag", "idea"]);
        icons().take(MAX + 3).for_each(remember);
        assert_eq!(list().len(), MAX);
        set(&["gibt-es-nicht".into(), "idea".into()]);
        assert_eq!(names(), ["idea"]);
    }
}

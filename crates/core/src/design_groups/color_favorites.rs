//! Favoriten unter den Farbschemata: Sie stehen im Fenster „Farben“ ganz oben, in der Reihenfolge der Wahl.

use super::*;
use crate::edraw::{palette_named, Pal};

impl Choice {
    /// Die Farbschemata mit Stern, die es noch gibt.
    pub fn color_favorites(&self) -> impl Iterator<Item = &'static Pal> + '_ {
        self.colors.iter().filter_map(|n| palette_named(n))
    }

    pub fn is_color_favorite(&self, name: &str) -> bool {
        self.colors.iter().any(|n| n == name)
    }
}

fn listing(c: &Choice) -> Json {
    c.color_favorites().map(|p| p.name).collect()
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "inspect.colorFavorites", "Farben-Favoriten", [], None, "{} – Farbschemata, die in „Farben“ ganz oben stehen: [Name]", always, |_, _| Ok(listing(&load()))),
        cmd!(query "style.colorFavorite", "Farben-Favorit festlegen", [], None, "{name: Farbschema (inspect.palettes), on?: false (kein Favorit mehr)} oder {clear: true} – gilt für alle Maps und ändert keine; Ergebnis wie inspect.colorFavorites", always, |_, p| {
            let mut c = load();
            if p.get("clear").and_then(Json::as_bool) == Some(true) {
                c.colors.clear();
            } else {
                let name = str_param(p, "name").ok_or("`name` fehlt")?;
                let pal = palette_named(name).ok_or_else(|| format!("unbekanntes Farbschema „{name}“"))?;
                let on = p.get("on").and_then(Json::as_bool) != Some(false);
                // ein Favorit behält seinen Platz
                if on != c.is_color_favorite(pal.name) {
                    put(&mut c.colors, pal.name, on);
                }
            }
            store(&c)?;
            Ok(listing(&c))
        }),
    ]
}

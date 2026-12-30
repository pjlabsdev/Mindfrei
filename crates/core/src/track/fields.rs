//! Die Angaben eines Punkts, deren Änderung zählt, einzeln les- und schreibbar.

use super::*;
use crate::model::{COMMENT, FONT_SCALE_MAX, FONT_SCALE_MIN};

/// Eigene Eigenschaften, die zum Inhalt gehören, mit ihrem Namen
const CONTENT_PROPS: [(&str, &str); 5] = [
    (crate::model::P_ATTACH, "Anhang"),
    (crate::model::P_REMIND, "Erinnerung"),
    (crate::model::P_MILESTONE, "Meilenstein"),
    (crate::model::P_AFTER, "Vorgänger"),
    (crate::sources::P_CITE, "Quellen"),
];

/// Eigene Eigenschaften, die das Aussehen beschreiben, mit ihrem Namen
const FORMAT_NAMES: [(&str, &str); 23] = [
    (crate::model::P_WIDTH, "Größe"),
    (crate::model::P_HEIGHT, "Größe"),
    (crate::model::P_PADDING, "Innenabstand"),
    (crate::model::P_SHADOW, "Schatten"),
    (crate::model::P_SHADOW_LOOK, "Schatten"),
    (crate::model::P_GLOW, "Leuchten"),
    (crate::model::P_BORDER, "Rahmen"),
    (crate::model::P_LINE, "Linie"),
    (crate::model::P_FILL, "Füllung"),
    (crate::model::P_SHAPE, "Form"),
    (crate::model::P_MOTIF, "Motiv"),
    (crate::model::P_LINE_SPACING, "Zeilenabstand"),
    (crate::model::P_UNDERLINE, "Unterstrichen"),
    (crate::model::P_STRIKE, "Durchgestrichen"),
    (crate::model::P_CAPS, "Großbuchstaben"),
    (crate::model::P_LETTER_SPACING, "Zeichenabstand"),
    ("MINDFREI_IMG_SCALE", "Bild"),
    ("MINDFREI_IMG_POS", "Bild"),
    ("MINDFREI_IMG_FX", "Bild"),
    ("MINDFREI_IMG_FRAME", "Bild"),
    ("MINDFREI_IMG_ALT", "Bild"),
    ("MINDFREI_CALLOUT_FMT", "Callout"),
    ("MINDFREI_SUMMARY_FMT", "Zusammenfassung"),
];

/// Aufbau und Aussehen einer Tabelle passen nur zusammen
const TABLE_FMT: &str = "MINDFREI_TABLE_FMT";

macro_rules! plain {
    ($($f:ident: $kind:ident),* $(,)?) => {
        /// Felder des Punkts, die sich unterscheiden
        fn differing(a: &Node, b: &Node, out: &mut Vec<(Kind, String)>) {
            $(if a.$f != b.$f { out.push((Kind::$kind, stringify!($f).into())); })*
        }

        /// Wert eines Felds; die übrigen Angaben heißen `attr:Name` und `prop:Name`
        pub(super) fn get(n: &Node, key: &str) -> Json {
            match key {
                $(stringify!($f) => serde_json::to_value(&n.$f).unwrap_or_default(),)*
                _ => match key.split_once(':') {
                    Some(("attr", k)) => n.attr(k).into(),
                    Some(("prop", k)) => n.prop(k).into(),
                    _ => Json::Null,
                },
            }
        }

        /// Setzt ein Feld. Ein Wert, der dort nicht hinpasst (beschädigte Datei), ändert nichts.
        pub(super) fn set(n: &mut Node, key: &str, v: &Json) {
            match key {
                $(stringify!($f) => if let Ok(x) = serde_json::from_value(v.clone()) { n.$f = x; },)*
                _ => match key.split_once(':') {
                    Some(("attr", k)) => n.set_attr(k, v.as_str()),
                    Some(("prop", k)) => n.set_prop(k, v.as_str()),
                    _ => {}
                },
            }
            n.font_scale = n.font_scale.map(|f| f.clamp(FONT_SCALE_MIN, FONT_SCALE_MAX));
        }
    };
}

plain! {
    text: Text,
    note: Content, link: Content, image: Content, formula: Content, table: Content, callout: Content, summary: Content, icons: Content,
    background: Format, color: Format, bold: Format, not_bold: Format, italic: Format, underline: Format, strike: Format,
    font: Format, font_scale: Format, text_color: Format, align: Format, boundary: Format,
}

/// Alles, worin sich zwei Stände eines Punkts unterscheiden: Art, Gruppe und Feld. Felder einer
/// Gruppe sind eine Änderung.
pub(super) fn diff(a: &Node, b: &Node) -> Vec<(Kind, String, String)> {
    let mut keys = Vec::new();
    differing(a, b, &mut keys);
    if a.attributes != b.attributes {
        let mut seen: Vec<&str> = Vec::new();
        for (k, _) in a.attributes.iter().chain(&b.attributes) {
            if k != COMMENT && !seen.contains(&k.as_str()) {
                seen.push(k);
                if a.attr(k) != b.attr(k) {
                    keys.push((Kind::Content, format!("attr:{k}")));
                }
            }
        }
    }
    if a.extra_attrs != b.extra_attrs {
        let props = CONTENT_PROPS.iter().map(|p| (Kind::Content, p.0)).chain([(Kind::Content, TABLE_FMT)]).chain(FORMAT_NAMES.iter().map(|p| (Kind::Format, p.0)));
        keys.extend(props.filter(|(_, k)| a.prop(k) != b.prop(k)).map(|(kind, k)| (kind, format!("prop:{k}"))));
    }
    keys.into_iter()
        .map(|(kind, key)| {
            let group = match kind {
                Kind::Content if key.ends_with(TABLE_FMT) => "table".into(),
                Kind::Content => key.clone(),
                _ => String::new(),
            };
            (kind, group, key)
        })
        .collect()
}

/// Name des Inhalts für die Anzeige, als deutscher Schlüssel der Übersetzung.
pub fn field_label(field: &str) -> &str {
    match field {
        "note" => "Notiz",
        "link" => "Link",
        "image" => "Bild",
        "formula" => "Formel",
        "table" => "Tabelle",
        "callout" => "Callout",
        "summary" => "Zusammenfassung",
        "icons" => "Symbole",
        "background" => "Füllung",
        "color" => "Astfarbe",
        "bold" | "not_bold" => "Fett",
        "italic" => "Kursiv",
        "underline" => "Unterstrichen",
        "strike" => "Durchgestrichen",
        "font" => "Schriftart",
        "font_scale" => "Schriftgröße",
        "text_color" => "Schriftfarbe",
        "align" => "Ausrichtung",
        "boundary" => "Umrandung",
        _ => match field.split_once(':') {
            Some(("prop", p)) => CONTENT_PROPS.iter().chain(&FORMAT_NAMES).find(|x| x.0 == p).map_or("Inhalt", |x| x.1),
            Some((_, name)) => name,
            None => "Inhalt",
        },
    }
}

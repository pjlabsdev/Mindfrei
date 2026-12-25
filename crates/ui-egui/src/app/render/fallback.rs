//! Zeichen, die der Schrift einer Map fehlen (✓, Emoji, Kyrillisch …), in Bildern und PDF.
//!
//! usvg setzt sonst den ganzen Text in der ersten Schrift, die alle seine Zeichen kennt: Mit einem
//! Emoji darin sah ein Punkt im Export anders aus als am Bildschirm und lief über seinen Rand.

use resvg::usvg::fontdb::{Database, Source, ID};
use resvg::usvg::{FontResolver, Options};
use std::sync::{Arc, OnceLock};

/// Bis hier (lateinische Buchstaben mit Akzenten) schreibt immer die gewählte Schrift.
const LATIN_END: u32 = 0x24F;

struct Mixed {
    db: Arc<Database>,
    /// mitgelieferte Schriften ohne Ligaturen
    own: Vec<ID>,
    /// Zeichen der Rückfallschrift ohne lateinische Buchstaben
    symbols: Option<ID>,
    /// Bereiche der Zeichen darin
    known: Vec<(usize, usize)>,
}

/// Kommt im SVG etwas vor, das den auf Latein reduzierten Schriften fehlen kann?
pub(super) fn needed(svg: &str) -> bool {
    svg.chars().any(|c| c as u32 > LATIN_END && !('\u{2000}'..='\u{206F}').contains(&c) && c != '€')
}

/// Wie `base`, nur dass fehlende Zeichen einzeln aus der Rückfallschrift kommen.
pub(super) fn options(base: &Arc<Database>) -> Options<'static> {
    static MIXED: OnceLock<Mixed> = OnceLock::new();
    let m = MIXED.get_or_init(|| mixed(base));
    let usual = FontResolver::default_fallback_selector();
    let select_fallback = Box::new(move |c: char, used: &[ID], db: &mut Arc<Database>| {
        let symbols = m.symbols.filter(|id| m.own.contains(&used[0]) && !used.contains(id) && m.known.iter().any(|k| (k.0..=k.1).contains(&(c as usize))));
        symbols.or_else(|| {
            // die gekürzte Schrift ist nur für die mitgelieferten da
            let used: Vec<ID> = used.iter().copied().chain(m.symbols).collect();
            usual(c, &used, db)
        })
    });
    Options { fontdb: m.db.clone(), font_resolver: FontResolver { select_font: FontResolver::default_font_selector(), select_fallback }, ..Default::default() }
}

fn mixed(base: &Database) -> Mixed {
    let mut db = base.clone();
    let bundled: Vec<_> = db.faces().filter(|f| matches!(f.source, Source::Binary(_))).cloned().collect();
    let mut own = vec![];
    for mut face in bundled {
        let Source::Binary(data) = &face.source else { continue };
        // usvg mischt Schriften nur, wenn beide gleich viele Zeichen liefern; „fi“ als ein Zeichen verhindert das
        let mut plain = (**data).as_ref().to_vec();
        hide_ligatures(&mut plain);
        face.source = Source::Binary(Arc::new(plain));
        db.remove_face(face.id);
        own.push(db.push_face_info(face));
    }
    let mut data = super::FONT_SYMBOLS.to_vec();
    let known = hide_latin(&mut data);
    let symbols = db.load_font_source(Source::Binary(Arc::new(data))).first().copied();
    Mixed { db: Arc::new(db), own, symbols, known }
}

fn u32_at(d: &[u8], at: usize) -> usize {
    d.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

fn u16_at(d: &[u8], at: usize) -> usize {
    d.get(at..at + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize)
}

/// Stelle des Eintrags einer Tabelle im Verzeichnis der Schriftdatei.
fn entry(d: &[u8], tag: &[u8]) -> Option<usize> {
    (0..u16_at(d, 4)).map(|i| 12 + 16 * i).find(|&at| d.get(at..at + 4) == Some(tag))
}

fn hide_ligatures(d: &mut [u8]) {
    if let Some(at) = entry(d, b"GSUB") {
        // gleich einsortiert, aber keinem Programm bekannt
        d[at..at + 4].copy_from_slice(b"GSUa");
    }
}

/// Nimmt die lateinischen Buchstaben aus der Zeichentabelle (Format 12, nach Zeichen geordnet) und
/// nennt die Bereiche, die bleiben.
fn hide_latin(d: &mut [u8]) -> Vec<(usize, usize)> {
    let mut known = vec![];
    let Some(cmap) = entry(d, b"cmap").map(|at| u32_at(d, at + 8)) else { return known };
    for i in 0..u16_at(d, cmap + 2) {
        let table = cmap + u32_at(d, cmap + 4 + 8 * i + 4);
        if u16_at(d, table) != 12 {
            continue;
        }
        let count = u32_at(d, table + 12);
        let mut kept: Vec<u8> = vec![];
        for g in 0..count {
            let at = table + 16 + 12 * g;
            let (first, last, glyph) = (u32_at(d, at), u32_at(d, at + 4), u32_at(d, at + 8));
            let from = first.max(LATIN_END as usize + 1);
            if from <= last {
                known.push((from, last));
                for v in [from, last, glyph + from - first] {
                    kept.extend((v as u32).to_be_bytes());
                }
            }
        }
        let n = kept.len() / 12;
        if table + 16 + kept.len() <= d.len() {
            d[table + 12..table + 16].copy_from_slice(&(n as u32).to_be_bytes());
            d[table + 16..table + 16 + kept.len()].copy_from_slice(&kept);
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use resvg::usvg::{Group, Node, Tree};

    fn fonts(g: &Group, out: &mut Vec<Vec<String>>) {
        for n in g.children() {
            match n {
                Node::Group(g) => fonts(g, out),
                Node::Text(t) => {
                    let db = svg_options_for("✓").fontdb;
                    let name = |id| db.face(id).map_or(String::new(), |f| f.families[0].0.clone());
                    out.push(t.layouted().iter().flat_map(|s| &s.positioned_glyphs).map(|g| name(g.font)).collect());
                }
                _ => {}
            }
        }
    }

    /// Ein Emoji oder ein Haken ändert nur sich selbst, nicht die Schrift des übrigen Texts; auch
    /// nicht neben „fi“, das manche Schriften als ein Zeichen setzen.
    #[test]
    fn a_missing_character_keeps_the_font_of_the_text() {
        let mut bad = vec![];
        for (family, ..) in crate::fonts::FONTS.iter() {
            let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"40\"><text x=\"5\" y=\"20\" font-family=\"{}\" font-size=\"14\">Profil fertig Öl 😀 Ж</text></svg>", draw::svg_family(family));
            let tree = Tree::from_str(&svg, &svg_options_for(&svg)).unwrap();
            let mut out = vec![];
            fonts(tree.root(), &mut out);
            let own = out[0].iter().filter(|f| f.as_str() == *family).count();
            if out[0].len() != 20 || own < 18 {
                bad.push((family, out[0].len(), own, out[0].last().cloned()));
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn latin_text_needs_no_other_fonts() {
        assert!(!super::needed("<text>Größe „2 €“ – fi…</text>"));
        assert!(super::needed("<text>fertig ✓</text>"));
    }
}

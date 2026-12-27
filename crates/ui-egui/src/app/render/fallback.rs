//! Zeichen, die der Schrift einer Map fehlen (✓, Emoji, Kyrillisch …), in Bildern und PDF.
//!
//! usvg setzt sonst den ganzen Text in der ersten Schrift, die alle seine Zeichen kennt: Mit einem
//! Emoji darin sah ein Punkt im Export anders aus als am Bildschirm und lief über seinen Rand.

use resvg::usvg::fontdb::{Database, Source, ID};
use resvg::usvg::{FontResolver, Options};
use std::borrow::Cow;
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
    /// einfarbige Emoji wie am Bildschirm; die bunten des Systems fehlen im PDF oder brechen es ab
    emoji: Vec<(ID, Vec<(usize, usize)>)>,
}

/// Zusammengesetzte Emoji (Familien, Hauttöne, „1️⃣“) in einzelne Zeichen zerlegt, wie sie auch am Bildschirm
/// stehen. Als ein Zeichen brächten sie usvg dazu, im ganzen Text keine zweite Schrift zu nehmen.
pub(super) fn one_by_one(svg: &str) -> Cow<'_, str> {
    let joins = |c: char| matches!(c, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}');
    if !svg.contains(joins) {
        return Cow::Borrowed(svg);
    }
    let mut out = String::with_capacity(svg.len());
    for c in svg.chars() {
        let after_emoji = out.chars().next_back().is_some_and(|p| matches!(p, '\u{2190}'..='\u{2BFF}' | '\u{1F000}'..));
        // in Schriften wie Arabisch und Hindi hat das Zeichen einen eigenen Sinn
        let stays = matches!(c, '\u{200D}' | '\u{1F3FB}'..='\u{1F3FF}') && !after_emoji;
        if stays || !joins(c) {
            out.push(c);
        }
    }
    Cow::Owned(out)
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
        let symbols = m.symbols.filter(|id| m.own.contains(&used[0]) && !used.contains(id) && within(&m.known, c));
        let emoji = || m.emoji.iter().find(|(id, known)| m.own.contains(&used[0]) && !used.contains(id) && within(known, c)).map(|e| e.0);
        symbols.or_else(emoji).or_else(|| {
            // die gekürzte Schrift ist nur für die mitgelieferten da
            let used: Vec<ID> = used.iter().copied().chain(m.symbols).chain(m.emoji.iter().map(|e| e.0)).collect();
            usual(c, &used, db)
        })
    });
    Options { fontdb: m.db.clone(), font_resolver: FontResolver { select_font: FontResolver::default_font_selector(), select_fallback }, ..Default::default() }
}

fn within(known: &[(usize, usize)], c: char) -> bool {
    known.iter().any(|k| (k.0..=k.1).contains(&(c as usize)))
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
    let screen = egui::FontDefinitions::default();
    let mut emoji = vec![];
    for data in ["NotoEmoji-Regular", "emoji-icon-font"].iter().filter_map(|n| screen.font_data.get(*n)) {
        let mut data = (*data.font).as_ref().to_vec();
        let known = hide_latin(&mut data);
        emoji.extend(db.load_font_source(Source::Binary(Arc::new(data))).first().map(|id| (*id, known)));
    }
    Mixed { db: Arc::new(db), own, symbols, known, emoji }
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

    /// Jedes Emoji hat ein Zeichen aus einer Schrift, die sich ins PDF einbetten lässt, auch neben zusammengesetzten.
    #[test]
    fn joined_emoji_are_drawn_like_on_the_screen() {
        for (t, n) in [("Plan 😀 fertig", 13), ("Team \u{1F469}\u{200D}\u{1F469}\u{200D}\u{1F467} ok 😀", 13), ("👍\u{1F3FD} 1️\u{20E3} 2 ❤️", 7)] {
            let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"40\"><text x=\"5\" y=\"20\" font-family=\"Fira Sans\" font-weight=\"600\" font-size=\"14\">{t}</text></svg>");
            let (tree, mut out) = (crate::app::render::svg_tree(&svg).unwrap(), vec![]);
            fonts(tree.root(), &mut out);
            assert_eq!(out[0].len(), n, "{t}: {:?}", out[0]);
            assert!(!missing(tree.root()) && !out[0].iter().any(|f| f.contains("Color")), "{t}: {:?}", out[0]);
        }
        assert_eq!(super::one_by_one("\u{915}\u{94D}\u{200D}\u{937}"), "\u{915}\u{94D}\u{200D}\u{937}");
    }

    fn missing(g: &resvg::usvg::Group) -> bool {
        g.children().iter().any(|n| match n {
            Node::Group(g) => missing(g),
            Node::Text(t) => t.layouted().iter().flat_map(|s| &s.positioned_glyphs).any(|g| g.id.0 == 0),
            _ => false,
        })
    }

    fn one_sheet() -> crate::page::Sheets {
        crate::page::PageSetup::default().sheets((0.0, 0.0, 400.0, 200.0))
    }

    #[test]
    fn any_character_reaches_the_pdf() {
        for t in ["Plan 😀 fertig", "👍\u{1F3FD} \u{1F1E9}\u{1F1EA} 1️\u{20E3}", "日本語 \u{645}\u{631}\u{62D}\u{628}\u{627} ✓"] {
            let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"40\"><text x=\"5\" y=\"20\" font-size=\"14\">{t}</text></svg>");
            let pdf = crate::app::render::render_pdf_multi(&[(svg, one_sheet())]).unwrap_or_else(|e| panic!("{t}: {e}"));
            assert!(pdf.starts_with(b"%PDF"));
        }
    }

    /// Verkleinert auf 1 × 1 fänden Chrome und Edge schmale Buchstaben nicht.
    #[test]
    fn drawings_keep_their_size_in_the_pdf() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"200\"><text x=\"5\" y=\"20\" font-family=\"Fira Sans\" font-size=\"14\">Titel</text></svg>".to_string();
        // auch ein einzelnes Blatt: Ohne die Hülle lesen beide die Buchstaben untereinander
        for n in [1, 2] {
            let pdf = crate::app::render::render_pdf_multi(&vec![(svg.clone(), one_sheet()); n]).unwrap();
            let doc = lopdf::Document::load_mem(&pdf).unwrap();
            let forms: Vec<_> = doc.objects.values().filter_map(|o| o.as_stream().ok()?.dict.get(b"Matrix").ok()?.as_array().ok()).collect();
            assert_eq!((doc.get_pages().len(), forms.len()), (n, n));
            assert!(forms.iter().all(|m| m.iter().map(|v| v.as_float().unwrap()).eq([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])), "{forms:?}");
        }
    }

    #[test]
    fn latin_text_needs_no_other_fonts() {
        assert!(!super::needed("<text>Größe „2 €“ – fi…</text>"));
        assert!(super::needed("<text>fertig ✓</text>"));
    }
}

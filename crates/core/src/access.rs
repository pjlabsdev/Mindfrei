//! Barrierefreiheit: was Menschen mit Sehbehinderung oder Vorleseprogramm im Weg steht, wie die
//! Barrierefreiheitsprüfung in Word.

use crate::engine::{always, cmd, CommandSpec};
use crate::model::{Map, NodeId};
use crate::theme::parse_hex;
use ecolor::Color32;
use serde_json::json;

/// Art eines Fundes: Kennung, deutscher Name, was hilft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    /// Bild oder Formel ohne Alternativtext
    NoAlt,
    /// Schrift hebt sich zu wenig vom Grund ab
    Contrast,
    /// sehr kleine Schrift
    Small,
    /// Punkt ohne Inhalt, den ein Vorleseprogramm nennen könnte
    Empty,
}

impl Issue {
    pub const ALL: [Issue; 4] = [Issue::NoAlt, Issue::Contrast, Issue::Small, Issue::Empty];

    pub fn id(self) -> &'static str {
        match self {
            Issue::NoAlt => "noAlt",
            Issue::Contrast => "contrast",
            Issue::Small => "small",
            Issue::Empty => "empty",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Issue::NoAlt => "Bilder ohne Alternativtext",
            Issue::Contrast => "Schwer lesbare Farben",
            Issue::Small => "Sehr kleine Schrift",
            Issue::Empty => "Leere Punkte",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Issue::NoAlt => "Vorleseprogramme nennen statt des Bilds den Alternativtext. Er beschreibt in einem Satz, was zu sehen ist.",
            Issue::Contrast => "Schrift und Hintergrund liegen zu nah beieinander. Eine dunklere oder hellere Schriftfarbe hilft.",
            Issue::Small => "Schrift unter 9 Punkt ist auf Papier und Bildschirm schwer zu lesen.",
            Issue::Empty => "Ein Vorleseprogramm hat hier nichts zu sagen. Text ergänzen oder den Punkt löschen.",
        }
    }
}

/// Mindestens dieser Kontrast nach WCAG 2.1 (AA); für große Schrift genügt [`LARGE`].
pub const NORMAL: f32 = 4.5;
pub const LARGE: f32 = 3.0;
/// Kleinere Schrift (in Punkt) gilt als schwer lesbar
const SMALL: f32 = 9.0;

/// Genügt der Kontrast? Groß ist Schrift ab 18 pt, fette ab 14 pt.
pub fn readable(text: Color32, ground: Color32, pt: f32, bold: bool) -> bool {
    let large = pt >= 18.0 || bold && pt >= 14.0;
    crate::edraw::mode::contrast(text, ground) >= if large { LARGE } else { NORMAL }
}

/// Funde einer Seite in Leserichtung. Farben prüft das nur, wo Schrift und Füllung am Punkt selbst
/// stehen; die Farben des Designs kennt die Oberfläche.
pub fn check(m: &Map) -> Vec<(NodeId, Issue)> {
    let mut out = Vec::new();
    for id in m.preorder() {
        let n = &m.nodes[id];
        if n.image.is_some() && crate::imaging::alt(n).trim().is_empty() {
            out.push((id, Issue::NoAlt));
        }
        let color = |c: &Option<String>| c.as_deref().filter(|c| !crate::theme::is_no_color(Some(c))).and_then(parse_hex);
        if let (Some(t), Some(b)) = (color(&n.text_color), color(&n.background)) {
            if !n.text.trim().is_empty() && !readable(t, b, 12.0, n.bold) {
                out.push((id, Issue::Contrast));
            }
        }
        let pt = n.font_scale.map(|f| f * crate::model::base_font_size(m.depth(id)));
        let mut small = pt.is_some_and(|pt| pt < SMALL) && !n.text.trim().is_empty();
        let mut faint = false;
        if let Some(t) = &n.table {
            let fmt = crate::table::fmt_of(n);
            for (r, row) in t.iter().enumerate() {
                for (c, _) in row.iter().enumerate().filter(|(c, x)| !x.trim().is_empty() && fmt.span(r, *c).is_some()) {
                    let l = fmt.look(r, c, t.len(), row.len());
                    small |= l.size.is_some_and(|s| s < SMALL);
                    let rgb = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
                    faint |= l.color.zip(l.fill).is_some_and(|(a, b)| !readable(rgb(a), rgb(b), l.size.unwrap_or(crate::table::CELL_SIZE), l.bold));
                }
            }
        }
        if faint && out.last() != Some(&(id, Issue::Contrast)) {
            out.push((id, Issue::Contrast));
        }
        if small {
            out.push((id, Issue::Small));
        }
        let table = n.table.iter().flatten().flatten().any(|c| !c.trim().is_empty());
        if n.text.trim().is_empty() && n.image.is_none() && n.formula.is_none() && !table {
            out.push((id, Issue::Empty));
        }
    }
    out
}

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(query "inspect.accessibility", "Barrierefreiheit prüfen", ["Überprüfen", "Barrierefreiheit"], None, "{allPages?: bool (alle Seiten der Datei)} – Funde dieser Seite: {issues: [{kind: noAlt|contrast|small|empty, name, page (0-basiert), id, text}]}; Farben nur, wo Schrift- und Füllfarbe am Punkt gesetzt sind. Alternativtext setzt image.look {alt}", always, |s, p| {
        let all = p.get("allPages").and_then(serde_json::Value::as_bool).unwrap_or(false);
        let on = |(page, m): (usize, &Map)| check(m).into_iter().map(|(id, i)| json!({"kind": i.id(), "name": i.name(), "page": page, "id": id, "text": m.nodes[id].text})).collect::<Vec<_>>();
        Ok(json!({"issues": s.map.page_range(all).filter_map(|j| Some((j, s.map.page(j)?))).flat_map(on).collect::<Vec<_>>()}))
    })]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Node;

    #[test]
    fn missing_texts_and_faint_colors_are_found() {
        let mut m = Map::new("Mitte");
        let root = m.root;
        let mut add = |f: &dyn Fn(&mut Node)| {
            let id = m.add_child(root, "Punkt");
            f(&mut m.nodes[id]);
            id
        };
        let picture = add(&|n| n.image = Some("bild.png".to_string().into()));
        let named = add(&|n| {
            n.image = Some("bild.png".to_string().into());
            n.set_prop(crate::imaging::P_IMG_ALT, Some("Ein Baum"));
        });
        let faint = add(&|n| (n.text_color, n.background) = (Some("#cccccc".into()), Some("#ffffff".into())));
        let clear = add(&|n| (n.text_color, n.background) = (Some("#222222".into()), Some("#ffffff".into())));
        let empty = add(&|n| n.text.clear());
        let small = add(&|n| n.font_scale = Some(0.5));
        let got = check(&m);
        for (id, issue) in [(picture, Issue::NoAlt), (faint, Issue::Contrast), (empty, Issue::Empty), (small, Issue::Small)] {
            assert!(got.contains(&(id, issue)), "{got:?}");
        }
        // die Grenze gilt in Punkt, gleich auf welcher Ebene: 9,6 pt am Hauptast genügen
        m.nodes[small].font_scale = Some(0.6);
        assert!(!check(&m).contains(&(small, Issue::Small)));
        m.nodes[clear].table = Some(vec![vec!["a".into(), "b".into()]]);
        let mut f = crate::table::TableFmt { fills: vec![(0, 1, "#ffffff".into())], ..Default::default() };
        f.cells.insert((0, 1), crate::table::CellFmt { color: Some("#eeeeee".into()), size: Some(6.0), ..Default::default() });
        crate::table::set_fmt(&mut m.nodes[clear], f);
        let cells = check(&m);
        assert!(cells.contains(&(clear, Issue::Contrast)) && cells.contains(&(clear, Issue::Small)), "{cells:?}");
        assert!(got.len() == 4 && !got.iter().any(|g| g.0 == named || g.0 == clear));
    }

    #[test]
    fn large_text_needs_less_contrast() {
        let gray = Color32::from_gray(0x90);
        assert!(!readable(gray, Color32::WHITE, 12.0, false) && readable(gray, Color32::WHITE, 18.0, false) && readable(gray, Color32::WHITE, 14.0, true));
    }
}

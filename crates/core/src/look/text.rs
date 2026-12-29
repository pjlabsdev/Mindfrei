//! Unterstreichungsart und Zeichenabstand eines Themas.

use crate::engine::Result;
use crate::model::{Node, P_LETTER_SPACING, P_UNDERLINE};
use serde_json::{json, Value as Json};

/// Arten wie im Fenster „Schriftart“ von Word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Underline {
    #[default]
    Single,
    Words,
    Double,
    Thick,
    Dotted,
    Dashed,
    LongDash,
    DotDash,
    DotDotDash,
    Wavy,
}

use Underline::*;

impl Underline {
    pub const ALL: [Underline; 10] = [Words, Single, Double, Thick, Dotted, Dashed, LongDash, DotDash, DotDotDash, Wavy];

    /// Name in Datei und Befehlen
    pub fn id(self) -> &'static str {
        match self {
            Single => "single",
            Words => "words",
            Double => "double",
            Thick => "thick",
            Dotted => "dotted",
            Dashed => "dashed",
            LongDash => "longDash",
            DotDash => "dotDash",
            DotDotDash => "dotDotDash",
            Wavy => "wavy",
        }
    }

    pub fn from_id(id: &str) -> Option<Underline> {
        Underline::ALL.into_iter().find(|u| u.id() == id)
    }

    /// Nächstliegende Art für `text-decoration-style`; `None` = einfache Linie.
    pub fn css(self) -> Option<&'static str> {
        match self {
            Single | Words | Thick => None,
            Double => Some("double"),
            Dotted => Some("dotted"),
            Dashed | LongDash | DotDash | DotDotDash => Some("dashed"),
            Wavy => Some("wavy"),
        }
    }
}

/// Linie unter dem Text; `None`, wenn das Thema nicht unterstrichen ist.
pub fn underline(n: &Node) -> Option<Underline> {
    n.underline.then(|| n.prop(P_UNDERLINE).and_then(Underline::from_id).unwrap_or_default())
}

pub fn set_underline(n: &mut Node, u: Option<Underline>) {
    n.underline = u.is_some();
    n.set_prop(P_UNDERLINE, u.filter(|u| *u != Single).map(Underline::id));
}

/// Angabe für Befehle: `true`, `false` oder der Name der Art.
pub fn underline_json(u: Option<Underline>) -> Json {
    match u {
        None => json!(false),
        Some(Single) => json!(true),
        Some(u) => json!(u.id()),
    }
}

pub fn underline_param(v: &Json) -> Result<Option<Underline>> {
    match v {
        Json::Null | Json::Bool(false) => Ok(None),
        Json::Bool(true) => Ok(Some(Single)),
        Json::String(s) => Underline::from_id(s).map(Some).ok_or_else(|| format!("unbekannte Unterstreichung „{s}“")),
        _ => Err("`underline` muss true, false oder der Name einer Art sein".into()),
    }
}

/// Zusätzlicher Abstand zwischen zwei Zeichen in Punkt
pub const LETTER_SPACING: std::ops::RangeInclusive<f32> = -10.0..=100.0;

pub fn letter_spacing(n: &Node) -> f32 {
    n.prop_f32(P_LETTER_SPACING).filter(|v| v.is_finite()).map_or(0.0, |v| v.clamp(*LETTER_SPACING.start(), *LETTER_SPACING.end()))
}

pub fn set_letter_spacing(n: &mut Node, pt: f32) {
    let v = (pt * 100.0).round() / 100.0;
    n.set_prop(P_LETTER_SPACING, (v != 0.0).then(|| v.to_string()).as_deref());
}

pub fn letter_spacing_param(v: &Json) -> Result<f32> {
    if v.is_null() {
        return Ok(0.0);
    }
    v.as_f64().map(|x| x as f32).filter(|x| LETTER_SPACING.contains(x)).ok_or_else(|| "Zeichenabstand von -10 bis 100 Punkt".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;
    use crate::model::Map;

    #[test]
    fn underline_and_spacing_survive_file_copy_and_clear() {
        let mut m = Map::new("Mitte");
        let [a, b] = ["A", "B"].map(|t| m.add_child(m.root, t));
        let mut s = Session::new(m);
        for u in Underline::ALL {
            s.execute("node.font", json!({"id": a, "underline": u.id(), "letterSpacing": 1.5})).unwrap();
            let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
            let n = &back.nodes[back.nodes[back.root].children[0]];
            assert_eq!((underline(n), letter_spacing(n)), (Some(u), 1.5));
        }
        let look = |s: &Session, id| (underline(&s.map.nodes[id]), letter_spacing(&s.map.nodes[id]));
        s.execute("format.copyFrom", json!({"id": b, "from": a})).unwrap();
        assert_eq!(look(&s, b), (Some(Wavy), 1.5));
        // die Schaltfläche „Unterstrichen“ kennt nur ein und aus
        s.execute("node.font", json!({"id": b, "underline": false})).unwrap();
        s.execute("node.font", json!({"id": b, "underline": true, "letterSpacing": null})).unwrap();
        assert_eq!(look(&s, b), (Some(Single), 0.0));
        assert!(s.map.nodes[b].prop(P_UNDERLINE).is_none());
        let html = crate::engine::outline_html(&[crate::engine::Clip::copy(crate::engine::subtree(&s.map, s.map.root))]).unwrap();
        assert!(html.contains("<span style=\"letter-spacing:1.5pt\"><u style=\"text-decoration-style:wavy\">A</u></span>"), "{html}");
        s.execute("format.clear", json!({"id": a})).unwrap();
        assert_eq!(look(&s, a), (None, 0.0));
        for bad in [json!({"underline": "zickzack"}), json!({"underline": 2}), json!({"letterSpacing": 500}), json!({"letterSpacing": "weit"})] {
            let mut p = bad.clone();
            p["id"] = json!(a);
            assert!(s.execute("node.font", p).is_err(), "{bad}");
        }
    }
}

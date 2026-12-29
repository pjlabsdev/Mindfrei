//! Linien, Großbuchstaben und Zeichenabstand eines Themas.

use crate::engine::Result;
use crate::model::{Node, P_CAPS, P_LETTER_SPACING, P_STRIKE, P_UNDERLINE};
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

/// Linie durch den Text
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    Single,
    Double,
}

/// `None`, wenn das Thema nicht durchgestrichen ist.
pub fn strike(n: &Node) -> Option<Strike> {
    n.strike.then(|| if n.prop(P_STRIKE) == Some("double") { Strike::Double } else { Strike::Single })
}

pub fn set_strike(n: &mut Node, s: Option<Strike>) {
    n.strike = s.is_some();
    n.set_prop(P_STRIKE, (s == Some(Strike::Double)).then_some("double"));
}

/// Angabe für Befehle: `true`, `false` oder `double`.
pub fn strike_json(s: Option<Strike>) -> Json {
    match s {
        Some(Strike::Double) => json!("double"),
        s => json!(s.is_some()),
    }
}

pub fn strike_param(v: &Json) -> Result<Option<Strike>> {
    match v {
        Json::Null | Json::Bool(false) => Ok(None),
        Json::Bool(true) => Ok(Some(Strike::Single)),
        Json::String(s) if s == "single" => Ok(Some(Strike::Single)),
        Json::String(s) if s == "double" => Ok(Some(Strike::Double)),
        _ => Err("`strike` muss true, false, single oder double sein".into()),
    }
}

/// Kleinbuchstaben als Großbuchstaben zeigen, ohne den Text zu ändern
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Caps {
    /// Kapitälchen: Kleinbuchstaben werden zu kleineren Großbuchstaben
    Small,
    All,
}

impl Caps {
    /// Größe der Kapitälchen im Verhältnis zur Schrift, wie in Word
    pub const SMALL: f32 = 0.8;

    pub fn id(self) -> &'static str {
        match self {
            Caps::Small => "small",
            Caps::All => "all",
        }
    }

    pub fn from_id(id: &str) -> Option<Caps> {
        [Caps::Small, Caps::All].into_iter().find(|c| c.id() == id)
    }

    /// Gezeigter Text in Stücken; `true` = in kleinerer Schrift. Aus jedem Zeichen wird genau eines,
    /// damit Schreibmarke und Auswahl stimmen: „ß“ bleibt deshalb wie in Word stehen.
    pub fn pieces(self, text: &str) -> Vec<(String, bool)> {
        let mut out: Vec<(String, bool)> = Vec::new();
        for c in text.chars() {
            let mut up = c.to_uppercase();
            let shown = up.next().filter(|_| up.next().is_none()).unwrap_or(c);
            let small = self == Caps::Small && c.is_lowercase();
            match out.last_mut() {
                Some(p) if p.1 == small => p.0.push(shown),
                _ => out.push((shown.into(), small)),
            }
        }
        out
    }
}

pub fn caps(n: &Node) -> Option<Caps> {
    n.prop(P_CAPS).and_then(Caps::from_id)
}

pub fn set_caps(n: &mut Node, c: Option<Caps>) {
    n.set_prop(P_CAPS, c.map(Caps::id));
}

pub fn caps_param(v: &Json) -> Result<Option<Caps>> {
    match v.as_str() {
        None if v.is_null() => Ok(None),
        Some("none") => Ok(None),
        s => s.and_then(Caps::from_id).map(Some).ok_or_else(|| "`caps` muss small, all oder null sein".into()),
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
    fn caps_and_double_strike_survive_file_copy_and_clear() {
        let mut m = Map::new("Mitte");
        let [a, b] = ["Straße x", "B"].map(|t| m.add_child(m.root, t));
        let mut s = Session::new(m);
        let look = |n: &Node| (caps(n), strike(n));
        for c in [Caps::Small, Caps::All] {
            s.execute("node.font", json!({"id": a, "caps": c.id(), "strike": "double"})).unwrap();
            let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
            let n = &back.nodes[back.nodes[back.root].children[0]];
            assert_eq!((look(n), n.text.as_str()), ((Some(c), Some(Strike::Double)), "Straße x"));
        }
        s.execute("format.copyFrom", json!({"id": b, "from": a})).unwrap();
        assert_eq!(look(&s.map.nodes[b]), (Some(Caps::All), Some(Strike::Double)));
        let html = crate::engine::outline_html(&[crate::engine::Clip::copy(crate::engine::subtree(&s.map, s.map.root))]).unwrap();
        assert!(html.contains("<span style=\"text-transform:uppercase\"><s style=\"text-decoration-style:double;text-line-through:double\">Straße x</s></span>"), "{html}");
        // die Schaltfläche „Durchgestrichen“ kennt nur ein und aus
        s.execute("node.font", json!({"id": b, "strike": true, "caps": null})).unwrap();
        assert_eq!(look(&s.map.nodes[b]), (None, Some(Strike::Single)));
        assert!(s.map.nodes[b].prop(P_STRIKE).is_none());
        s.execute("format.clear", json!({"id": a})).unwrap();
        assert_eq!(look(&s.map.nodes[a]), (None, None));
        for bad in [json!({"id": a, "caps": "groß"}), json!({"id": a, "caps": true}), json!({"id": a, "strike": "dreifach"})] {
            assert!(s.execute("node.font", bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn caps_keep_one_letter_for_each() {
        let own = |v: &[(&str, bool)]| v.iter().map(|(t, s)| (t.to_string(), *s)).collect::<Vec<_>>();
        assert_eq!(Caps::Small.pieces("Große ıd 1a"), own(&[("G", false), ("ROßE", true), (" ", false), ("ID", true), (" 1", false), ("A", true)]));
        assert_eq!(Caps::All.pieces("Große ŉ"), own(&[("GROßE ŉ", false)]));
        assert!(Caps::All.pieces("").is_empty());
    }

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

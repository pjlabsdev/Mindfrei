//! Rahmenlinien einer Zelle aus ihren HTML-Angaben (`border`, `border-top`, `border-left-color` …).

use super::look::ground;
use crate::table::{Line, LineKind, Sides};

const SIDES: [&str; 4] = ["top", "bottom", "left", "right"];

#[derive(Clone, Default)]
struct Side {
    kind: Option<LineKind>,
    width: Option<f32>,
    color: Option<String>,
}

fn kind(v: &str) -> Option<LineKind> {
    Some(match v {
        "none" | "hidden" => LineKind::None,
        "solid" | "inset" | "outset" | "groove" | "ridge" => LineKind::Solid,
        "dashed" | "dot-dash" | "dot-dot-dash" => LineKind::Dashed,
        "dotted" | "hairline" => LineKind::Dotted,
        "double" => LineKind::Double,
        _ => return None,
    })
}

/// Breite in Punkt.
fn width(v: &str) -> Option<f32> {
    let n = |unit: &str| v.strip_suffix(unit)?.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.0);
    match v {
        "0" => Some(0.0),
        "thin" => Some(0.75),
        "medium" => Some(2.25),
        "thick" => Some(3.75),
        _ => n("pt").or_else(|| Some(n("px")? * 0.75)).or_else(|| Some(n("cm")? * 72.0 / 2.54)).or_else(|| Some(n("in")? * 72.0)),
    }
}

/// Wörter eines Werts; `rgb(1, 2, 3)` ist eines.
fn words(v: &str) -> Vec<String> {
    let mut depth = 0;
    let mut out = vec![String::new()];
    for c in v.chars() {
        depth += i32::from(c == '(') - i32::from(c == ')');
        match out.last_mut() {
            Some(w) if depth > 0 || !c.is_whitespace() => w.push(c),
            _ => out.push(String::new()),
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

impl Side {
    fn set(&mut self, word: &str) {
        if let Some(k) = kind(word) {
            self.kind = Some(k);
        } else if let Some(w) = width(word) {
            self.width = Some(w);
        } else {
            // „windowtext“ und „currentcolor“ sind die Schriftfarbe
            self.color = ground(word);
        }
    }

    fn line(self) -> Option<Line> {
        Some(match self.kind? {
            LineKind::None => Line::none(),
            _ if self.width == Some(0.0) => Line::none(),
            k => Line::new(k, self.width.unwrap_or(2.25), self.color.as_deref().unwrap_or("#000000")),
        })
    }
}

/// Die vier Seiten aus den Angaben in ihrer Reihenfolge; spätere gehen vor.
pub(super) fn sides(style: &str) -> Sides {
    let mut out: [Side; 4] = Default::default();
    for (key, v) in style.split(';').filter_map(|d| d.split_once(':')) {
        let (key, v) = (key.trim().to_ascii_lowercase(), v.replace("!important", "").to_ascii_lowercase());
        let Some(rest) = key.strip_prefix("border") else { continue };
        let words = words(&v);
        let parts: Vec<&str> = rest.split('-').skip(1).collect();
        match parts[..] {
            // die Kurzform setzt auch zurück, was darin nicht steht
            [] => {
                let mut one = Side { kind: Some(LineKind::None), ..Default::default() };
                words.iter().for_each(|w| one.set(w));
                out.fill(one);
            }
            ["style" | "width" | "color"] => {
                for (k, side) in out.iter_mut().enumerate() {
                    // oben, rechts, unten, links; was fehlt, gilt wie gegenüber
                    let order: &[usize] = [&[0][..], &[2, 0], &[3, 1, 0], &[1, 0]][k];
                    if let Some(w) = order.iter().find_map(|i| words.get(*i)) {
                        side.set(w);
                    }
                }
            }
            [side, ref what @ ..] => {
                let Some(k) = SIDES.iter().position(|s| *s == side) else { continue };
                match what {
                    [] => {
                        out[k] = Side { kind: Some(LineKind::None), ..Default::default() };
                        words.iter().for_each(|w| out[k].set(w));
                    }
                    ["style" | "width" | "color"] => words.iter().for_each(|w| out[k].set(w)),
                    _ => {}
                }
            }
        }
    }
    out.map(Side::line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borders_as_programs_write_them() {
        let l = |k, w, c: &str| Some(Line::new(k, w, c));
        // Word
        let [top, bottom, left, right] = sides("width:5cm;border:solid windowtext 1.0pt;border-left:none;mso-border-alt:solid windowtext .5pt");
        assert_eq!((top.clone(), bottom, right), (l(LineKind::Solid, 1.0, "#000000"), top.clone(), top));
        assert_eq!(left, Some(Line::none()));
        // Excel
        let [top, bottom, ..] = sides("border:none;border-top:none;border-bottom:2.0pt double red");
        assert_eq!((top, bottom), (Some(Line::none()), l(LineKind::Double, 2.0, "#ff0000")));
        // Browser
        let [top, bottom, left, right] = sides("border-width: 1px 2px 4px; border-style: solid; border-color: rgb(1, 2, 3)");
        assert_eq!([top, right, bottom, left].map(|l| l.map(|l| (l.width, l.color))), [0.75, 1.5, 3.0, 1.5].map(|w| Some((w, "#010203".to_string()))));
        // LibreOffice, und Unsinn stört nicht
        assert_eq!(sides("border-top: 1px dotted #ff0000; border-radius: 3px; border-collapse: collapse; border-top-left-radius: 1px")[0], l(LineKind::Dotted, 0.75, "#ff0000"));
        assert_eq!(sides("border-width:;border:;border-;border-top").iter().filter(|s| s.as_ref().is_some_and(|l| l.kind != LineKind::None)).count(), 0);
        assert_eq!(sides("color:red"), Sides::default());
    }
}

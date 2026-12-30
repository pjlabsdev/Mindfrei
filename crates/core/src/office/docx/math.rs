//! Formel eines Punkts als Word-Formel, die sich dort weiter bearbeiten lässt.

use super::*;
use crate::formula::{parse, Math};

/// Tiefer verschachtelte Klammern und Summen stehen als einfache Zeichen da.
const DEEPEST: usize = 20;
/// Ein leeres Feld zeigte Word als gestricheltes Kästchen.
const NOTHING: &str = "\u{200B}";
const PAIRS: [(&str, &str); 6] = [("(", ")"), ("[", "]"), ("{", "}"), ("⟨", "⟩"), ("⌊", "⌋"), ("⌈", "⌉")];

/// Absatzinhalt mit der Formel; `None`, wenn Mindfrei sie selbst nicht lesen kann.
pub(super) fn paragraph(tex: &str) -> Option<String> {
    let inner = one(&parse(tex).ok()?, 0);
    (!inner.is_empty()).then(|| format!("<m:oMathPara><m:oMathParaPr><m:jc m:val=\"left\"/></m:oMathParaPr><m:oMath>{inner}</m:oMath></m:oMathPara>"))
}

fn text(t: &str, italic: bool) -> String {
    if t.is_empty() {
        return String::new();
    }
    let style = if italic { "" } else { "<m:rPr><m:sty m:val=\"p\"/></m:rPr>" };
    format!("<m:r>{style}<w:rPr><w:rFonts w:ascii=\"Cambria Math\" w:hAnsi=\"Cambria Math\"/></w:rPr><m:t xml:space=\"preserve\">{}</m:t></m:r>", x(t))
}

/// Feld einer Struktur, nie leer.
fn field(tag: &str, inner: String) -> String {
    format!("<m:{tag}>{}</m:{tag}>", if inner.is_empty() { text(NOTHING, false) } else { inner })
}

fn one(m: &Math, depth: usize) -> String {
    match m {
        Math::Row(v) => row(v, depth),
        Math::Text(t, italic) => text(t, *italic),
        Math::Frac(a, b) => format!("<m:f>{}{}</m:f>", field("num", one(a, depth)), field("den", one(b, depth))),
        Math::Sqrt(a) => format!("<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/>{}</m:rad>", field("e", one(a, depth))),
        Math::Scripts { base, sub: Some(s), sup: None } if matches!(&**base, Math::Text(t, false) if ["lim", "max", "min"].contains(&t.as_str())) => {
            format!("<m:limLow>{}{}</m:limLow>", field("e", one(base, depth)), field("lim", one(s, depth)))
        }
        Math::Scripts { base, sub, sup } => scripts(one(base, depth), (sub.as_deref(), sup.as_deref()), depth),
        Math::Big { .. } => row(std::slice::from_ref(m), depth),
    }
}

fn scripts(base: String, (sub, sup): (Option<&Math>, Option<&Math>), depth: usize) -> String {
    let e = field("e", base);
    let part = |tag: &str, m: &Math| field(tag, one(m, depth));
    match (sub, sup) {
        (Some(a), Some(b)) => format!("<m:sSubSup>{e}{}{}</m:sSubSup>", part("sub", a), part("sup", b)),
        (Some(a), None) => format!("<m:sSub>{e}{}</m:sSub>", part("sub", a)),
        (None, Some(b)) => format!("<m:sSup>{e}{}</m:sSup>", part("sup", b)),
        (None, None) => e,
    }
}

/// Zeichen eines Teils ohne das, was hoch oder tief daran steht: „)“ auch in „)²“.
fn sign(m: &Math) -> &str {
    match m {
        Math::Text(t, false) => t,
        Math::Scripts { base, .. } => match &**base {
            Math::Text(t, false) => t,
            _ => "",
        },
        _ => "",
    }
}

/// Klammern um `v[i..=j]`, wenn dort eine aufgeht und ihr Gegenstück folgt.
fn brackets(v: &[Math], i: usize) -> Option<(usize, (&'static str, &'static str))> {
    let Math::Text(t, false) = &v[i] else { return None };
    let pair = PAIRS.into_iter().find(|p| p.0 == t)?;
    let mut open = 0;
    for (j, m) in v.iter().enumerate().skip(i) {
        let s = sign(m);
        open += i32::from(s == pair.0) - i32::from(s == pair.1);
        if open == 0 {
            return Some((j, pair));
        }
    }
    None
}

/// Ende dessen, worüber summiert oder integriert wird: bis zum nächsten Vergleich oder „dx“, bei
/// Summen bis zum nächsten Plus.
fn operand(v: &[Math], from: usize, integral: bool) -> usize {
    let mut i = from;
    while i < v.len() {
        let s = sign(&v[i]);
        let relation = !s.is_empty() && "=<>≤≥≠≈≡∼∝→←⇒⇐⇔↔↦∈∉⊂⊆⊃,;".contains(s);
        if relation || !integral && i > from && ["+", "−", "±", "∓"].contains(&s) {
            break;
        }
        // „dx“ schließt das Integral ab
        let done = integral && matches!(&v[i], Math::Text(t, true) if t.chars().rev().nth(1) == Some('d'));
        i = brackets(v, i).map_or(i, |b| b.0) + 1;
        if done {
            break;
        }
    }
    i
}

fn row(v: &[Math], depth: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < v.len() {
        let inner = |part: &[Math]| if depth < DEEPEST { row(part, depth + 1) } else { String::new() };
        // Exponent vor der Wurzel, wie `\sqrt[3]{x}` ihn ergibt
        if let (Math::Scripts { base, sub: None, sup: Some(d) }, Some(Math::Sqrt(e))) = (&v[i], v.get(i + 1)) {
            if matches!(&**base, Math::Text(t, _) if t.is_empty()) {
                out.push_str(&format!("<m:rad>{}{}</m:rad>", field("deg", one(d, depth)), field("e", one(e, depth))));
                i += 2;
                continue;
            }
        }
        if let Some((j, (a, b))) = brackets(v, i).filter(|_| depth < DEEPEST) {
            let d = format!("<m:d><m:dPr><m:begChr m:val=\"{a}\"/><m:endChr m:val=\"{b}\"/></m:dPr>{}</m:d>", field("e", inner(&v[i + 1..j])));
            out.push_str(&match &v[j] {
                Math::Scripts { sub, sup, .. } => scripts(d, (sub.as_deref(), sup.as_deref()), depth),
                _ => d,
            });
            i = j + 1;
            continue;
        }
        if let Math::Big { op, sub, sup } = &v[i] {
            let integral = ["∫", "∬", "∮"].contains(&op.as_str());
            let end = if depth < DEEPEST { operand(v, i + 1, integral) } else { i + 1 };
            let limit = |tag: &str, m: &Option<Box<Math>>| m.as_ref().map_or_else(|| format!("<m:{tag}/>"), |m| field(tag, one(m, depth)));
            let hide = |tag: &str, m: &Option<Box<Math>>| if m.is_none() { format!("<m:{tag} m:val=\"1\"/>") } else { String::new() };
            out.push_str(&format!(
                "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{}\"/>{}{}</m:naryPr>{}{}{}</m:nary>",
                x(op),
                if integral { "subSup" } else { "undOvr" },
                hide("subHide", sub),
                hide("supHide", sup),
                limit("sub", sub),
                limit("sup", sup),
                field("e", inner(&v[i + 1..end]))
            ));
            i = end;
            continue;
        }
        out.push_str(&one(&v[i], depth));
        i += 1;
    }
    out
}

//! Word-Formeln lesen: als Formel am Thema, im laufenden Text als lesbare Zeichen.

use super::*;

/// Große Operatoren und ihre Namen in der Schreibweise der Formeln.
const BIG: [(&str, &str); 7] = [("∑", "sum"), ("∏", "prod"), ("∫", "int"), ("∬", "iint"), ("∮", "oint"), ("⋃", "bigcup"), ("⋂", "bigcap")];

/// Formel in TeX-Schreibweise und als Text; ohne sie, wenn Mindfrei etwas darin nicht darstellen kann.
pub(super) fn read(e: &El) -> (Option<String>, String) {
    let tex = all(e).trim().to_string();
    if !tex.is_empty() && crate::formula::parse(&tex).is_ok() {
        let text = crate::formula::to_text(&tex);
        return (Some(tex), text);
    }
    (None, e.all_text().replace('\u{200B}', ""))
}

fn all(e: &El) -> String {
    e.children.iter().map(|c| crate::model::deep(|| tex(c))).collect()
}

fn text(e: &El) -> String {
    let t: String = e.children.iter().filter(|c| c.local() == "t").map(El::all_text).collect::<String>().replace('\u{200B}', "");
    let upright = e.child("rPr").is_some_and(|p| p.child("nor").is_some() || p.child("sty").and_then(|s| s.attr("val")) == Some("p"));
    if upright && t.chars().any(char::is_alphabetic) && !t.contains(['\\', '{', '}', '^', '_', '$']) {
        return format!("\\text{{{t}}}");
    }
    t.chars()
        .filter(|c| !matches!(c, '\\' | '^'))
        .map(|c| match c {
            '{' | '}' | '_' => format!("\\{c}"),
            // in einer Formel zählt ein Leerzeichen sonst nicht
            ' ' => "\\ ".into(),
            c => c.to_string(),
        })
        .collect()
}

fn tex(e: &El) -> String {
    let part = |k: &str| e.child(k).map(all).unwrap_or_default();
    let set = |sign: char, t: String| if t.is_empty() { t } else { format!("{sign}{{{t}}}") };
    let value = |props: &str, k: &str| e.child(props).and_then(|p| p.child(k)).map(|c| c.attr("val").unwrap_or_default().to_string());
    match e.local() {
        "r" => text(e),
        "f" => format!("\\frac{{{}}}{{{}}}", part("num"), part("den")),
        "rad" => match part("deg") {
            d if d.is_empty() || d.contains(']') => format!("\\sqrt{{{}}}", part("e")),
            d => format!("\\sqrt[{d}]{{{}}}", part("e")),
        },
        "sSub" | "sSup" | "sSubSup" | "nary" | "limLow" | "limUpp" | "sPre" => {
            let low = part(if e.local() == "limLow" { "lim" } else { "sub" });
            let high = part(if e.local() == "limUpp" { "lim" } else { "sup" });
            let limits = set('_', low) + &set('^', high);
            match e.local() {
                "nary" => {
                    let sign = value("naryPr", "chr").unwrap_or_else(|| "∫".into());
                    let op = BIG.iter().find(|b| b.0 == sign).map_or(sign, |b| format!("\\{}", b.1));
                    format!("{op}{limits} {}", part("e"))
                }
                "sPre" => format!("{{}}{limits}{}", part("e")),
                _ => format!("{{{}}}{limits}", part("e")),
            }
        }
        "d" => {
            let sign = |k: &str, usual: &str| value("dPr", k).unwrap_or_else(|| usual.into()).replace('{', "\\{").replace('}', "\\}");
            let parts: Vec<String> = e.children.iter().filter(|c| c.local() == "e").map(all).collect();
            sign("begChr", "(") + &parts.join(&sign("sepChr", "|")) + &sign("endChr", ")")
        }
        "func" => format!("{} {}", part("fName"), part("e")),
        "m" => e.children.iter().filter(|c| c.local() == "mr").map(|r| r.children.iter().map(all).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join("; "),
        "eqArr" => e.children.iter().filter(|c| c.local() == "e").map(all).collect::<Vec<_>>().join("; "),
        // Eigenschaften, gelöschter Text
        k if k.ends_with("Pr") || matches!(k, "del" | "moveFrom") => String::new(),
        _ => all(e),
    }
}

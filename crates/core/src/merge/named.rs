//! Listen am Hauptthema zusammenführen: Quellen, Ansichten, Regeln, Summen, Dokumenteigenschaften.
//! Sie stehen als JSON in je einer Angabe. Legen zwei Personen je einen Eintrag an, bleiben beide.

use super::*;
use serde_json::Value as Json;

const LISTS: [&str; 5] = [crate::sources::P_SOURCES, crate::views::P_VIEWS, crate::rules::P_RULES, crate::rollup::P_SUMS, crate::props::P_DOC];

/// Führt diese Angaben in `out` zusammen. Liefert, welche erledigt sind und ob sich etwas änderte.
pub(super) fn merge(out: &mut Node, mine: &Node, base: Option<&Node>, theirs: &Node, newer: bool) -> (Vec<&'static str>, bool) {
    let (mut done, mut changed) = (Vec::new(), false);
    for k in LISTS {
        let (m, t) = (mine.prop(k), theirs.prop(k));
        if m == t {
            continue;
        }
        let read = |t: Option<&str>| t.map_or(Some(Json::Null), |t| serde_json::from_str::<Json>(t).ok());
        // unlesbar: wie jede andere Angabe behandeln
        let (Some(a), Some(b)) = (read(m), read(t)) else { continue };
        let old = base.and_then(|b| read(b.prop(k)));
        let all = value(old.as_ref(), &a, &b, newer);
        done.push(k);
        if all == a {
            continue;
        }
        // gleicher Inhalt behält seine Schreibweise, sonst gälte er als geändert
        let text = if all == b { t.map(str::to_string) } else { Some(all.to_string()) };
        out.set_prop(k, text.as_deref());
        changed = true;
    }
    (done, changed)
}

fn value(base: Option<&Json>, mine: &Json, theirs: &Json, newer: bool) -> Json {
    // eine fehlende Liste ist eine leere
    let blank = |v: &Json, like: &Json| if v.is_null() && like.is_array() { Json::Array(Vec::new()) } else if v.is_null() && like.is_object() { Json::Object(Default::default()) } else { v.clone() };
    let (m, t) = (blank(mine, theirs), blank(theirs, mine));
    let b = base.map(|b| blank(b, &m));
    let all = match (&m, &t) {
        (Json::Array(m), Json::Array(t)) => {
            let b = b.as_ref().and_then(Json::as_array).map(Vec::as_slice);
            Json::Array(list::entries(b, m, t, newer, name))
        }
        (Json::Object(x), Json::Object(y)) => {
            let mut out = serde_json::Map::new();
            for k in x.keys().chain(y.keys()) {
                let v = value(b.as_ref().map(|b| &b[k.as_str()]), &m[k.as_str()], &t[k.as_str()], newer);
                if !v.is_null() {
                    out.insert(k.clone(), v);
                }
            }
            Json::Object(out)
        }
        _ => return if takes_theirs(b.as_ref(), &m, &t, newer) { t } else { m },
    };
    let empty = |v: &Json| v.as_array().is_some_and(Vec::is_empty) || v.as_object().is_some_and(serde_json::Map::is_empty);
    match empty(&all) && (mine.is_null() || theirs.is_null()) {
        // „fehlt“ und „leer“ heißt dasselbe: Es bleibt die Schreibweise, sonst gälte die Datei als geändert
        true if empty(mine) || empty(theirs) => if takes_theirs(base, mine, theirs, newer) { theirs.clone() } else { mine.clone() },
        true => Json::Null,
        false => all,
    }
}

/// Woran ein Eintrag zu erkennen ist: Schlüssel der Quelle, sonst der Name, sonst seine Bedingung.
fn name(v: &Json) -> String {
    let text = |k: &str| v.get(k).and_then(Json::as_str).filter(|t| !t.is_empty()).map(str::to_string);
    text("key").or_else(|| text("name")).unwrap_or_else(|| v.get("when").unwrap_or(&v["how"]).to_string())
}

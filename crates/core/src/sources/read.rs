//! Quellen aus BibTeX, RIS und CSL-JSON lesen.

use super::Source;
use serde_json::Value as Json;

/// Dateiendungen, die Mindfrei als Quellen liest.
pub const FORMATS: [&str; 5] = ["bib", "bibtex", "ris", "json", "txt"];

/// Erkennt das Format am Inhalt. Einträge ohne Titel fehlen im Ergebnis.
pub fn parse(text: &str) -> Result<Vec<Source>, String> {
    let t = text.trim_start_matches('\u{feff}').trim();
    let list = if t.starts_with(['[', '{']) {
        csl(t)?
    } else if t.lines().any(|l| l.starts_with("TY  -")) {
        ris(t)
    } else if t.contains('@') {
        bibtex(t)
    } else {
        Vec::new()
    };
    let list: Vec<Source> = list.into_iter().filter_map(|s| s.tidy().ok()).collect();
    if list.is_empty() { Err("Darin stehen keine Quellen, die Mindfrei lesen kann (BibTeX, RIS oder CSL-JSON)".into()) } else { Ok(list) }
}

/// Namen aus einem Feld: „Müller, Hans; Maier, Eva“ oder „Hans Müller“.
pub(super) fn names(t: &str) -> Vec<String> {
    let parts: Vec<&str> = if t.contains(';') { t.split(';').collect() } else { t.split(" and ").collect() };
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

fn year_of(t: &str) -> String {
    let digits: Vec<char> = t.chars().collect();
    digits.windows(4).find(|w| w.iter().all(char::is_ascii_digit)).map(|w| w.iter().collect()).unwrap_or_else(|| t.trim().to_string())
}

// ---------- CSL-JSON ----------

fn csl(t: &str) -> Result<Vec<Source>, String> {
    let v: Json = serde_json::from_str(t).map_err(|e| format!("kein gültiges JSON ({e})"))?;
    let list = v.get("items").unwrap_or(&v);
    let one = std::slice::from_ref(list);
    Ok(list.as_array().map_or(one, Vec::as_slice).iter().map(csl_item).collect())
}

fn csl_item(v: &Json) -> Source {
    let text = |k: &str| match v.get(k) {
        Some(Json::String(s)) => plain(s),
        Some(Json::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let people = |k: &str| -> Vec<String> {
        let name = |p: &Json| {
            let part = |k: &str| p.get(k).and_then(Json::as_str).unwrap_or_default().trim().to_string();
            let (family, given, whole) = (part("family"), part("given"), part("literal"));
            let family = [part("non-dropping-particle"), family].join(" ").trim().to_string();
            if !whole.is_empty() { whole } else if given.is_empty() { family } else { format!("{family}, {given}") }
        };
        v.get(k).and_then(Json::as_array).into_iter().flatten().map(name).collect()
    };
    let date = |k: &str| -> Vec<String> {
        let d = v.get(k);
        let parts = d.and_then(|d| d["date-parts"][0].as_array()).into_iter().flatten().map(|x| x.as_str().map_or_else(|| x.to_string(), String::from)).collect::<Vec<_>>();
        if parts.is_empty() { d.and_then(|d| d["raw"].as_str().or(d["literal"].as_str())).map(year_of).into_iter().collect() } else { parts }
    };
    let accessed = match date("accessed").as_slice() {
        [y, m, d] => format!("{y:0>4}-{m:0>2}-{d:0>2}"),
        _ => String::new(),
    };
    let kind = match text("type").as_str() {
        "book" => "book",
        "chapter" | "entry-encyclopedia" | "entry-dictionary" | "entry" => "chapter",
        "article-journal" | "article-magazine" | "article-newspaper" | "article" | "review" => "article",
        "webpage" | "post" | "post-weblog" => "web",
        "thesis" => "thesis",
        "report" => "report",
        "paper-conference" => "conference",
        _ => "other",
    };
    Source {
        key: text("id"),
        kind: kind.into(),
        authors: people("author"),
        editors: people("editor"),
        title: text("title"),
        year: date("issued").into_iter().next().unwrap_or_default(),
        container: text("container-title"),
        publisher: text("publisher"),
        place: text("publisher-place"),
        edition: text("edition"),
        volume: text("volume"),
        issue: text("issue"),
        pages: text("page"),
        doi: text("DOI"),
        url: text("URL"),
        accessed,
    }
}

/// CSL erlaubt Auszeichnung wie `<i>` im Titel.
fn plain(t: &str) -> String {
    let mut out = t.to_string();
    for tag in ["i", "b", "sup", "sub", "span"] {
        out = out.replace(&format!("<{tag}>"), "").replace(&format!("</{tag}>"), "");
    }
    out
}

// ---------- RIS ----------

fn ris(t: &str) -> Vec<Source> {
    let mut out = Vec::new();
    let mut s = Source::default();
    let mut first_page = String::new();
    for l in t.lines() {
        let Some((tag, v)) = l.split_once("  -") else { continue };
        let v = v.trim().to_string();
        match tag.trim() {
            "TY" => {
                (s, first_page) = Default::default();
                s.kind = match v.as_str() {
                    "BOOK" | "EBOOK" | "EDBOOK" => "book",
                    "CHAP" | "ECHAP" | "ENCYC" | "DICT" => "chapter",
                    "JOUR" | "EJOUR" | "MGZN" | "NEWS" | "JFULL" => "article",
                    "ELEC" | "WEB" | "BLOG" | "ICOMM" => "web",
                    "THES" => "thesis",
                    "RPRT" => "report",
                    "CONF" | "CPAPER" => "conference",
                    _ => "other",
                }
                .into();
            }
            "ER" => out.push(std::mem::take(&mut s)),
            "ID" => s.key = v,
            "AU" | "A1" => s.authors.push(v),
            "ED" | "A2" => s.editors.push(v),
            "TI" | "T1" => s.title = v,
            // bei Büchern steht hier manchmal die Reihe, der Titel kommt aus TI
            "BT" if s.title.is_empty() && s.kind == "book" => s.title = v,
            "T2" | "JO" | "JF" | "BT" if s.container.is_empty() => s.container = v,
            "PY" | "Y1" | "DA" if s.year.is_empty() => s.year = year_of(&v),
            "PB" => s.publisher = v,
            "CY" => s.place = v,
            "ET" => s.edition = v,
            "VL" => s.volume = v,
            "IS" => s.issue = v,
            "SP" => {
                s.pages.clone_from(&v);
                first_page = v;
            }
            "EP" if !v.is_empty() && v != first_page => s.pages = if first_page.is_empty() { v } else { format!("{first_page}-{v}") },
            "DO" => s.doi = v,
            "UR" if s.url.is_empty() => s.url = v,
            "Y2" => s.accessed = crate::model::normalize_date(v.split_whitespace().next().unwrap_or_default().trim_end_matches('/')).unwrap_or_default(),
            _ => {}
        }
    }
    if !s.title.is_empty() {
        out.push(s);
    }
    out
}

// ---------- BibTeX ----------

fn bibtex(t: &str) -> Vec<Source> {
    let mut out = Vec::new();
    let mut words: Vec<(String, String)> = Vec::new();
    let mut rest = t;
    while let Some(at) = rest.find('@') {
        rest = &rest[at + 1..];
        let Some(open) = rest.find(['{', '(']) else { break };
        let kind = rest[..open].trim().to_ascii_lowercase();
        if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let Some(end) = closing(&rest[open..]) else { break };
        let inner = &rest[open + 1..open + end];
        rest = &rest[open + end + 1..];
        match kind.as_str() {
            "comment" | "preamble" => {}
            "string" => words.extend(fields(inner, &words)),
            _ => {
                let (key, body) = inner.split_once(',').unwrap_or((inner, ""));
                out.push(entry(&kind, key.trim(), &fields(body, &words)));
            }
        }
    }
    out
}

/// Stelle der Klammer, die die erste schließt.
fn closing(t: &str) -> Option<usize> {
    let open = t.chars().next()?;
    let close = if open == '(' { ')' } else { '}' };
    let (mut depth, mut skip) = (0usize, false);
    for (i, c) in t.char_indices() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match c {
            '\\' => skip = true,
            c if c == open => depth += 1,
            c if c == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `name = {Wert}`, `name = "Wert"`, `name = 2020` und mit `#` Verbundenes.
fn fields(t: &str, words: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = t;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim_matches(|c: char| c.is_whitespace() || c == ',').to_ascii_lowercase();
        rest = rest[eq + 1..].trim_start();
        let mut value = String::new();
        loop {
            let (part, len) = match rest.chars().next() {
                Some('{') => match closing(rest) {
                    Some(e) => (rest[1..e].to_string(), e + 1),
                    None => (rest[1..].to_string(), rest.len()),
                },
                Some('"') => {
                    let e = quote_end(&rest[1..]);
                    (rest[1..1 + e].to_string(), (e + 2).min(rest.len()))
                }
                _ => {
                    let e = rest.find([',', '#', '\n']).unwrap_or(rest.len());
                    let w = rest[..e].trim();
                    (words.iter().rev().find(|x| x.0.eq_ignore_ascii_case(w)).map_or(w.to_string(), |x| x.1.clone()), e)
                }
            };
            value.push_str(&part);
            rest = rest[len..].trim_start();
            match rest.strip_prefix('#') {
                Some(r) => rest = r.trim_start(),
                None => break,
            }
        }
        out.push((name, value));
    }
    out
}

fn quote_end(t: &str) -> usize {
    let (mut depth, mut skip) = (0i32, false);
    for (i, c) in t.char_indices() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match c {
            '\\' => skip = true,
            '{' => depth += 1,
            '}' => depth -= 1,
            '"' if depth <= 0 => return i,
            _ => {}
        }
    }
    t.len()
}

fn entry(kind: &str, key: &str, f: &[(String, String)]) -> Source {
    let get = |names: &[&str]| names.iter().find_map(|n| f.iter().find(|x| x.0 == *n)).map(|x| detex(&x.1)).unwrap_or_default();
    let raw = |names: &[&str]| names.iter().find_map(|n| f.iter().find(|x| x.0 == *n)).map(|x| address(&x.1)).unwrap_or_default();
    let people = |n: &str| -> Vec<String> {
        let raw = f.iter().find(|x| x.0 == n).map(|x| x.1.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
        raw.split(" and ").map(str::trim).filter(|p| !p.is_empty() && *p != "others").map(name).collect()
    };
    let kind = match kind {
        "book" | "booklet" | "manual" | "proceedings" | "collection" => "book",
        "inbook" | "incollection" => "chapter",
        "article" => "article",
        "online" | "electronic" | "www" => "web",
        "phdthesis" | "mastersthesis" | "thesis" => "thesis",
        "techreport" | "report" => "report",
        "inproceedings" | "conference" => "conference",
        "misc" if f.iter().any(|x| x.0 == "url" || x.0 == "howpublished") => "web",
        _ => "other",
    };
    Source {
        key: key.into(),
        kind: kind.into(),
        authors: people("author"),
        editors: people("editor"),
        title: get(&["title"]),
        year: year_of(&get(&["year", "date"])),
        container: get(&["journal", "journaltitle", "booktitle"]),
        publisher: get(&["publisher", "school", "institution", "organization"]),
        place: get(&["address", "location"]),
        edition: get(&["edition"]),
        volume: get(&["volume"]),
        issue: get(&["number", "issue"]),
        pages: get(&["pages"]).replace("--", "-"),
        doi: raw(&["doi"]),
        url: raw(&["url", "howpublished"]),
        accessed: crate::model::normalize_date(&get(&["urldate"])).unwrap_or_default(),
    }
}

/// „Hans Müller“ → „Müller, Hans“; ganz in Klammern steht eine Einrichtung.
fn name(t: &str) -> String {
    if t.starts_with('{') && closing(t) == Some(t.len() - 1) {
        return detex(t).replace(',', "");
    }
    let t = detex(t);
    if t.contains(',') {
        return t;
    }
    let words: Vec<&str> = t.split_whitespace().collect();
    // „von“, „van der“ und Ähnliches gehören zum Nachnamen
    let at = words.iter().position(|w| w.chars().next().is_some_and(char::is_lowercase)).filter(|&i| i > 0).unwrap_or(words.len().saturating_sub(1));
    if at == 0 { t } else { format!("{}, {}", words[at..].join(" "), words[..at].join(" ")) }
}

/// Adresse ohne die Schreibweisen von TeX. Anders als im Text sind `~` und `--` hier Zeichen der Adresse.
fn address(t: &str) -> String {
    let mut out = t.replace("\\url", "").replace("\\textasciitilde", "~").replace("\\string", "");
    out.retain(|c| !matches!(c, '{' | '}' | '\\'));
    out.trim().to_string()
}

/// Akzente und Sonderzeichen von TeX in gewöhnliche Schrift.
fn detex(t: &str) -> String {
    let mut out = String::new();
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' | '}' => {}
            '~' => out.push(' '),
            '\\' => {
                let Some(&n) = it.peek() else { break };
                if n.is_ascii_alphabetic() {
                    let mut word = String::new();
                    while let Some(&a) = it.peek().filter(|a| a.is_ascii_alphabetic()) {
                        word.push(a);
                        it.next();
                    }
                    match (symbol(&word), word.len()) {
                        (Some(s), _) => {
                            out.push_str(s);
                            if it.peek() == Some(&' ') {
                                it.next();
                            }
                        }
                        // \c{c}, \v s, \r{a}: ein Buchstabe, der den nächsten verändert
                        (None, 1) => out.extend(accented(word.chars().next().unwrap_or(' '), &mut it)),
                        _ => {}
                    }
                } else {
                    it.next();
                    if "\"'`^~=.".contains(n) { out.extend(accented(n, &mut it)) } else { out.push(n) }
                }
            }
            c => out.push(c),
        }
    }
    out.replace("---", "—").replace("--", "–").replace("``", "„").replace("''", "“")
}

fn symbol(w: &str) -> Option<&'static str> {
    Some(match w {
        "ss" => "ß",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "aa" => "å",
        "AA" => "Å",
        "o" => "ø",
        "O" => "Ø",
        "l" => "ł",
        "L" => "Ł",
        "i" => "i",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteright" => "’",
        "textbackslash" => "\\",
        _ => return None,
    })
}

fn accented(mark: char, it: &mut std::iter::Peekable<std::str::Chars>) -> Option<char> {
    while it.peek().is_some_and(|c| matches!(c, '{' | ' ')) {
        it.next();
    }
    let mut base = it.next()?;
    if base == '\\' {
        base = it.next()?;
    }
    const SETS: [(char, &str, &str); 9] = [
        ('"', "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        ('\'', "aeiouyncszAEIOUYNCSZ", "áéíóúýńćśźÁÉÍÓÚÝŃĆŚŹ"),
        ('`', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
        ('^', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        ('~', "anoANO", "ãñõÃÑÕ"),
        ('c', "csCST", "çşÇŞŢ"),
        ('v', "csznredCSZNRED", "čšžňřěďČŠŽŇŘĚĎ"),
        ('r', "auAU", "åůÅŮ"),
        ('u', "agAG", "ăğĂĞ"),
    ];
    let hit = SETS.iter().find(|s| s.0 == mark).and_then(|s| s.1.chars().position(|c| c == base).and_then(|i| s.2.chars().nth(i)));
    Some(hit.unwrap_or(base))
}

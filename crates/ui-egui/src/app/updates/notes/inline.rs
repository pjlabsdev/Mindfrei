//! Auszeichnungen in einer Zeile: fett, kursiv, durchgestrichen, Code und alles, was GitHub verlinkt
//! (Adressen, `#123`, `@name`).

use crate::update::REPO;

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// Tiefer verschachtelte Auszeichnungen bleiben als Text stehen.
const DEPTH: usize = 8;

pub(super) fn spans(src: &str) -> Vec<Span> {
    let mut out = Vec::new();
    read(src, &Span::default(), DEPTH, &mut out);
    out
}

fn push(out: &mut Vec<Span>, style: &Span, text: &str) {
    if text.is_empty() {
        return;
    }
    match out.last_mut() {
        Some(last) if Span { text: String::new(), ..last.clone() } == *style => last.text.push_str(text),
        _ => out.push(Span { text: text.into(), ..style.clone() }),
    }
}

/// Liest `src`; `style` ist, was von außen schon gilt (sein Text ist leer).
fn read(src: &str, style: &Span, depth: usize, out: &mut Vec<Span>) {
    let mut rest = src;
    let mut before: Option<char> = None;
    while let Some(c) = rest.chars().next() {
        let used = if depth > 0 { special(rest, c, before, style, depth, out) } else { 0 };
        let used = if used > 0 {
            used
        } else {
            push(out, style, &rest[..c.len_utf8()]);
            c.len_utf8()
        };
        before = rest[..used].chars().next_back();
        rest = &rest[used..];
    }
}

/// Auszeichnung am Anfang von `s`; gibt zurück, wie viele Bytes sie einnimmt (0 = keine).
fn special(s: &str, c: char, before: Option<char>, style: &Span, depth: usize, out: &mut Vec<Span>) -> usize {
    let word_before = before.is_some_and(char::is_alphanumeric);
    match c {
        '\\' => match s[1..].chars().next() {
            Some(n) if n.is_ascii_punctuation() => {
                push(out, style, &s[1..2]);
                2
            }
            _ => 0,
        },
        '`' => code(s, style, out),
        '*' | '_' | '~' => emphasis(s, word_before, style, depth, out),
        '!' if s[1..].starts_with('[') => link(&s[1..], style, depth, out).map_or(0, |n| n + 1),
        '[' if style.link.is_none() => link(s, style, depth, out).unwrap_or(0),
        '<' => tag(s, style, out),
        '&' => entity(s, style, out),
        'h' if !word_before && style.link.is_none() => address(s, style, out),
        '#' | '@' if !word_before && style.link.is_none() => mention(s, c, style, out),
        _ => 0,
    }
}

fn code(s: &str, style: &Span, out: &mut Vec<Span>) -> usize {
    let ticks = s.len() - s.trim_start_matches('`').len();
    let (fence, body) = s.split_at(ticks);
    let Some(end) = body.find(fence) else { return 0 };
    let inner = &body[..end];
    // „`` `a` ``“: je ein Leerzeichen am Rand gehört nicht zum Code
    let inner = inner.strip_prefix(' ').and_then(|i| i.strip_suffix(' ')).filter(|i| !i.trim().is_empty()).unwrap_or(inner);
    push(out, &Span { code: true, ..style.clone() }, inner);
    end + 2 * ticks
}

fn emphasis(s: &str, word_before: bool, style: &Span, depth: usize, out: &mut Vec<Span>) -> usize {
    let on = |bold, italic, strike| Span { bold: style.bold || bold, italic: style.italic || italic, strike: style.strike || strike, ..style.clone() };
    for (mark, inner) in [("***", on(true, true, false)), ("**", on(true, false, false)), ("__", on(true, false, false)), ("~~", on(false, false, true)), ("*", on(false, true, false)), ("_", on(false, true, false))] {
        let Some(body) = s.strip_prefix(mark) else { continue };
        // Namen_mit_Unterstrich bleiben, wie sie sind
        let under = mark.starts_with('_');
        if under && word_before || body.starts_with(char::is_whitespace) {
            continue;
        }
        let end = body.match_indices(mark).map(|(i, _)| i).find(|&i| {
            let after = &body[i + mark.len()..];
            let longer = mark.len() == 1 && (after.starts_with(mark) || body[..i].ends_with(mark));
            i > 0 && !longer && !body[..i].ends_with([' ', '\\']) && !(under && after.starts_with(char::is_alphanumeric))
        });
        if let Some(end) = end {
            read(&body[..end], &inner, depth - 1, out);
            return end + 2 * mark.len();
        }
    }
    0
}

/// `[Text](Adresse)`
fn link(s: &str, style: &Span, depth: usize, out: &mut Vec<Span>) -> Option<usize> {
    let mut open = 0;
    let end = s.char_indices().find_map(|(i, c)| {
        open += i32::from(c == '[') - i32::from(c == ']');
        (open == 0).then_some(i)
    })?;
    let target = s[end + 1..].strip_prefix('(')?;
    let close = target.find(')')?;
    // hinter der Adresse darf noch ein Titel in Anführungszeichen stehen
    let url = target[..close].split_whitespace().next().unwrap_or_default().trim_matches(['<', '>']);
    let link = web(url).then(|| url.to_string()).or_else(|| style.link.clone());
    read(&s[1..end], &Span { link, ..style.clone() }, depth - 1, out);
    Some(end + 3 + close)
}

/// Nur Seiten im Netz werden zu Links.
fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// `<https://…>` wird ein Link, `<br>` ein Umbruch, andere HTML-Marken verschwinden wie auf GitHub.
fn tag(s: &str, style: &Span, out: &mut Vec<Span>) -> usize {
    let Some(end) = s.find('>') else { return 0 };
    let inner = &s[1..end];
    if web(inner) && !inner.contains(char::is_whitespace) {
        push(out, &Span { link: Some(inner.into()), ..style.clone() }, inner);
        return end + 1;
    }
    let name = inner.trim_start_matches('/');
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return 0;
    }
    if name.trim_end_matches('/').trim().eq_ignore_ascii_case("br") {
        push(out, style, "\n");
    }
    end + 1
}

fn entity(s: &str, style: &Span, out: &mut Vec<Span>) -> usize {
    for (name, text) in [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&nbsp;", "\u{a0}")] {
        if s.starts_with(name) {
            push(out, style, text);
            return name.len();
        }
    }
    0
}

fn address(s: &str, style: &Span, out: &mut Vec<Span>) -> usize {
    if !web(s) {
        return 0;
    }
    let end = s.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`')).unwrap_or(s.len());
    // Satzzeichen am Ende gehören zum Satz, eine Klammer nur ohne ihr Gegenstück in der Adresse
    let mut url = s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '_', '~', '\'']);
    while url.ends_with(')') && url.matches(')').count() > url.matches('(').count() {
        url = &url[..url.len() - 1];
    }
    if url.ends_with("//") {
        return 0;
    }
    push(out, &Span { link: Some(url.into()), ..style.clone() }, &short(url));
    url.len()
}

/// Adressen aus dem eigenen Repository kürzt GitHub: `#12` statt `…/pull/12`, `v1...v2` statt `…/compare/v1...v2`.
fn short(url: &str) -> String {
    let own = url.strip_prefix("https://github.com/").and_then(|u| u.strip_prefix(REPO)).and_then(|u| u.strip_prefix('/'));
    let number = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
    match own.and_then(|u| u.split_once('/')) {
        Some(("pull" | "issues", n)) if number(n) => format!("#{n}"),
        Some(("compare", range)) if !range.contains('/') => range.into(),
        _ => url.into(),
    }
}

/// `#123` führt zum Pull Request, `@name` zum Profil.
fn mention(s: &str, c: char, style: &Span, out: &mut Vec<Span>) -> usize {
    let word = &s[1..];
    let end = word.find(|x: char| if c == '#' { !x.is_ascii_digit() } else { !x.is_ascii_alphanumeric() && x != '-' }).unwrap_or(word.len());
    let whole = end > 0 && !word[end..].starts_with(|x: char| x.is_alphanumeric() || x == '_');
    if !whole || word.starts_with('-') {
        return 0;
    }
    let name = &word[..end];
    let url = if c == '#' { format!("https://github.com/{REPO}/pull/{name}") } else { format!("https://github.com/{name}") };
    push(out, &Span { link: Some(url), ..style.clone() }, &s[..=end]);
    end + 1
}

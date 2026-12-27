//! Auszeichnungen im Text fremder Gliederungen: Ein Thema hat ein Aussehen im Ganzen, also fallen
//! Zeichen für einzelne Wörter weg und der Wortlaut bleibt.

/// Läuft an `i` ein Wort? Dann öffnet oder schließt dort nichts: „2*3*4“, „a_b_c“.
fn wordy(c: Option<char>) -> bool {
    c.is_some_and(char::is_alphanumeric)
}

/// Codeblock in der Zeile ab `i`: Inhalt und Ende.
fn code(t: &str, i: usize) -> Option<(&str, usize)> {
    let n = t[i..].bytes().take_while(|b| *b == b'`').count();
    let from = i + n;
    let mut at = from;
    while let Some(p) = t[at..].find('`').map(|p| at + p) {
        let len = t[p..].bytes().take_while(|b| *b == b'`').count();
        if len == n {
            let inner = &t[from..p];
            // ein Leerzeichen innen trennt nur einen Backtick, der zum Text gehört
            let bare = inner.strip_prefix(' ').and_then(|x| x.strip_suffix(' ')).filter(|x| !x.trim().is_empty()).unwrap_or(inner);
            return (!inner.is_empty()).then_some((bare, p + len));
        }
        at = p + len;
    }
    None
}

/// Ende des Textes zwischen zwei `mark`, der ab `from` beginnt.
fn closing(t: &str, from: usize, mark: &str) -> Option<usize> {
    if t[from..].chars().next().is_none_or(char::is_whitespace) {
        return None;
    }
    let mut i = from;
    while let Some(c) = t[i..].chars().next() {
        if c == '\\' {
            i += 1 + t[i + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if let Some((_, end)) = (c == '`').then(|| code(t, i)).flatten() {
            i = end;
            continue;
        }
        if i > from && t[i..].starts_with(mark) {
            // „***“ schließt zuerst das innere einfache Zeichen
            let run = t[i..].chars().take_while(|x| *x == c).count();
            let end = if mark.len() == 2 && run > 2 { i + run - 2 } else { i };
            let fits = mark.len() == 2 || run != 2;
            if fits && !t[..i].ends_with(char::is_whitespace) && !wordy(t[end + mark.len()..].chars().next()) {
                return Some(end);
            }
            i += run;
            continue;
        }
        i += c.len_utf8();
    }
    None
}

/// Wortlaut einer Markdown-Zeile: ohne die Zeichen für fett, kursiv, durchgestrichen und Code,
/// Maskierungen und Entitäten aufgelöst, `<br>` als Umbruch.
pub(super) fn plain(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    spans(t, 0, &mut out);
    out
}

fn spans(t: &str, deep: usize, out: &mut String) {
    let mut i = 0;
    let mut before = None;
    // ab hier wurde für dieses Zeichen schon vergeblich ein Ende gesucht
    let mut open: Vec<&str> = Vec::new();
    while let Some(c) = t[i..].chars().next() {
        let rest = &t[i..];
        match c {
            // nur Satzzeichen lassen sich maskieren: in „C:\Daten“ gehört der Strich zum Text
            '\\' => {
                let next = rest[1..].chars().next().filter(char::is_ascii_punctuation);
                out.push(next.unwrap_or('\\'));
                i += 1 + usize::from(next.is_some());
                before = Some('\\');
                continue;
            }
            '`' => {
                if let Some((inner, end)) = code(t, i) {
                    out.push_str(inner);
                    (i, before) = (end, Some('`'));
                    continue;
                }
                let n = rest.bytes().take_while(|b| *b == b'`').count();
                out.push_str(&rest[..n]);
                (i, before) = (i + n, Some('`'));
                continue;
            }
            '&' => {
                let end = rest.bytes().take(12).position(|b| b == b';').map_or(1, |e| e + 1);
                out.push_str(&crate::mm::unescape(&rest[..end]));
                (i, before) = (i + end, Some('&'));
                continue;
            }
            '<' => {
                if let Some(tag) = ["<br>", "<br/>", "<br />"].iter().find(|b| rest.get(..b.len()).is_some_and(|r| r.eq_ignore_ascii_case(b))) {
                    out.push('\n');
                    (i, before) = (i + tag.len(), None);
                    continue;
                }
            }
            _ => {}
        }
        let mark = ["**", "__", "~~", "*", "_"].into_iter().find(|m| rest.starts_with(m));
        if let Some(m) = mark.filter(|m| deep < 8 && !wordy(before) && !open.contains(m)) {
            let from = i + m.len();
            if let Some(end) = closing(t, from, m) {
                spans(&t[from..end], deep + 1, out);
                (i, before) = (end + m.len(), Some('*'));
                continue;
            }
            open.push(m);
        }
        let step = mark.map_or(c.len_utf8(), str::len);
        out.push_str(&rest[..step]);
        (i, before) = (i + step, Some(c));
    }
}

/// Tabelle aus Zeilen mit `|`: Unter dem Kopf steht eine Zeile aus Strichen.
pub(super) fn table(lines: &[&str]) -> Option<Vec<Vec<String>>> {
    let cells = |l: &str| {
        let inner = l.strip_prefix('|').unwrap_or(l);
        let mut out = vec![String::new()];
        let mut esc = false;
        for c in inner.chars() {
            match c {
                '|' if !esc => out.push(String::new()),
                _ => out.last_mut().into_iter().for_each(|o| o.push(c)),
            }
            esc = c == '\\' && !esc;
        }
        // hinter dem letzten Strich steht nichts mehr
        if out.len() > 1 && out.last().is_some_and(|c| c.trim().is_empty()) {
            out.pop();
        }
        out
    };
    let line = cells(lines.get(1)?);
    if line.iter().any(|c| !c.contains('-') || !c.trim().chars().all(|c| matches!(c, '-' | ':' | ' '))) {
        return None;
    }
    let width = cells(lines[0]).len();
    if lines.len() - 1 > crate::table::MAX_ROWS || width > crate::table::MAX_COLS {
        return None;
    }
    let row = |l: &&str| {
        let mut r: Vec<String> = cells(l).iter().map(|c| plain(c.trim())).collect();
        r.resize(width, String::new());
        r
    };
    Some(lines.iter().take(1).chain(&lines[2..]).map(row).collect())
}

/// Fett geschriebene Wörter einer eingefügten Zeile ohne ihre Sterne („**Titel:** Text“).
pub(crate) fn without_stars(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(from) = rest.find("**") {
        let inner = from + 2;
        match closing(rest, inner, "**").filter(|_| !wordy(rest[..from].chars().next_back())) {
            Some(end) => {
                out.push_str(&rest[..from]);
                out.push_str(&rest[inner..end]);
                rest = &rest[end + 2..];
            }
            None => {
                out.push_str(&rest[..inner]);
                rest = &rest[inner..];
            }
        }
    }
    out + rest
}

/// Text einer Gliederung mit HTML darin, wie ihn manche Programme in OPML schreiben, und das Ziel des
/// ersten Links. Ohne solche Auszeichnung bleibt der Text, wie er ist: „a < b“ ist keine.
pub(super) fn from_markup(t: &str) -> (String, Option<String>) {
    const TAGS: [&str; 16] = ["b", "i", "u", "s", "a", "em", "strong", "code", "span", "mark", "time", "br", "del", "font", "strike", "p"];
    fn tag(rest: &str) -> Option<(&str, &str, usize)> {
        let end = rest.find('>')?;
        let body = rest[1..end].trim_start_matches('/');
        let name = body.split(|c: char| c.is_whitespace() || c == '/').next()?;
        let known = TAGS.iter().any(|k| k.eq_ignore_ascii_case(name)) && !body.contains('<');
        known.then_some((name, body, end + 1))
    }
    let mut out = String::new();
    let (mut link, mut found) = (None, false);
    let mut rest = t;
    while let Some(i) = rest.find('<') {
        out.push_str(&crate::mm::unescape(&rest[..i]));
        rest = &rest[i..];
        let Some((name, body, len)) = tag(rest) else {
            out.push('<');
            rest = &rest[1..];
            continue;
        };
        found = true;
        if name.eq_ignore_ascii_case("br") || rest.starts_with("</p") {
            out.push('\n');
        }
        if link.is_none() && name.eq_ignore_ascii_case("a") {
            link = body.split_once("href=\"").and_then(|h| h.1.split_once('"')).map(|h| crate::mm::unescape(h.0)).filter(|l| !l.is_empty());
        }
        rest = &rest[len..];
    }
    out.push_str(&crate::mm::unescape(rest));
    if found { (out.trim_end().to_string(), link) } else { (t.to_string(), None) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_around_words_go_the_words_stay() {
        for (md, text) in [
            ("**Titel:** Text mit `code_x` und *Betonung*", "Titel: Text mit code_x und Betonung"),
            ("**a** und __b__, ***c*** ~~weg~~", "a und b, c weg"),
            ("**fett mit *kursiv* darin**", "fett mit kursiv darin"),
            ("2*3*4 a_b_c 5 * 6 * 7", "2*3*4 a_b_c 5 * 6 * 7"),
            ("**offen und `** drin`", "**offen und ** drin"),
            ("\\*kein\\* C:\\Daten\\", "*kein* C:\\Daten\\"),
            ("eins<br>zwei &amp; drei &unbekannt; R&D", "eins\nzwei & drei &unbekannt; R&D"),
            ("`` a`b `` **", "a`b **"),
            ("\\&amp; *\u{fc}ber*\u{fc}", "&amp; *\u{fc}ber*\u{fc}"),
        ] {
            assert_eq!(plain(md), text, "{md}");
        }
        let long = "*a ".repeat(20_000);
        assert_eq!(plain(&long), long);
        assert_eq!(without_stars("**Titel:** 2**3 und **x**"), "Titel: 2**3 und x");
    }

    #[test]
    fn html_in_an_outline_becomes_text() {
        let link = Some("https://a.de?x&y".to_string());
        assert_eq!(from_markup("<b>fett</b> &amp; <a href=\"https://a.de?x&amp;y\">Link</a>"), ("fett & Link".into(), link));
        for t in ["a < b und c > d", "R&amp;D", "Vec<String>", "<"] {
            assert_eq!(from_markup(t), (t.into(), None));
        }
    }
}

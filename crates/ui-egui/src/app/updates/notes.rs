//! Release Notes lesen: das Markdown, das GitHub in Releases anzeigt, als Blöcke und Textstücke.
//! Gezeichnet wird in `view`. Unbekanntes bleibt als Text stehen, HTML-Marken fallen weg.

mod inline;
#[cfg(test)]
mod tests;
mod view;

pub(super) use view::show;

#[derive(Debug, Clone, PartialEq)]
enum Block {
    /// Überschrift mit Stufe 1 bis 6
    Heading(usize, String),
    /// Absatz; Zeilenumbrüche bleiben wie auf GitHub stehen
    Para(String),
    Item(Item),
    Quote(String),
    Code(String),
    Rule,
}

#[derive(Debug, Clone, PartialEq)]
struct Item {
    /// Einrückung ab 0
    level: usize,
    mark: Mark,
    text: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Dot,
    Number(u32),
    /// Kästchen einer Aufgabenliste
    Task(bool),
}

const MAX_LEVEL: usize = 5;

fn parse(src: &str) -> Vec<Block> {
    let src = without_comments(src);
    let mut out: Vec<Block> = Vec::new();
    // Einrückungen der offenen Listen
    let mut indents: Vec<usize> = Vec::new();
    // die nächste Zeile setzt den letzten Block fort
    let mut open = false;
    let mut lines = src.lines();
    while let Some(raw) = lines.next() {
        let line = raw.trim_end().replace('\t', "    ");
        let t = line.trim_start();
        let indent = line.len() - t.len();
        if t.is_empty() {
            open = false;
            continue;
        }
        if let Some(fence) = ["```", "~~~"].into_iter().find(|f| t.starts_with(f)) {
            let code: Vec<&str> = lines.by_ref().take_while(|l| !l.trim_start().starts_with(fence)).collect();
            out.push(Block::Code(code.join("\n")));
            open = false;
            continue;
        }
        if is_rule(t) {
            out.push(Block::Rule);
            (open, indents) = (false, Vec::new());
            continue;
        }
        if let Some((level, title)) = heading(t) {
            out.push(Block::Heading(level, title.into()));
            (open, indents) = (false, Vec::new());
            continue;
        }
        if let Some((mark, text)) = item(t) {
            while indents.last().is_some_and(|i| *i > indent) {
                indents.pop();
            }
            // erst ab zwei Leerzeichen mehr ist es eine Unterliste
            if indents.last().is_none_or(|i| indent >= *i + 2) {
                indents.push(indent);
            }
            out.push(Block::Item(Item { level: (indents.len() - 1).min(MAX_LEVEL), mark, text: text.into() }));
            open = true;
            continue;
        }
        if let Some(q) = t.strip_prefix('>') {
            let q = q.trim();
            match out.last_mut() {
                Some(Block::Quote(s)) if open => add_line(s, q),
                _ => out.push(Block::Quote(q.into())),
            }
            open = true;
            continue;
        }
        match out.last_mut() {
            Some(Block::Para(s) | Block::Quote(s)) if open => add_line(s, t),
            // eingerückt gehört auch ein neuer Absatz noch zum Listenpunkt
            Some(Block::Item(i)) if open || indent >= 2 => add_line(&mut i.text, t),
            _ => {
                out.push(Block::Para(t.into()));
                indents.clear();
            }
        }
        open = true;
    }
    out
}

fn add_line(s: &mut String, line: &str) {
    s.push('\n');
    s.push_str(line);
}

/// GitHub setzt eigene Hinweise wie `<!-- Release notes generated … -->` in den Text, die niemand sieht.
fn without_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some((before, after)) = rest.split_once("<!--") {
        out.push_str(before);
        rest = after.split_once("-->").map_or("", |(_, r)| r);
    }
    out + rest
}

fn is_rule(t: &str) -> bool {
    let marks: String = t.chars().filter(|c| *c != ' ').collect();
    marks.len() >= 3 && ['-', '*', '_'].into_iter().any(|m| marks.chars().all(|c| c == m))
}

fn heading(t: &str) -> Option<(usize, &str)> {
    let rest = t.trim_start_matches('#');
    let level = t.len() - rest.len();
    ((1..=6).contains(&level) && rest.starts_with(' ')).then(|| (level, rest.trim().trim_end_matches('#').trim_end()))
}

fn item(t: &str) -> Option<(Mark, &str)> {
    if let Some(rest) = ["- ", "* ", "+ "].into_iter().find_map(|m| t.strip_prefix(m)) {
        let rest = rest.trim_start();
        for (box_, done) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
            if let Some(text) = rest.strip_prefix(box_) {
                return Some((Mark::Task(done), text));
            }
        }
        return Some((Mark::Dot, rest));
    }
    let (n, rest) = t.split_once(". ").or_else(|| t.split_once(") "))?;
    let number = n.len() <= 9 && n.chars().all(|c| c.is_ascii_digit());
    Some((Mark::Number(n.parse().ok().filter(|_| number)?), rest.trim_start()))
}

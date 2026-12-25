//! Kommentare der Punkte an der Folie, auf der sie stehen, mit Antworten.

use super::*;
use std::collections::HashSet;

pub(super) const TYPE: &str = r#"<Override PartName="/ppt/commentAuthors.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml"/>"#;
pub(super) const REL: &str = r#"<Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/commentAuthors" Target="commentAuthors.xml"/>"#;
const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

/// Kommentare der ganzen Präsentation: Wer sie geschrieben hat, steht in einem eigenen Teil.
#[derive(Default)]
pub(super) struct Comments {
    /// Name und Zahl der Kommentare; daraus entstehen die Nummern
    authors: Vec<(String, usize)>,
    /// Ein Punkt auf mehreren Folien zeigt seine Kommentare nur auf der ersten.
    seen: HashSet<(usize, NodeId)>,
}

impl Comments {
    pub fn is_empty(&self) -> bool {
        self.authors.is_empty()
    }

    /// Nummer des Autors und des Kommentars bei ihm.
    fn number(&mut self, name: &str) -> (usize, usize) {
        let name = if name.trim().is_empty() { "?" } else { name.trim() };
        let a = self.authors.iter().position(|(n, _)| n == name).unwrap_or_else(|| {
            self.authors.push((name.into(), 0));
            self.authors.len() - 1
        });
        self.authors[a].1 += 1;
        (a, self.authors[a].1)
    }

    /// Kommentare einer Folie. PowerPoint hängt sie an die Folie, deshalb nennt der erste jedes Threads
    /// seinen Punkt; einen aufgelösten erkennt man am Haken.
    pub fn slide(&mut self, s: &Slide) -> Option<String> {
        let mut out = String::new();
        let mut row = 0;
        for id in s.topics() {
            if !self.seen.insert((s.page, id)) {
                continue;
            }
            for t in s.map.threads(id) {
                let mut first = None;
                for c in &t.entries {
                    let (a, k) = self.number(&c.author);
                    let date = crate::model::normalize_date(&c.date).map_or(String::new(), |d| format!(" dt=\"{d}T00:00:00.000\""));
                    let (text, parent) = match first {
                        None => {
                            let topic = if s.head == Some(id) { String::new() } else { format!("{}: ", one_line(&s.map.nodes[id].text)) };
                            (format!("{}{topic}{}", if c.resolved { "✓ " } else { "" }, c.text), String::new())
                        }
                        Some((a, k)) => (c.text.clone(), format!("<p15:parentCm authorId=\"{a}\" idx=\"{k}\"/>")),
                    };
                    first.get_or_insert((a, k));
                    out.push_str(&format!(
                        r#"<p:cm authorId="{a}"{date} idx="{k}"><p:pos x="10" y="{}"/><p:text>{}</p:text><p:extLst><p:ext uri="{{C676402C-5697-4E1C-873F-D02D1690AC5C}}"><p15:threadingInfo xmlns:p15="http://schemas.microsoft.com/office/powerpoint/2012/main" timeZoneBias="0">{parent}</p15:threadingInfo></p:ext></p:extLst></p:cm>"#,
                        10 + 100 * row,
                        x(&text)
                    ));
                }
                row = (row + 1) % 30;
            }
        }
        (!out.is_empty()).then(|| format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:cmLst {NS}>{out}</p:cmLst>"))
    }

    pub fn authors(&self) -> String {
        let list: String = self
            .authors
            .iter()
            .enumerate()
            .map(|(i, (name, last))| {
                let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect();
                format!("<p:cmAuthor id=\"{i}\" name=\"{}\" initials=\"{}\" lastIdx=\"{last}\" clrIdx=\"{}\"/>", xa(name), xa(&initials), i % 10)
            })
            .collect();
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<p:cmAuthorLst {NS}>{list}</p:cmAuthorLst>")
    }
}

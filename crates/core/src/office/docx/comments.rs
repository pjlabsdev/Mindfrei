//! Kommentare als echte Word-Kommentare am Rand, mit Antworten und aufgelösten Threads.

use super::*;
use crate::comments::{Comment, Thread};

pub(super) const TYPES: &str = r#"<Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/><Override PartName="/word/commentsExtended.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml"/>"#;
pub(super) const RELS: &str = r#"<Relationship Id="rIdNotes" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="comments.xml"/><Relationship Id="rIdThreads" Type="http://schemas.microsoft.com/office/2011/relationships/commentsExtended" Target="commentsExtended.xml"/>"#;

/// Nimmt die Threads eines Punkts auf und gibt zurück, was in seinem Absatz vor und nach dem Text steht.
pub(super) fn anchors(all: &mut Vec<(Comment, Option<usize>)>, threads: Vec<Thread>) -> (String, String) {
    let (mut from, mut to) = (String::new(), String::new());
    for t in threads {
        let first = all.len();
        for (i, c) in t.entries.into_iter().enumerate() {
            let id = all.len();
            from.push_str(&format!("<w:commentRangeStart w:id=\"{id}\"/>"));
            to.push_str(&format!("<w:commentRangeEnd w:id=\"{id}\"/><w:r><w:commentReference w:id=\"{id}\"/></w:r>"));
            all.push((c, (i > 0).then_some(first)));
        }
    }
    (from, to)
}

/// Kennung des letzten Absatzes eines Kommentars; daran hängen Antwort und „aufgelöst“. Null ist nicht erlaubt.
fn para_id(k: usize) -> String {
    format!("{:08X}", 0x1000_0000 + k)
}

pub(super) fn xml(all: &[(Comment, Option<usize>)]) -> String {
    let mut s = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" mc:Ignorable="w14">"#);
    for (k, (c, _)) in all.iter().enumerate() {
        let date = crate::model::normalize_date(&c.date).map_or(String::new(), |d| format!(" w:date=\"{d}T00:00:00Z\""));
        let initials: String = c.author.split_whitespace().filter_map(|w| w.chars().next()).take(3).collect();
        s.push_str(&format!("<w:comment w:id=\"{k}\" w:author=\"{}\"{date} w:initials=\"{}\">", xa(&c.author), xa(&initials)));
        let lines: Vec<&str> = if c.text.is_empty() { vec![""] } else { c.text.lines().collect() };
        for (i, l) in lines.iter().enumerate() {
            let id = if i + 1 == lines.len() { format!(" w14:paraId=\"{}\"", para_id(k)) } else { String::new() };
            s.push_str(&format!("<w:p{id}>{}</w:p>", run(l)));
        }
        s.push_str("</w:comment>");
    }
    s + "</w:comments>"
}

pub(super) fn threads_xml(all: &[(Comment, Option<usize>)]) -> String {
    let mut s = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w15:commentsEx xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml">"#);
    for (k, (c, parent)) in all.iter().enumerate() {
        let parent = parent.map_or(String::new(), |p| format!(" w15:paraIdParent=\"{}\"", para_id(p)));
        s.push_str(&format!("<w15:commentEx w15:paraId=\"{}\"{parent} w15:done=\"{}\"/>", para_id(k), u8::from(c.resolved)));
    }
    s + "</w15:commentsEx>"
}

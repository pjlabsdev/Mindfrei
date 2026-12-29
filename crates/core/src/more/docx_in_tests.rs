use super::*;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

pub(super) fn docx(body: &str, styles: &str, rels: &str) -> Vec<u8> {
    docx_with(body, styles, rels, "")
}

fn docx_with(body: &str, styles: &str, rels: &str, footnotes: &str) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in [
        ("word/document.xml", format!("<w:document {NS}><w:body>{body}</w:body></w:document>")),
        ("word/styles.xml", format!("<w:styles {NS}>{styles}</w:styles>")),
        ("word/_rels/document.xml.rels", format!("<Relationships>{rels}</Relationships>")),
        ("word/footnotes.xml", format!("<w:footnotes {NS}>{footnotes}</w:footnotes>")),
    ] {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(text.as_bytes()).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn p(style: &str, text: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn tree(m: &Map) -> Vec<String> {
    fn walk(m: &Map, id: NodeId, d: usize, out: &mut Vec<String>) {
        out.push(format!("{}{}", "-".repeat(d), m.nodes[id].text));
        m.nodes[id].children.iter().for_each(|&c| walk(m, c, d + 1, out));
    }
    let mut out = Vec::new();
    walk(m, m.root, 0, &mut out);
    out
}

#[test]
fn footnotes_stand_below_their_paragraph() {
    let foot = |id: i32, t: &str| format!("<w:footnote w:id=\"{id}\"><w:p><w:r><w:footnoteRef/></w:r><w:r><w:t xml:space=\"preserve\"> {t}</w:t></w:r></w:p></w:footnote>");
    let at = |t: &str, id: i32| format!("<w:r><w:t>{t}</w:t></w:r><w:r><w:footnoteReference w:id=\"{id}\"/></w:r>");
    let body = format!(
        "<w:p><w:pPr><w:pStyle w:val=\"Heading1\"/></w:pPr>{}</w:p><w:p>{}</w:p><w:tbl><w:tr><w:tc><w:p>{}</w:p></w:tc></w:tr></w:tbl>{}",
        at("Kosten", 1), at("Rund zehn.", 2), at("Summe", 3), p("", "Ende.")
    );
    let notes = ["<w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote>".to_string(), foot(1, "Ohne Steuer."), foot(2, "Geschätzt."), foot(3, "Gerundet.")].concat();
    let m = from_docx(&docx_with(&body, "", "", &notes), "Datei").unwrap();
    let n = &m.nodes[m.root];
    assert_eq!((n.text.as_str(), n.note.as_str()), ("Kosten", "Ohne Steuer.\nRund zehn.\nGeschätzt.\nEnde."));
    let t = m.nodes.iter().find_map(crate::table::Table::of).unwrap();
    assert_eq!(t.cells[0][0], "Summe (Gerundet.)");
}

/// Fließtext unter einer Überschrift ist ihre Notiz, nicht ein weiteres Thema.
#[test]
fn body_text_becomes_the_note_of_the_topic_above() {
    let styles = r#"<w:style w:styleId="berschrift1"><w:name w:val="heading 1"/></w:style><w:style w:styleId="Eigene"><w:name w:val="Kapitel"/><w:basedOn w:val="berschrift1"/></w:style>
        <w:style w:styleId="Standard"><w:name w:val="Normal"/></w:style><w:style w:styleId="Verzeichnis1"><w:name w:val="toc 1"/></w:style>"#;
    let body = [p("Standard", "Vorwort"), p("Verzeichnis1", "Eins 3"), p("berschrift1", "Eins"), p("Standard", "Erster Satz."), p("Standard", "* kein # Markdown"), p("Eigene", "Zwei")].concat();
    let m = from_docx(&docx(&body, styles, ""), "Datei").unwrap();
    assert_eq!(tree(&m), ["Datei", "-Eins", "-Zwei"]);
    assert_eq!(m.nodes[m.root].note, "Vorwort");
    assert_eq!(m.nodes[m.nodes[m.root].children[0]].note, "Erster Satz.\n* kein # Markdown");
}

/// Ohne Überschriften und Listen bleibt jeder Absatz ein eigenes Thema.
#[test]
fn plain_text_documents_get_a_topic_per_paragraph() {
    let m = from_docx(&docx(&[p("", "Eins"), p("", "Zwei")].concat(), "", ""), "Datei").unwrap();
    assert_eq!(tree(&m), ["Datei", "-Eins", "-Zwei"]);
}

#[test]
fn lists_links_tabs_and_deleted_text() {
    let item = |l: usize, t: &str| format!("<w:p><w:pPr><w:numPr><w:ilvl w:val=\"{l}\"/><w:numId w:val=\"3\"/></w:numPr></w:pPr>{t}</w:p>");
    let body = [
        p("Heading1", "Kapitel"),
        item(0, "<w:r><w:t>eins</w:t><w:tab/><w:t>zwei</w:t></w:r>"),
        item(1, "<w:hyperlink r:id=\"r7\"><w:r><w:t>Seite</w:t></w:r></w:hyperlink><w:del><w:r><w:delText>weg</w:delText></w:r></w:del>"),
        item(0, "<w:r><w:t>drei</w:t></w:r>"),
    ]
    .concat();
    let m = from_docx(&docx(&body, "", r#"<Relationship Id="r7" Target="https://example.com"/>"#), "Datei").unwrap();
    // die einzige Überschrift steht als erste: sie ist das zentrale Thema
    assert_eq!(tree(&m), ["Kapitel", "-eins zwei", "--Seite", "-drei"]);
    assert!(m.nodes.iter().any(|n| n.text == "Seite" && n.link.as_deref() == Some("https://example.com")));
}

#[test]
fn tables_keep_cells_and_merges() {
    let c = |pr: &str, t: &str| format!("<w:tc><w:tcPr>{pr}</w:tcPr><w:p><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>");
    let table = format!(
        "<w:tbl><w:tr>{}{}</w:tr><w:tr>{}{}{}</w:tr><w:tr>{}{}{}</w:tr></w:tbl>",
        c("<w:gridSpan w:val=\"2\"/>", "breit"),
        c("", "c"),
        c("<w:vMerge w:val=\"restart\"/>", "hoch"),
        c("", "b2"),
        c("", "c2"),
        c("<w:vMerge/>", ""),
        c("", "b3"),
        c("", "c3")
    );
    let m = from_docx(&docx(&[p("Heading1", "A"), p("Heading1", "B"), table].concat(), "", ""), "Datei").unwrap();
    let t = Table::of(&m.nodes[m.nodes[m.root].children[1]]).expect("Tabelle am Thema darüber");
    assert_eq!(t.cells, [["breit", "", "c"], ["hoch", "b2", "c2"], ["", "b3", "c3"]]);
    assert_eq!((t.fmt.merges.len(), t.fmt.span(0, 0), t.fmt.span(1, 0)), (2, Some((1, 2)), Some((2, 1))));
}

/// Was der eigene Export schreibt, kommt mit Ebenen, Notizen, Aufgaben, Tabelle und Bild zurück.
#[test]
fn own_export_comes_back() {
    let mut m = Map::new("Plan");
    let mut at = m.root;
    for d in 0..8 {
        at = m.add_child(at, &format!("Ebene {d}"));
    }
    let b = m.add_child(m.root, "Zwei");
    m.nodes[b].note = "Notiz\nzweite Zeile".into();
    m.nodes[b].set_attr(crate::model::TASK_START, Some("2026-03-01"));
    m.nodes[b].set_attr(crate::model::TASK_PROGRESS, Some("50"));
    m.nodes[b].table = Some(vec![vec!["a".into(), "b".into()], vec!["c".into(), "d".into()]]);
    let back = from_docx(&crate::office::docx(&m).unwrap(), "Datei").unwrap();
    assert_eq!(tree(&back), tree(&m));
    let b2 = &back.nodes[back.nodes[back.root].children[1]];
    assert_eq!((&b2.note, &b2.table), (&m.nodes[b].note, &m.nodes[b].table));
    assert_eq!((b2.attr(crate::model::TASK_START), b2.attr(crate::model::TASK_PROGRESS)), (Some("2026-03-01"), Some("50")));
}

/// Links und Kommentare sind in Word echte Links und Kommentare am Rand und kommen von dort zurück.
#[test]
fn links_and_comments_are_real_in_word_and_come_back() {
    use crate::comments::Comment;
    let mut m = Map::new("Plan & Co");
    let a = m.add_child(m.root, "Eins");
    let b = m.add_child(m.root, "Zwei");
    m.nodes[a].uid = "ID_1".into();
    m.nodes[a].link = Some("www.example.org/a?b=1&c=2".into());
    m.nodes[b].link = Some("#ID_1".into());
    let c = |text: &str, reply, resolved| Comment { author: "Alex Muster".into(), date: "2026-01-05".into(), text: text.into(), reply, resolved };
    let all = [c("Bitte klären\nmit <Kunde>", false, true), c("Erledigt", true, false), c("Zweiter Thread", false, false)];
    m.nodes[a].attributes.extend(all.iter().map(|c| (crate::model::COMMENT.to_string(), c.encode())));
    let file = crate::office::docx(&m).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&file[..])).unwrap();
    let mut text = |name: &str| String::from_utf8(part(&mut z, name).unwrap()).unwrap();
    let (doc, rels) = (text("word/document.xml"), text("word/_rels/document.xml.rels"));
    assert!(rels.contains("Target=\"https://www.example.org/a?b=1&amp;c=2\" TargetMode=\"External\""), "{rels}");
    assert!(doc.contains("w:name=\"p1_ID_1\"") && doc.contains("w:anchor=\"p1_ID_1\""), "{doc}");
    assert!(!doc.contains("Bitte klären"), "der Kommentar steht am Rand, nicht im Text");
    assert!(text("docProps/core.xml").contains("<dc:title>Plan &amp; Co</dc:title>"));
    let back = from_docx(&file, "Datei").unwrap();
    let n = &back.nodes[back.nodes[back.root].children[0]];
    assert_eq!(n.comments(), all);
    assert_eq!(n.link.as_deref(), Some("https://www.example.org/a?b=1&c=2"));
}

#[test]
fn broken_files_are_errors_not_crashes() {
    assert!(from_docx(b"PK", "x").is_err());
    assert!(from_docx(&docx("<w:tbl><w:tr/></w:tbl><w:p/>", "<w:style w:styleId=\"a\"><w:basedOn w:val=\"a\"/></w:style>", ""), "x").is_ok());
}

use super::*;
use crate::model::{P_BASELINE, P_MILESTONE};
use std::io::Read;

fn part(book: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

fn names(book: &[u8]) -> Vec<String> {
    part(book, "xl/workbook.xml").split("<sheet name=\"").skip(1).map(|t| t.split('"').next().unwrap().to_string()).collect()
}

/// Zelle als XML.
fn cell(sheet: &str, at: &str) -> String {
    let from = sheet.split_once(&format!("<c r=\"{at}\"")).unwrap_or_else(|| panic!("{at} fehlt")).1;
    from.split("<c r=").next().unwrap().split("</row>").next().unwrap().to_string()
}

fn value(sheet: &str, at: &str) -> String {
    cell(sheet, at).split_once("<v>").unwrap().1.split("</v>").next().unwrap().to_string()
}

fn task(m: &mut Map, parent: NodeId, name: &str, (start, end): (&str, &str), done: &str) -> NodeId {
    let id = m.add_child(parent, name);
    for (k, v) in [(TASK_START, start), (TASK_END, end), (TASK_PROGRESS, done)] {
        m.nodes[id].set_attr(k, Some(v).filter(|v| !v.is_empty()));
    }
    id
}

/// Zwei Hauptäste: „Planung“ mit zwei Aufgaben und Meilenstein, „Bau“ mit einer Aufgabe eine Ebene tiefer.
fn plan() -> Map {
    let mut m = Map::new("Umbau & Co");
    let a = m.add_child(m.root, "Planung");
    // Montag, 4. Jänner 2027
    task(&mut m, a, "Grundriss", ("2027-01-04", "2027-01-08"), "100");
    let g = task(&mut m, a, "Genehmigung", ("2027-01-11", "2027-01-15"), "20%");
    m.nodes[g].set_attr(TASK_OWNER, Some("Kim"));
    m.nodes[g].set_prop(P_BASELINE, Some("2027-01-07/2027-01-13"));
    let f = task(&mut m, a, "Freigabe", ("", "2027-01-18"), "");
    m.nodes[f].set_prop(P_MILESTONE, Some("true"));
    let b = m.add_child(m.root, "Bau");
    let r = m.add_child(b, "Rohbau");
    task(&mut m, r, "Mauern", ("2027-01-19", ""), "");
    m
}

fn select(view: View) -> Selection {
    Selection { view, ..Default::default() }
}

#[test]
fn gantt_has_real_dates_live_formulas_and_bars() {
    let book = workbook(&plan(), &select(View::Gantt)).unwrap();
    assert_eq!(names(&book), ["Gantt", "Aufgaben"]);
    let s = part(&book, "xl/worksheets/sheet1.xml");
    // Titel, Jahr, Monat, Woche, Tag: die Aufgaben beginnen in Zeile 6
    assert!(cell(&s, "B6").contains("Planung") && cell(&s, "B7").contains("Grundriss"));
    // 4.1.2027 ist in Excel der Tag 46391
    assert_eq!(value(&s, "C7"), "46391");
    assert_eq!(value(&s, "D7"), "46395");
    assert_eq!(value(&s, "E7"), "5");
    assert_eq!(value(&s, "G8"), "0.2");
    // ohne Start bleibt die Zelle leer, der Balken nimmt das Ende
    assert!(!cell(&s, "C9").contains("<v>"));
    // Plan-Spalten H bis J, dahinter ausgeblendet K, L, M
    assert_eq!((value(&s, "K9"), value(&s, "L9")), ("46405".into(), "46405".into()));
    assert_eq!(value(&s, "J8"), "2");
    // Sammelzeile rechnet aus den Zeilen darunter: 5 + 5 + 1 Tage, erledigt 5 + 1
    assert!(cell(&s, "C6").contains("<f>MIN(K7:K9)</f>") && cell(&s, "D6").contains("<f>MAX(L7:L9)</f>"));
    assert_eq!((value(&s, "C6"), value(&s, "D6"), value(&s, "M6")), ("46391".into(), "46405".into(), "11".into()));
    assert!(cell(&s, "G6").contains("SUMPRODUCT(M7:M9,G7:G9)"));
    assert_eq!(value(&s, "G6"), "0.5455");
    // auch über zwei Ebenen: Bau nimmt nur Rohbau
    assert!(cell(&s, "C10").contains("<f>MIN(K11)</f>") && cell(&s, "C11").contains("<f>MIN(K12)</f>"));
    // Zeitachse ab Montag, Tag für Tag
    assert_eq!((value(&s, "N5"), value(&s, "O5")), ("46391".into(), "46392".into()));
    assert!(cell(&s, "N4").contains("KW 1") && cell(&s, "N3").contains("Januar") && cell(&s, "N2").contains("2027"));
    // Balken folgen den Terminen, Heute-Linie und Wochenenden sind dabei, der Meilenstein ist eine Raute
    assert!(s.contains("AND(ISNUMBER($K7),$K7&lt;N$5+1,$L7&gt;=N$5)") && s.contains("TODAY()") && s.contains("WEEKDAY(N$5,2)&gt;5"));
    assert_eq!(s.matches("<v>◆</v>").count(), 1);
    assert!(cell(&s, "AB9").contains("<v>◆</v>"), "18.1. ist der 15. Tag der Achse");
}

#[test]
fn timeline_follows_the_selection_and_the_length() {
    let mut sel = select(View::Gantt);
    (sel.from, sel.to) = (Some("2027-01-06".into()), Some("2027-01-12".into()));
    sel.timeline = Timeline { today: false, year: false, weeks: false };
    let s = part(&workbook(&plan(), &sel).unwrap(), "xl/worksheets/sheet1.xml");
    // Titel, Monat, Tag; genau sieben Tage; Aufgaben außerhalb fehlen
    let days = s.split("<row r=\"3\"").nth(1).unwrap().split("</row>").next().unwrap().matches("<v>").count();
    assert_eq!(days, 7);
    assert!(!s.contains("TODAY()>=") && !s.contains("Mauern") && s.contains("Januar 2027"));
    for (end, step) in [("2028-06-30", "+7"), ("2034-12-31", "EDATE(")] {
        let mut m = plan();
        let root = m.root;
        task(&mut m, root, "Lang", ("2027-01-04", end), "");
        assert!(part(&workbook(&m, &select(View::Gantt)).unwrap(), "xl/worksheets/sheet1.xml").contains(step), "{end}");
    }
}

#[test]
fn odd_dates_and_progress_do_not_break_the_sheet() {
    let mut m = Map::new("M");
    let root = m.root;
    task(&mut m, root, "alt", ("1900-01-01", "2200-12-31"), "fast");
    task(&mut m, root, "rückwärts", ("2027-02-01", "2027-01-01"), "250");
    task(&mut m, root, "halb", ("bald", "2027-01-01"), "NaN");
    let s = part(&workbook(&m, &select(View::Gantt)).unwrap(), "xl/worksheets/sheet1.xml");
    assert_eq!(value(&s, "C4"), "1");
    assert!(cell(&s, "C6").contains("bald") && cell(&s, "G4").contains("fast") && cell(&s, "G6").contains("NaN"));
    assert_eq!(value(&s, "G5"), "1");
    assert!(!s.contains("<v>NaN") && !s.contains("<v>inf"));
}

#[test]
fn kanban_has_columns_cards_and_a_list() {
    let mut m = plan();
    m.add_child(m.root, "Leer");
    let book = workbook(&m, &select(View::Kanban)).unwrap();
    assert_eq!(names(&book), ["Kanban", "Karten"]);
    let s = part(&book, "xl/worksheets/sheet1.xml");
    assert!(cell(&s, "A2").contains("Planung") && cell(&s, "B2").contains("Bau") && cell(&s, "C2").contains("Leer"));
    assert_eq!((value(&s, "A3"), value(&s, "B3"), value(&s, "C3")), ("3".into(), "1".into(), "0".into()));
    let card = cell(&s, "A5");
    assert!(card.contains("Genehmigung") && card.contains("Kim · bis 15.01.2027 · 20 %"), "{card}");
    assert!(cell(&s, "B4").contains("1 Unterpunkt"));
    let list = part(&book, "xl/worksheets/sheet2.xml");
    assert!(cell(&list, "A3").contains("Planung") && cell(&list, "B3").contains("Genehmigung") && list.contains("<autoFilter ref=\"A1:L5\"/>"));
    assert_eq!(value(&list, "D3"), "46402");
}

#[test]
fn everything_together_and_nothing_to_show() {
    let mut s = crate::engine::Session::new(plan());
    s.execute("page.add", serde_json::json!({"title": "Leer"})).unwrap();
    let all = Selection { scope: crate::export::Scope::All, ..select(View::All) };
    let got = names(&workbook(&s.map, &all).unwrap());
    assert_eq!(got.iter().filter(|n| n.starts_with("Gantt")).count(), 1, "{got:?}");
    assert_eq!(got.iter().filter(|n| n.starts_with("Kanban")).count(), 1, "{got:?}");
    assert!(!got.iter().any(|n| n.starts_with("Brainstorming")));
    assert_eq!(names(&workbook(&plan(), &select(View::Map)).unwrap()), ["Mindmap"]);
    assert!(workbook(&Map::new("leer"), &select(View::Gantt)).is_err());
    assert!(workbook(&Map::new("leer"), &select(View::Kanban)).is_err());
    assert!(workbook(&Map::new("leer"), &select(View::All)).is_ok());
}

#[test]
fn a_single_branch_keeps_its_color() {
    let mut m = plan();
    let bau = m.nodes[m.root].children[1];
    m.nodes[bau].color = Some("#123456".into());
    let sel = Selection { branches: vec![bau], ..select(View::Gantt) };
    assert!(part(&workbook(&m, &sel).unwrap(), "xl/styles.xml").contains("FF123456"));
}

/// Was Excel als beschädigte Datei melden würde.
#[test]
fn text_links_and_names_stay_valid() {
    assert_eq!(sheet::cell_text("a\u{1}\u{ffff}<b> _x0041_ _x"), "a&lt;b&gt; _x005F_x0041_ _x");
    assert_eq!(sheet::cell_text(&"😀".repeat(20_000)).encode_utf16().count(), 32_766);
    assert_eq!(sheet::web_link(" https://a.at/x y?q=ä#1 ").as_deref(), Some("https://a.at/x%20y?q=%C3%A4#1"));
    for bad in ["http://[x", "http://", "https://a.at/#1#2", "mailto:", "javascript:1", "plan.pdf", "http://a:b:c/"] {
        assert_eq!(sheet::web_link(bad), None, "{bad}");
    }
    let mut used = Vec::new();
    for t in ["Plan: [1]/2?", "'", "History", "History_", "😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀😀", "Gleich", "gleich"] {
        let n = book::sheet_name(t, &used);
        assert!((1..=31).contains(&n.encode_utf16().count()) && !n.contains([':', '[', ']', '/', '?', '*', '\\']) && !n.starts_with('\''), "{n}");
        assert!(!n.eq_ignore_ascii_case("history") && !used.iter().any(|u: &String| u.to_lowercase() == n.to_lowercase()), "{n}");
        used.push(n);
    }
}

#[test]
fn columns() {
    assert_eq!([0, 25, 26, 701, 702].map(col_name), ["A", "Z", "AA", "ZZ", "AAA"]);
}

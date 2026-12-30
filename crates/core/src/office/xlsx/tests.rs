use super::*;
use crate::model::{P_BASELINE, P_MILESTONE};
use std::io::Read;

fn part(book: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s.replace("&apos;", "'")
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

/// [`workbook`] an einem Tag weit vor den Aufgaben.
fn workbook(map: &Map, sel: &Selection) -> R<Vec<u8>> {
    workbook_on(map, sel, day("2026-06-01"))
}

fn day(iso: &str) -> i64 {
    crate::more::day_number(iso).unwrap()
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
    let days = s.split("<row r=\"4\"").nth(1).unwrap().split("</row>").next().unwrap().matches("<v>").count();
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
    assert_eq!(value(&s, "C5"), "1");
    assert!(cell(&s, "C7").contains("bald") && cell(&s, "G5").contains("fast") && cell(&s, "G7").contains("NaN"));
    assert_eq!(value(&s, "G6"), "1");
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
    assert_eq!(sheet::web_link("tel:+43 1").as_deref(), Some("tel:+43%201"));
    for bad in ["tel:", "tel:abc", "http://[x", "http://", "https://a.at/#1#2", "mailto:", "javascript:1", "plan.pdf", "http://a:b:c/"] {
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

/// „Genehmigung“ folgt „Grundriss“ (Freitag, 8.1.), „Mauern“ mit zwei Tagen Abstand der „Freigabe“ (Montag, 18.1.).
fn linked() -> Map {
    let mut s = crate::engine::Session::new(plan());
    let id = |s: &crate::engine::Session, t: &str| s.map.preorder().into_iter().find(|&i| s.map.nodes[i].text == t).unwrap();
    let (a, b, c, d) = (id(&s, "Grundriss"), id(&s, "Genehmigung"), id(&s, "Freigabe"), id(&s, "Mauern"));
    s.execute("task.link", serde_json::json!({"from": a, "to": b})).unwrap();
    s.execute("task.link", serde_json::json!({"from": c, "to": d, "lag": 2})).unwrap();
    s.map
}

#[test]
fn linked_tasks_follow_their_predecessors() {
    let s = part(&workbook(&linked(), &select(View::Gantt)).unwrap(), "xl/worksheets/sheet1.xml");
    // H Vorgänger, I Frühestens ab, J Dauer, K bis M Plan, ausgeblendet N von, O bis, P Gewicht, Q frei ab
    assert!(cell(&s, "H8").contains("1.1") && cell(&s, "H12").contains("1.3 +2 AT"));
    assert_eq!((value(&s, "I8"), value(&s, "J8")), ("46398".into(), "5".into()));
    assert!(cell(&s, "Q8").contains("<f>MAX(N(O7)+1)</f>") && cell(&s, "Q12").contains("<f>MAX(WORKDAY(N(O9),2)+1)</f>"));
    assert_eq!((value(&s, "Q8"), value(&s, "Q12")), ("46396".into(), "46408".into()));
    assert!(cell(&s, "C8").contains("<f>IF(N(I8)&gt;=Q8,I8,WORKDAY(Q8-1,1))</f>") && cell(&s, "D8").contains("<f>IF(N(J8)&lt;1,C8+0,WORKDAY(C8-1,J8))</f>"));
    assert_eq!((value(&s, "C8"), value(&s, "D8"), value(&s, "C12")), ("46398".into(), "46402".into(), "46408".into()));
    // ohne Ende bleibt das Ende leer; ohne Vorgänger bleiben die Termine zum Eintippen
    assert!(!cell(&s, "D12").contains("<v>") && !cell(&s, "C7").contains("<f>"));
    // Linien und Hinweise
    assert!(s.contains("AND(ISNUMBER($O$7),ISNUMBER($N$8),R$5&gt;$O$7,R$5+1&lt;=$N$8)") && s.contains("<dataValidations count="));
}

#[test]
fn links_that_excel_cannot_follow_keep_their_dates() {
    // vor dem Vorgänger: bleibt stehen und wird rot; am Wochenende: Ende bleibt am Sonntag
    let mut m = linked();
    let id = |m: &Map, t: &str| m.preorder().into_iter().find(|&i| m.nodes[i].text == t).unwrap();
    let g = id(&m, "Genehmigung");
    m.nodes[g].set_attr(TASK_START, Some("2027-01-07"));
    let w = id(&m, "Mauern");
    m.nodes[w].set_attr(TASK_END, Some("2027-01-31"));
    let s = part(&workbook(&m, &select(View::Gantt)).unwrap(), "xl/worksheets/sheet1.xml");
    assert!(!cell(&s, "C8").contains("<f>") && value(&s, "Q8") == "46396" && value(&s, "C8") == "46394");
    assert_eq!(value(&s, "D12"), "46418");
    assert!(cell(&s, "D12").contains("IF(AND(C12=46408,J12=7),46418,"));
    // im Kreis: kein Zirkelbezug
    let (a, b) = (m.ensure_uid(id(&m, "Grundriss")), m.ensure_uid(g));
    let first = id(&m, "Grundriss");
    m.nodes[first].set_prop(crate::model::P_AFTER, Some(&b));
    m.nodes[g].set_prop(crate::model::P_AFTER, Some(&a));
    let s = part(&workbook(&m, &select(View::Gantt)).unwrap(), "xl/worksheets/sheet1.xml");
    assert!(!cell(&s, "C7").contains("<f>") && !cell(&s, "C8").contains("<f>"));
}

#[test]
fn axis_and_today_move_along() {
    let at = |iso: &str| part(&workbook_on(&plan(), &select(View::Gantt), day(iso)).unwrap(), "xl/worksheets/sheet1.xml");
    let s = at("2026-12-23");
    assert!(cell(&s, "D2").contains("<f>TODAY()</f>") && value(&s, "D2") == "46379");
    // heute liegt kurz vor dem ersten Termin: die Achse beginnt mit seiner Woche
    assert!(cell(&s, "K2").contains("<f>MIN(K6:K12)</f>") && value(&s, "K2") == "46391" && value(&s, "D3") == "46379");
    assert!(cell(&s, "N5").contains("<f>D3-WEEKDAY(D3,2)+1</f>") && value(&s, "N5") == "46377");
    assert!(cell(&s, "O5").contains("<f>N5+1</f>") && cell(&s, "N4").contains("WEEKNUM(N5,21)") && cell(&s, "N4").contains("<v>KW 52</v>"));
    // Monat und Jahr über jeder Woche
    assert!(cell(&s, "N3").contains("<v>Dezember</v>") && cell(&s, "U3").contains("<v>Januar</v>") && cell(&s, "AB3").contains("<v>Januar</v>") && cell(&s, "U2").contains("<v>2027</v>"));
    // links Aufgabe und Termine, daneben gleich die Balken um heute
    assert!(at("2027-01-20").contains("<pane xSplit=\"4\" ySplit=\"5\" topLeftCell=\"N6\"") && at("2027-01-26").contains("topLeftCell=\"U6\""));
    // weit weg: die Achse beginnt mit dem ersten Termin
    assert_eq!(value(&at("2026-06-01"), "N5"), "46391");
    assert_eq!(value(&at("2030-01-01"), "N5"), "46391");
    assert!(part(&workbook(&plan(), &select(View::Gantt)).unwrap(), "xl/workbook.xml").contains("fullCalcOnLoad"));
}

#[test]
fn lists_show_relations_and_the_dates_of_the_gantt_sheet() {
    let mut m = plan();
    let id = |m: &Map, t: &str| m.preorder().into_iter().find(|&i| m.nodes[i].text == t).unwrap();
    let (a, b) = (id(&m, "Grundriss"), id(&m, "Freigabe"));
    m.arrows.push(crate::model::Arrow { from: a, to: b, label: "braucht".into(), color: None, bend: None, look: None });
    let book = workbook(&m, &select(View::Gantt)).unwrap();
    let s = part(&book, "xl/worksheets/sheet2.xml");
    // Aufgaben: Ebenen in C bis F, dann Notiz, Link, Start (I)
    assert!(cell(&s, "I4").contains("<f>IF('Gantt'!$C$7=&quot;&quot;,&quot;&quot;,'Gantt'!$C$7)</f>") && value(&s, "I4") == "46391");
    assert!(cell(&s, "O1").contains("Beziehung") && cell(&s, "O4").contains("→ Freigabe (braucht)") && cell(&s, "O6").contains("← Grundriss (braucht)"));
    assert!(s.contains("<hyperlink ref=\"O4\" location=\"'Aufgaben'!B6\"/>"));
    // bei „Alles“ steht die Liste vorne und folgt trotzdem dem Gantt-Blatt
    let book = workbook(&m, &select(View::All)).unwrap();
    assert_eq!(names(&book), ["Mindmap", "Gantt", "Kanban", "Karten"]);
    assert!(part(&book, "xl/worksheets/sheet1.xml").contains("'Gantt'!$C$7") && part(&book, "xl/worksheets/sheet4.xml").contains("'Gantt'!$C$7"));
}

#[test]
fn numbers_in_tables() {
    let n = table::number;
    for (t, v, f) in [
        ("12", 12.0, "0"),
        ("-7", -7.0, "0"),
        ("0", 0.0, "0"),
        ("1,50", 1.5, "0.00"),
        ("3.25", 3.25, "0.00"),
        ("0,5", 0.5, "0.0"),
        ("12.400", 12400.0, "#,##0"),
        ("1.234.567,8", 1234567.8, "#,##0.0"),
        ("1,234.5", 1234.5, "#,##0.0"),
        ("12 %", 0.12, "0\" \"%"),
        ("€ 30", 30.0, "\"€ \"0"),
        ("1.234,00 €", 1234.0, "#,##0.00\" €\""),
    ] {
        assert_eq!(n(t), Some((v, f.to_string())), "{t}");
    }
    for t in ["", "0664", "24.12", "1.2.3", "3 Stück", "2026-12-24", "12345678901234567", "A1", "01,5", "5-6"] {
        assert_eq!(n(t), None, "{t}");
    }
}

#[test]
fn every_table_gets_its_own_sheet() {
    let mut m = Map::new("Projekt");
    let a = m.add_child(m.root, "Kosten");
    let mut t = crate::table::Table::new(4, 3);
    for (r, row) in [["Posten", "Betrag", "Nr."], ["Holz", "1.200", "01"], ["Stahl", "300", "02"], ["Summe", "", ""]].iter().enumerate() {
        t.cells[r] = row.iter().map(|s| s.to_string()).collect();
    }
    t.set_formula(3, 1, Some("=SUM(ABOVE)"), None).unwrap();
    t.merge(3, 1, 1, 2).unwrap();
    t.store(&mut m.nodes[a]);
    for book in [xlsx(&m).unwrap(), workbook(&m, &select(View::Map)).unwrap()] {
        assert_eq!(names(&book), ["Mindmap", "Kosten"]);
        let s = part(&book, "xl/worksheets/sheet2.xml");
        assert_eq!(value(&s, "B2"), "1200");
        assert!(cell(&s, "C2").contains("inlineStr"));
        assert!(cell(&s, "B4").contains("<f>SUM(B1:B3)</f><v>1500</v>"));
        assert!(s.contains("<mergeCell ref=\"B4:C4\"/>"));
        assert!(part(&book, "xl/worksheets/sheet1.xml").contains("location=\"'Kosten'!A1\""));
    }
}

#[test]
fn topics_keep_their_text_format() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Rot");
    let b = m.add_child(a, "Markiert");
    m.add_child(a, "Schlicht");
    let n = &mut m.nodes[a];
    (n.not_bold, n.italic, n.font_scale, n.font, n.text_color) = (true, true, Some(1.5), Some("Lato".into()), Some("#c00000".into()));
    crate::look::set_underline(n, Some(crate::look::Underline::Double));
    m.nodes[b].background = Some("#1f3a93".into());
    let book = workbook(&m, &select(View::Map)).unwrap();
    let (sheet, styles) = (part(&book, "xl/worksheets/sheet1.xml"), part(&book, "xl/styles.xml"));
    // Zellformat einer Zelle: Schrift und Füllung
    let look = |at: &str| {
        let i: usize = cell(&sheet, at).split(" s=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
        let xf = styles.split("<cellXfs").nth(1).unwrap().split("<xf ").nth(i + 1).unwrap().to_string();
        let id = |k: &str| xf.split(&format!("{k}=\"")).nth(1).unwrap().split('"').next().unwrap().parse::<usize>().unwrap();
        (styles.split("<font>").nth(id("fontId") + 1).unwrap().split("</font>").next().unwrap().to_string(), styles.split("<fill>").nth(id("fillId") + 1).unwrap().to_string())
    };
    assert_eq!(look("D3").0, r#"<i/><u val="double"/><sz val="17"/><color rgb="FFC00000"/><name val="Lato"/><family val="2"/>"#);
    let (font, fill) = look("E4");
    assert!(font.contains("FFFFFFFF") && fill.contains("FF1F3A93"), "{font} {fill}");
    assert_eq!(look("E5").0, r#"<sz val="11"/><name val="Calibri"/><family val="2"/>"#);
}

use super::*;

#[test]
fn a4_landscape_and_roundtrip() {
    let mut p = PageSetup::default();
    let (w, h) = p.page_pt(300.0, 100.0);
    assert!(w > h && (w - 297.0 * MM_TO_PT).abs() < 0.1);
    p.paper = "custom".into();
    p.custom = (420.0, 200.0);
    p.orientation = Orientation::Portrait;
    assert_eq!(PageSetup::decode(&p.encode()), p);
    p.canvas = true;
    assert_eq!(PageSetup::decode(&p.encode()), p);
    // ältere Dateien ohne Feld: Arbeitsfläche unbegrenzt
    assert!(!PageSetup::decode("A3|500x300|auto|10|true").canvas);
}

#[test]
fn fit_and_labels() {
    let mut p = PageSetup { canvas: true, ..Default::default() };
    let (pw, ph, z) = p.fit(1000.0, 400.0);
    assert!(pw > ph);
    assert!((1000.0 * z - (pw - 2.0 * 10.0 * MM_TO_PT)).abs() < 0.5);
    assert_eq!(p.short_label(1000.0, 400.0), "A4 quer");
    p.orientation = Orientation::Portrait;
    assert_eq!(p.short_label(1000.0, 400.0), "A4 hoch");
    p.canvas = false;
    assert_eq!(p.short_label(1.0, 1.0), "Unbegrenzt");
}

/// Originalgröße: Schrift bleibt gleich groß, A3 bietet mehr Platz als A4, große Maps
/// gehen auf mehrere Seiten.
#[test]
fn sheets_keep_real_size() {
    let a4 = PageSetup { canvas: true, ..Default::default() };
    let s = a4.sheets((0.0, 0.0, 300.0, 200.0));
    assert_eq!((s.cols, s.rows, s.scale), (1, 1, 1.0));
    assert!(s.page.0 > s.page.1, "breite Map: quer");
    let big = (0.0, 0.0, 1100.0, 500.0);
    let s4 = a4.sheets(big);
    assert_eq!(s4.scale, 1.0);
    assert!(s4.count() >= 2);
    let a3 = PageSetup { paper: "A3".into(), canvas: true, ..Default::default() };
    let s3 = a3.sheets(big);
    assert!(s3.count() < s4.count());
    let (ww, wh) = s3.world_size();
    assert!(ww >= 1100.0 && wh >= 500.0);
    assert!((s3.origin.0 + ww / 2.0 - 550.0).abs() < 0.01);
    // verkleinern: eine Seite
    let fit = PageSetup { fit_one: true, ..a4.clone() };
    let sf = fit.sheets(big);
    assert_eq!(sf.count(), 1);
    assert!(sf.scale < 1.0);
    assert_eq!(PageSetup::decode(&fit.encode()), fit);
    // Maßstab 50 %: halb so viel Papier
    let half = PageSetup { scale_pct: 50.0, ..a4.clone() };
    let sh = half.sheets(big);
    assert_eq!((sh.count(), sh.scale), (1, 0.5));
}

/// Die Seiteneinrichtung steht in der Gestaltung der Map, die „;“ und „=“ als Trenner nutzt.
#[test]
fn title_block_survives_map_style() {
    let mut p = PageSetup { canvas: true, ..Default::default() };
    p.title_block.on = true;
    p.title_block.fields = vec![("Titel".into(), "{titel}".into()), ("Projekt: A; B=C, D".into(), "x|y%".into())];
    let st = crate::model::MapStyle { page: Some(p.encode()), ..Default::default() };
    let back = crate::model::MapStyle::decode(&st.encode());
    assert_eq!(PageSetup::decode(back.page.as_deref().unwrap()), p);
}

#[test]
fn header_roundtrip_and_fields() {
    let p = PageSetup { header: ["{titel}".into(), "A|B; c=d 50%".into(), "Seite {seite} von {seiten}".into()], footer: ["x|y".into(), String::new(), "{seite}".into()], scale_pct: 75.0, ..Default::default() };
    let q = PageSetup::decode(&p.encode());
    assert_eq!(q, p);
    assert!(!p.encode().contains(';') && !p.encode().contains('='));
    let v = PageVars { title: "Plan".into(), file: "plan.mm".into(), date: "2026-12-16".into(), page: 2, pages: 3, scale: "100 %".into(), format: "A4 quer".into() };
    assert_eq!(q.header_text(2, &v), "Seite 2 von 3");
    assert_eq!(q.header_text(0, &v), "Plan");
    assert_eq!(q.footer_text(2, &v), "2");
    assert_eq!(v.fill("{maßstab} · {format}"), "100 % · A4 quer");
}

#[test]
fn title_block_roundtrip_layout_and_reserve() {
    let mut p = PageSetup { canvas: true, ..Default::default() };
    // ältere Dateien ohne Schriftkopf
    assert_eq!(PageSetup::decode(&p.encode()).title_block, TitleBlock::default());
    p.title_block = TitleBlock { on: true, corner: Corner::TopLeft, pages: TbPages::Last, fields: TITLE_BLOCK_PRESETS[0].fields_owned(), ..Default::default() };
    p.title_block.fields[1].1 = "A=B; C|D 5%".into();
    assert_eq!(PageSetup::decode(&p.encode()), p);
    // Felder: Titel über die ganze Breite, dann 3 Spalten, das letzte füllt die Zeile
    let page = p.page_pt(100.0, 100.0);
    let m = p.margin_mm * MM_TO_PT;
    let ((x, y, w, h), cells) = p.title_block.cells(page, m);
    assert_eq!(cells.len(), TITLE_BLOCK_PRESETS[0].fields.len());
    assert!((x - m).abs() < 0.01 && (y - m).abs() < 0.01);
    assert!((cells[0].w - w).abs() < 0.01 && cells[0].big);
    let last = cells.last().unwrap();
    assert!((last.x + last.w - (x + w)).abs() < 0.01 && (last.y + last.h - (y + h)).abs() < 0.01);
    assert!(p.title_block.on_page(3, 3) && !p.title_block.on_page(1, 3));
    // die Map bekommt weniger Platz: eingepasst kleiner, im Maßstab eher eine Seite mehr
    let fit = PageSetup { fit_one: true, ..p.clone() };
    let plain = PageSetup { fit_one: true, title_block: TitleBlock::default(), ..p.clone() };
    assert!(fit.fit(400.0, 600.0).2 < plain.fit(400.0, 600.0).2);
    let tall = (0.0, 0.0, 400.0, 700.0);
    assert!(p.sheets(tall).count() >= PageSetup { title_block: TitleBlock::default(), ..p.clone() }.sheets(tall).count());
    // ausgeschaltet: kein Platzbedarf
    p.title_block.on = false;
    assert_eq!(p.title_block.reserve(page.0, m), 0.0);
    assert_eq!(PageSetup::decode(&p.encode()), p);
}

/// Eigene Aufteilung: Zeilen nach Breite gepackt, große Zeilen höher, letzte Zelle füllt.
#[test]
fn title_block_custom_layout() {
    let pr = TbPreset::find("iso7200").unwrap();
    let mut p = PageSetup { canvas: true, ..Default::default() };
    p.title_block = TitleBlock { on: true, fields: pr.fields_owned(), layout: pr.layout_owned(), ..Default::default() };
    assert!(p.title_block.custom_layout());
    assert_eq!(PageSetup::decode(&p.encode()), p);
    let page = (420.0 * MM_TO_PT, 297.0 * MM_TO_PT);
    let ((x, y, w, h), cells) = p.title_cells(page);
    assert!((w - 144.0 * MM_TO_PT).abs() < 0.1);
    assert_eq!(cells.len(), pr.fields.len());
    // Titel 6/12 über zwei Zeilen, daneben zwei Felder übereinander
    assert!((cells[0].w - w / 2.0).abs() < 0.1 && cells[0].big);
    assert!((cells[1].x - (x + w / 2.0)).abs() < 0.1 && (cells[1].y - y).abs() < 0.1);
    assert!((cells[0].h - 2.0 * cells[1].h).abs() < 0.1 && (cells[3].y - (y + cells[1].h)).abs() < 0.1 && (cells[3].x - cells[1].x).abs() < 0.1);
    // jede Zeile endet am rechten Rand, die letzte unten
    for c in &cells {
        assert!(c.x + c.w <= x + w + 0.01 && c.y + c.h <= y + h + 0.01, "{c:?}");
    }
    let last = cells.last().unwrap();
    assert!((last.x + last.w - (x + w)).abs() < 0.01 && (last.y + last.h - (y + h)).abs() < 0.01);
    // Felder nicht überlappend
    for (i, a) in cells.iter().enumerate() {
        for b in &cells[i + 1..] {
            let ov = a.x < b.x + b.w - 0.01 && b.x < a.x + a.w - 0.01 && a.y < b.y + b.h - 0.01 && b.y < a.y + a.h - 0.01;
            assert!(!ov, "{a:?} {b:?}");
        }
    }
    // Feld einfügen, verschieben, löschen hält die Aufteilung gleich lang
    let tb = &mut p.title_block;
    tb.insert_field(1, ("X".into(), String::new()), TbSpan::new(3, false));
    tb.move_field(1, 5);
    assert_eq!(tb.layout[5], TbSpan::new(3, false));
    tb.remove_field(5);
    assert!(tb.custom_layout() && tb.layout == pr.layout_owned());
    // automatische Aufteilung ausgeschrieben ergibt dieselben Zellen
    let mut auto = TitleBlock { on: true, fields: TITLE_BLOCK_PRESETS[0].fields_owned(), ..Default::default() };
    let before = auto.cells_in((0.0, 0.0, 600.0, 800.0));
    auto.make_layout_explicit(auto.width_mm * MM_TO_PT);
    assert!(auto.custom_layout());
    assert_eq!(auto.cells_in((0.0, 0.0, 600.0, 800.0)), before);
}

/// Normrahmen nach ISO 5457: Heftrand 20 mm, sonst 10 mm, gerade Feldzahl, Schriftkopf bündig.
#[test]
fn norm_frame() {
    let mut p = PageSetup { canvas: true, paper: "A3".into(), orientation: Orientation::Landscape, ..Default::default() };
    p.frame = Frame { kind: FrameKind::Norm, filing: true, zones: true };
    assert_eq!(PageSetup::decode(&p.encode()), p);
    let page = p.page_pt(1.0, 1.0);
    let parts = p.frame.parts(page);
    let (ix, iy, iw, ih) = parts.inner;
    assert!((ix - 20.0 * MM_TO_PT).abs() < 0.01 && (iy - 10.0 * MM_TO_PT).abs() < 0.01);
    assert!((ix + iw - (page.0 - 10.0 * MM_TO_PT)).abs() < 0.01 && (iy + ih - (page.1 - 10.0 * MM_TO_PT)).abs() < 0.01);
    // A3 quer: 8 Felder waagrecht (1–8), 6 senkrecht (A–F), je oben/unten bzw. links/rechts
    assert_eq!((zone_count(iw), zone_count(ih)), (8, 6));
    assert!(parts.labels.iter().any(|l| l.1 == "8") && parts.labels.iter().any(|l| l.1 == "F") && !parts.labels.iter().any(|l| l.1 == "G"));
    assert_eq!(parts.labels.len(), 2 * (8 + 6));
    // A4 hoch: 4 × 6
    let a4 = (210.0 * MM_TO_PT, 297.0 * MM_TO_PT);
    let i4 = p.frame.parts(a4).inner;
    assert_eq!((zone_count(i4.2), zone_count(i4.3)), (4, 6));
    // Schriftkopf rechts unten bündig an der Rahmenlinie
    p.title_block = TitleBlock { on: true, fields: TITLE_BLOCK_PRESETS[0].fields_owned(), ..Default::default() };
    let ((x, y, w, h), _) = p.title_cells(page);
    assert!((x + w - (ix + iw)).abs() < 0.01 && (y + h - (iy + ih)).abs() < 0.01);
    // die Map bleibt innerhalb des Rahmens und über dem Schriftkopf
    let fit = PageSetup { fit_one: true, ..p.clone() };
    let content = (0.0, 0.0, 800.0, 500.0);
    let sh = fit.sheets(content);
    let z = sh.scale;
    let left = (0.0 - sh.origin.0) * z;
    let right = (800.0 - sh.origin.0) * z;
    let bottom = (500.0 - sh.origin.1) * z;
    assert!(left >= ix + p.margin_mm * MM_TO_PT - 0.5, "{left}");
    assert!(right <= ix + iw - p.margin_mm * MM_TO_PT + 0.5, "{right}");
    assert!(bottom <= y + 0.5, "{bottom} {y}");
    // einfacher Rahmen: eine Linie, kein Text
    p.frame.kind = FrameKind::Simple;
    let s = p.frame.parts(page);
    assert_eq!((s.lines.len(), s.labels.len()), (4, 0));
    assert_eq!(FrameKind::parse("iso"), Some(FrameKind::Norm));
}

/// Blatt fixieren (Standard): Zweig verschieben verschiebt das Blatt nicht; ragt die Map
/// hinaus, kommen Blätter am Rand dazu, die vorhandenen bleiben liegen.
#[test]
fn fixed_sheet_stays_when_branches_move() {
    let mut p = PageSetup { canvas: true, orientation: Orientation::Landscape, ..Default::default() };
    assert!(p.fixed && p.pin.is_none());
    let map = (0.0, 0.0, 400.0, 200.0);
    let pin = p.pin_needed(map).expect("Lage festhalten");
    p.pin = Some(pin);
    assert!(p.pin_needed(map).is_none());
    assert_eq!(p.sheets(map), pin);
    // Zweig etwas nach rechts: Map wird breiter, Blatt bleibt
    let moved = (0.0, 0.0, 500.0, 200.0);
    assert_eq!(p.sheets(moved), pin);
    assert_ne!(p.sheets_auto(moved).origin, pin.origin);
    // weit nach rechts: eine Spalte mehr, gleicher Ursprung
    let far = (0.0, 0.0, 400.0 + pin.page.0, 200.0);
    let s = p.sheets(far);
    assert_eq!((s.origin, s.cols, s.rows), (pin.origin, pin.cols + 1, pin.rows));
    // weit nach links: Ursprung um genau ein Blatt verschoben
    let left = (-pin.page.0, 0.0, 400.0 + pin.page.0, 200.0);
    let s = p.sheets(left);
    assert!((s.origin.0 - (pin.origin.0 - pin.page.0)).abs() < 0.01 && s.origin.1 == pin.origin.1 && s.cols == pin.cols + 1);
    // Lage überlebt Speichern und Laden
    let back = PageSetup::decode(&p.encode());
    assert_eq!(back, p);
    // anderes Papier oder anderer Maßstab: neu festhalten
    let a3 = PageSetup { paper: "A3".into(), ..p.clone() };
    assert!(a3.pin_needed(map).is_some());
    let half = PageSetup { scale_pct: 50.0, ..p.clone() };
    assert!(half.pin_needed(map).is_some());
    // ausgeschaltet: Blatt folgt wieder der Map; das bleibt beim Speichern erhalten
    let free = PageSetup { fixed: false, pin: None, ..p.clone() };
    assert_eq!(free.sheets(moved), free.sheets_auto(moved));
    assert!(free.pin_needed(map).is_none());
    assert_eq!(PageSetup::decode(&free.encode()), free);
    // ältere Dateien ohne Angabe: fixiert
    assert!(PageSetup::decode("A3|500x300|auto|10|true|true").fixed);
}

/// Nahe am Rahmen kommt kein Blatt dazu, erst wenn die Map über die Papierkante ragt.
#[test]
fn fixed_sheet_grows_only_past_the_paper_edge() {
    let mut p = PageSetup { canvas: true, orientation: Orientation::Landscape, ..Default::default() };
    p.frame.kind = FrameKind::Norm;
    let pin = p.pin_needed((0.0, 0.0, 400.0, 200.0)).unwrap();
    p.pin = Some(pin);
    let ((x, y), (w, h)) = (pin.origin, pin.world_size());
    for overflow in [Overflow::Add, Overflow::Follow] {
        p.overflow = overflow;
        // bis an die Papierkante, also über Rand und Rahmenlinie hinweg
        let full = (x, y, w, h);
        assert_eq!(p.sheets(full), pin);
        assert!(p.pin_needed(full).is_none());
    }
    p.overflow = Overflow::Add;
    // jede Seite für sich: 2 pt über die Kante bringen genau ein Blatt
    for (c, cols, rows) in [((x - 2.0, y, w, h), 1, 0), ((x, y - 2.0, w, h), 0, 1), ((x + 2.0, y, w, h), 1, 0), ((x, y + 2.0, w, h), 0, 1)] {
        let s = p.sheets(c);
        assert_eq!((s.cols, s.rows), (pin.cols + cols, pin.rows + rows), "{c:?}");
    }
}

/// Einstellbares Verhalten des fixierten Blatts: hinausragen, neu mittig, Mitte behalten.
#[test]
fn fixed_sheet_behaviour_is_adjustable() {
    let mut p = PageSetup { canvas: true, orientation: Orientation::Landscape, ..Default::default() };
    let map = (0.0, 0.0, 400.0, 200.0);
    let pin = p.pin_needed(map).unwrap();
    p.pin = Some(pin);
    let far = (0.0, 0.0, 400.0 + pin.page.0, 200.0);
    // Blatt bleibt: keine Blätter dazu, keine neue Lage
    p.overflow = Overflow::Stay;
    assert_eq!(p.sheets(far), pin);
    assert!(p.pin_needed(far).is_none());
    // Neu mittig: ragt die Map hinaus, gilt die Lage ohne Fixierung
    p.overflow = Overflow::Follow;
    assert!(p.pin_needed((0.0, 0.0, 500.0, 200.0)).is_none());
    assert_eq!(p.pin_needed(far), Some(p.sheets_auto(far)));
    // Mitte behalten: anderer Maßstab legt das Blatt um dieselbe Mitte
    p.overflow = Overflow::Add;
    p.on_change = OnChange::Keep;
    let moved = (300.0, 100.0, 400.0, 200.0);
    let half = PageSetup { scale_pct: 50.0, ..p.clone() };
    let n = half.pin_needed(moved).unwrap();
    let mid = |s: Sheets| (s.origin.0 + s.world_size().0 / 2.0, s.origin.1 + s.world_size().1 / 2.0);
    let (a, b) = (mid(n), mid(pin));
    assert!((a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
    p.on_change = OnChange::Center;
    let half = PageSetup { scale_pct: 50.0, ..p.clone() };
    assert_eq!(half.pin_needed(moved), Some(half.sheets_auto(moved)));
    // speichern und laden, auch ohne festgehaltene Lage
    p.overflow = Overflow::Stay;
    p.on_change = OnChange::Keep;
    assert_eq!(PageSetup::decode(&p.encode()), p);
    p.pin = None;
    assert_eq!(PageSetup::decode(&p.encode()), p);
    p.fixed = false;
    assert_eq!(PageSetup::decode(&p.encode()), p);
}

#[test]
fn margins_per_side_and_guides() {
    let mut s = crate::engine::Session::default();
    s.execute("style.paper", serde_json::json!({"paper": "A4", "orientation": "portrait", "margins": {"left": 30, "bottom": 15}, "guides": {"info": false}, "printColor": false, "color": "#fdf6e3"})).unwrap();
    let p = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(p.margins(), [30.0, 10.0, 10.0, 15.0]);
    assert_eq!(p.guides, Guides { info: false, ..Default::default() });
    assert!(!p.background);
    assert_eq!(s.map.style.background.as_deref(), Some("#fdf6e3"));
    assert_eq!(PageSetup::decode(&p.encode()), p);
    // die Map liegt mittig im freien Bereich, nicht mittig auf dem Blatt
    let c = (0.0, 0.0, 200.0, 100.0);
    let sh = p.sheets_auto(c);
    let [l, t, r, b] = p.insets();
    let left = c.0 - sh.origin.0 - l;
    let right = sh.origin.0 + sh.world_size().0 - r - (c.0 + c.2);
    let top = c.1 - sh.origin.1 - t;
    let bottom = sh.origin.1 + sh.world_size().1 - b - (c.1 + c.3);
    assert!((left - right).abs() < 0.1 && (top - bottom).abs() < 0.1, "{left} {right} {top} {bottom}");
    // Vorlage, dann wieder ein gemeinsamer Rand
    s.execute("style.paper", serde_json::json!({"margins": "wide"})).unwrap();
    let p = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(p.margin_preset(), Some("wide"));
    // Normblatt-Vorlage nimmt die Ränder mit
    s.execute("style.paper", serde_json::json!({"titleBlock": {"on": true, "reset": true}})).unwrap();
    let p = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    let t = crate::sheet::SheetTemplate::from_setup("x", "", &p, true);
    let back = crate::sheet::SheetTemplate::from_json(&t.to_json()).unwrap();
    let mut q = PageSetup::default();
    back.apply(&mut q);
    assert_eq!(q.margins(), p.margins());
    s.execute("style.paper", serde_json::json!({"margin": 12})).unwrap();
    let v = s.execute("inspect.page", serde_json::json!({})).unwrap();
    assert_eq!(v["margins"]["left"].as_f64(), Some(12.0));
    assert!(s.execute("style.paper", serde_json::json!({"margins": "riesig"})).is_err());
}

/// Was `inspect.page` über den Schriftkopf sagt, lässt sich unverändert wieder setzen.
#[test]
fn title_block_reads_back() {
    use serde_json::json;
    let mut s = crate::engine::Session::default();
    s.execute("style.paper", json!({"titleBlock": {"preset": "meeting", "size": 110, "corner": "tl", "pages": "first", "set": {"index": 1, "value": "Montag"}}})).unwrap();
    let page = s.map.style.page.clone();
    let tb = s.execute("inspect.page", json!({})).unwrap()["titleBlock"].clone();
    assert_eq!((tb["on"].as_bool(), tb["corner"].as_str(), tb["pages"].as_str()), (Some(true), Some("tl"), Some("first")));
    assert_eq!(tb["fields"][1], json!(["Termin", "Montag", 4, false, 1]));
    s.execute("style.paper", json!({"titleBlock": {"preset": "compact", "size": 60}})).unwrap();
    s.execute("style.paper", json!({"titleBlock": tb})).unwrap();
    assert_eq!(s.map.style.page, page);
    // Papier für den Druck auch ohne Blatt auf der Arbeitsfläche
    s.execute("style.paper", json!({"paper": "A3", "canvas": false})).unwrap();
    let v = s.execute("inspect.page", json!({})).unwrap();
    assert_eq!((v["paper"].as_str(), v["printPaper"].as_str(), v["canvas"].as_bool()), (Some("none"), Some("A3"), Some(false)));
}

/// Eine Vorlage mit Rändern je Seite, aber ohne den gemeinsamen Rand älterer Dateien.
#[test]
fn template_with_side_margins_only() {
    let mut json = crate::sheet::builtin().remove(0).to_json();
    json["margins"] = serde_json::json!([20.0, 10.0, 10.0, 15.0]);
    json.as_object_mut().unwrap().remove("margin");
    let t = crate::sheet::SheetTemplate::from_json(&json).unwrap();
    let mut ps = PageSetup::default();
    t.apply(&mut ps);
    assert_eq!(ps.margins(), [20.0, 10.0, 10.0, 15.0]);
}

/// Schriftköpfe sind kleiner als die Norm, auch in älteren Dateien; die Größe ändert Breite,
/// Zeilen und Schrift gemeinsam.
#[test]
fn title_block_size() {
    let page = (420.0 * MM_TO_PT, 297.0 * MM_TO_PT);
    let old = |w: &str| PageSetup::decode(&format!("A3|500x300|landscape|10|true|true|false|100||||on:br:all{w}|Titel:{{titel}},Datum:{{datum}}"));
    let width = |p: &PageSetup| p.title_cells(page).0 .2 / MM_TO_PT;
    assert_eq!(old("").title_block.size_pct, TB_SIZE_NEW);
    assert!((width(&old("")) - 144.0).abs() < 0.1);
    // eine von Hand gewählte Breite bleibt, auch nach dem Speichern
    let kept = old(":220");
    assert!((width(&kept) - 220.0).abs() < 0.1 && kept.title_block.size_pct == TB_SIZE_NEW);
    assert_eq!(PageSetup::decode(&kept.encode()), kept);
    for pr in TITLE_BLOCK_PRESETS {
        let mut p = PageSetup { canvas: true, ..Default::default() };
        crate::sheet::SheetTemplate::from_preset(pr).apply(&mut p);
        assert_eq!(p.title_block.size_pct, TB_SIZE_NEW, "{}", pr.id);
        assert_eq!(PageSetup::decode(&p.encode()), p, "{}", pr.id);
        let small = p.title_cells(page);
        p.title_block.resize(100.0);
        let norm = p.title_cells(page);
        assert!((small.0 .3 / norm.0 .3 - 0.8).abs() < 0.001, "{}", pr.id);
        // jede Größe: Bezeichnung und Inhalt passen übereinander in ihr Feld
        for (pct, _) in TB_SIZES {
            p.title_block.resize(pct);
            let (label, value, title) = p.title_block.fonts();
            let (_, over, under) = p.title_block.padding();
            for c in p.title_cells(page).1 {
                let need = if c.big { title * 0.72 } else { value * 0.72 + under };
                assert!(over + label + need <= c.h, "{} {pct}", pr.id);
            }
        }
    }
    // Breite allein: Zeilenhöhe bleibt; Grenzen gelten
    let mut p = old("");
    let h = p.title_cells(page).0 .3;
    p.title_block.set_box_mm(120.0);
    let b = p.title_cells(page).0;
    assert!((b.2 - 120.0 * MM_TO_PT).abs() < 0.1 && (b.3 - h).abs() < 0.1);
    p.title_block.resize(5.0);
    assert_eq!(p.title_block.size_pct, TB_SIZE_MIN);
    p.title_block.resize(f32::NAN);
    assert_eq!(p.title_block.size_pct, TB_SIZE_MIN);
}

/// Die Felder jeder Vorlage füllen den Kasten lückenlos, auch wenn eins davon entfernt wird,
/// solange sich die Lücke mit den Nachbarn schließen lässt.
#[test]
fn title_block_grid_has_no_gaps() {
    let page = (420.0 * MM_TO_PT, 297.0 * MM_TO_PT);
    let area = |cells: &[TbCell]| cells.iter().map(|c| c.w * c.h).sum::<f32>();
    for pr in TITLE_BLOCK_PRESETS {
        let mut p = PageSetup { canvas: true, ..Default::default() };
        crate::sheet::SheetTemplate::from_preset(pr).apply(&mut p);
        let (b, cells) = p.title_cells(page);
        assert!((area(&cells) / (b.2 * b.3) - 1.0).abs() < 0.001, "{}: Lücke", pr.id);
        for i in 0..pr.fields.len() {
            let mut q = p.clone();
            q.title_block.remove_field(i);
            let (b, cells) = q.title_cells(page);
            assert!(area(&cells) <= b.2 * b.3 * 1.001, "{}: Felder überlappen", pr.id);
        }
    }
    // hohes Feld: die folgenden stehen daneben, die Zeile darunter beginnt am Rand
    let f = |n: usize| (0..n).map(|i| (format!("F{i}"), String::new())).collect::<Vec<_>>();
    let tb = TitleBlock { on: true, fields: f(4), layout: vec![TbSpan::new(8, true).tall(2), TbSpan::new(4, false), TbSpan::new(4, false), TbSpan::new(3, false)], ..Default::default() };
    let ((x, y, w, h), c) = tb.cells_in((0.0, 0.0, 600.0, 800.0));
    assert!((c[0].h - h * 2.0 / 3.0).abs() < 0.01 && (c[2].y - (y + h / 3.0)).abs() < 0.01 && c[1].x == c[2].x);
    assert!(c[3].x == x && (c[3].w - w).abs() < 0.01 && (c[3].y - (y + h * 2.0 / 3.0)).abs() < 0.01);
}

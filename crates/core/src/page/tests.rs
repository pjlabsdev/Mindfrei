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
    let p = PageSetup { header: ["{titel}".into(), "A|B; c=d 50%".into(), "Seite {seite} von {seiten}".into()], scale_pct: 75.0, ..Default::default() };
    let q = PageSetup::decode(&p.encode());
    assert_eq!(q, p);
    assert!(!p.encode().contains(';') && !p.encode().contains('='));
    let v = PageVars { title: "Plan".into(), file: "plan.mm".into(), date: "2026-12-16".into(), page: 2, pages: 3, scale: "100 %".into(), format: "A4 quer".into() };
    assert_eq!(q.header_text(2, &v), "Seite 2 von 3");
    assert_eq!(q.header_text(0, &v), "Plan");
    assert_eq!(v.fill("{maßstab} · {format}"), "100 % · A4 quer");
}

#[test]
fn title_block_roundtrip_layout_and_reserve() {
    let mut p = PageSetup { canvas: true, ..Default::default() };
    // ältere Dateien ohne Schriftkopf
    assert_eq!(PageSetup::decode(&p.encode()).title_block, TitleBlock::default());
    p.title_block = TitleBlock { on: true, corner: Corner::TopLeft, pages: TbPages::Last, fields: TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect() };
    p.title_block.fields[1].1 = "A=B; C|D 5%".into();
    assert_eq!(PageSetup::decode(&p.encode()), p);
    // Felder: Titel über die ganze Breite, dann 3 Spalten, das letzte füllt die Zeile
    let page = p.page_pt(100.0, 100.0);
    let m = p.margin_mm * MM_TO_PT;
    let ((x, y, w, h), cells) = p.title_block.cells(page, m);
    assert_eq!(cells.len(), TITLE_BLOCK_DEFAULT.len());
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

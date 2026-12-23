use super::*;
use crate::engine::Session;
use crate::model::Map;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-normblatt-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
use std::path::PathBuf;

#[test]
fn builtin_templates_are_valid() {
    let all = builtin();
    assert_eq!(all.len(), 20);
    for t in &all {
        assert!(t.title_block.fields.len() <= TITLE_BLOCK_MAX, "{}", t.id);
        let tb = &t.title_block;
        assert!(tb.layout.is_empty() || tb.custom_layout(), "{}: Aufteilung passt nicht zu den Feldern", t.id);
        assert!(tb.layout[0].big, "{}: erstes Feld ist der Titel", t.id);
        // über JSON hin und zurück gleich
        let back = SheetTemplate::from_json(&t.to_json()).unwrap();
        assert_eq!(back.title_block, t.title_block, "{}", t.id);
        assert_eq!(back.frame, t.frame);
    }
    let ids: std::collections::HashSet<_> = all.iter().map(|t| t.id.clone()).collect();
    assert_eq!(ids.len(), all.len());
}

#[test]
fn library_save_rename_delete_default_import_export() {
    let dir = temp("lib");
    let mut ps = PageSetup { canvas: true, paper: "A3".into(), ..Default::default() };
    SheetTemplate::from_preset(TbPreset::find("iso7200").unwrap()).apply(&mut ps);
    ps.title_block.fields[1].1 = "MF-001".into();
    let t = SheetTemplate::from_setup("Firma ISO", "mit Logo-Text", &ps, true);
    let id = save_template(&dir, &t, false).unwrap();
    assert_eq!(id, "user:Firma ISO");
    // gleicher Name nur mit overwrite; Name einer mitgelieferten Vorlage nie
    assert!(save_template(&dir, &t, false).is_err());
    assert_eq!(save_template(&dir, &t, true).unwrap(), id);
    assert!(save_template(&dir, &SheetTemplate { name: "ISO 7200".into(), ..t.clone() }, false).is_err());
    let users = user_templates(&dir);
    assert_eq!(users.len(), 1);
    assert_eq!(users[0].paper.as_ref().unwrap().0, "A3");
    assert_eq!(users[0].title_block.fields[1].1, "MF-001");
    // umbenennen, Standard, löschen
    rename_template(&dir, &id, "Firma Norm").unwrap();
    assert_eq!(find_template(Some(&dir), "firma norm").unwrap().id, id);
    assert!(rename_template(&dir, "iso7200", "x").is_err());
    set_default_template(&dir, Some(&id)).unwrap();
    assert_eq!(default_template(&dir).as_deref(), Some(id.as_str()));
    // exportieren und wieder importieren: neuer Name, gleicher Inhalt
    let out = temp("out");
    std::fs::create_dir_all(&out).unwrap();
    let file = out.join("weitergabe.normblatt");
    write_file(&find_template(Some(&dir), &id).unwrap(), &file).unwrap();
    let imp = import_template(&dir, &file).unwrap();
    assert_eq!(imp.name, "Firma Norm (2)");
    assert_eq!(imp.title_block, users[0].title_block);
    assert_eq!(user_templates(&dir).len(), 2);
    delete_template(&dir, &id).unwrap();
    assert_eq!(default_template(&dir), None);
    assert!(!dir.join("Standard.txt").exists(), "Standard muss mit der Vorlage verschwinden");
    assert!(delete_template(&dir, "iso7200").is_err());
    assert!(delete_template(&dir, "user:../x").is_err());
    // fremde und kaputte Dateien
    std::fs::write(dir.join("kaputt.json"), "{\"format\": \"etwas\"}").unwrap();
    assert!(import_template(&dir, &dir.join("kaputt.json")).is_err());
    std::fs::write(dir.join("leer.normblatt"), "nicht json").unwrap();
    assert_eq!(user_templates(&dir).len(), 1, "kaputte Datei wird übergangen");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out);
}

/// Felder gleichen Namens behalten beim Wechsel der Vorlage ihren Inhalt.
#[test]
fn apply_keeps_values_and_sets_frame() {
    let mut ps = PageSetup::default();
    SheetTemplate::from_preset(TbPreset::find("standard").unwrap()).apply(&mut ps);
    assert!(ps.canvas && ps.title_block.on && ps.frame.kind == FrameKind::None);
    let i = ps.title_block.fields.iter().position(|f| f.0 == "Projekt").unwrap();
    ps.title_block.fields[i].1 = "Mindfrei".into();
    let iso = SheetTemplate::from_preset(TbPreset::find("project").unwrap());
    iso.apply(&mut ps);
    assert!(ps.title_block.fields.contains(&("Projekt".into(), "Mindfrei".into())));
    assert!(iso.matches(&ps));
    SheetTemplate::from_preset(TbPreset::find("iso7200").unwrap()).apply(&mut ps);
    assert_eq!(ps.frame.kind, FrameKind::Norm);
    assert!(ps.frame.filing);
    // Vorlage ohne Rahmenangabe lässt den Rahmen
    SheetTemplate::from_preset(TbPreset::find("compact").unwrap()).apply(&mut ps);
    assert_eq!(ps.frame.kind, FrameKind::Norm);
}

#[test]
fn json_rejects_bad_input() {
    assert!(SheetTemplate::from_json(&json!({"name": "x"})).is_err());
    let ok = json!({"format": FORMAT, "name": "A", "titleBlock": {"fields": [{"label": "Titel", "value": "{titel}"}]}});
    assert!(SheetTemplate::from_json(&ok).is_ok());
    let mut too_many = ok.clone();
    too_many["titleBlock"]["fields"] = json!((0..30).map(|i| json!({"label": format!("F{i}")})).collect::<Vec<_>>());
    assert!(SheetTemplate::from_json(&too_many).is_err());
    let mut bad_frame = ok.clone();
    bad_frame["frame"] = json!({"kind": "wolke"});
    assert!(SheetTemplate::from_json(&bad_frame).is_err());
    let mut newer = ok.clone();
    newer["version"] = json!(9);
    assert!(SheetTemplate::from_json(&newer).is_err());
    // Steuerzeichen fliegen raus, Breiten werden begrenzt
    let mut odd = ok;
    odd["titleBlock"]["fields"] = json!([{"label": "A\nB", "value": "x", "span": 99, "big": true}]);
    let t = SheetTemplate::from_json(&odd).unwrap();
    assert_eq!(t.title_block.fields[0].0, "AB");
    assert_eq!(t.title_block.layout[0], TbSpan::new(12, true));
}

/// Befehle: anwenden (rückgängig machbar), Feldbreite, Rahmen über style.paper, Liste.
#[test]
fn commands() {
    let mut s = Session::new(Map::new("Plan"));
    let list = s.execute("sheet.list", json!({})).unwrap();
    assert!(list.as_array().unwrap().iter().any(|t| t["id"] == "iso7200"));
    s.execute("sheet.apply", json!({"id": "Bauplan"})).unwrap();
    let ps = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(ps.title_block.fields[0].0, "Bauvorhaben");
    assert_eq!(ps.frame.kind, FrameKind::Simple);
    s.execute("style.paper", json!({"frame": {"kind": "norm", "zones": false}})).unwrap();
    s.execute("style.paper", json!({"titleBlock": {"set": {"index": 1, "span": 12, "big": true}}})).unwrap();
    let ps = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(ps.frame, Frame { kind: FrameKind::Norm, filing: true, zones: false });
    assert_eq!(ps.title_block.layout[1], TbSpan::new(12, true));
    s.execute("style.paper", json!({"titleBlock": {"set": {"index": 1, "rows": 2}}})).unwrap();
    let ps = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(ps.title_block.layout[1], TbSpan::new(12, true).tall(2));
    s.execute("edit.undo", json!({})).unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default().title_block.fields.is_empty());
    // automatische Aufteilung: Breite setzen schreibt sie aus
    s.execute("style.paper", json!({"titleBlock": {"preset": "standard", "autoLayout": true}})).unwrap();
    s.execute("style.paper", json!({"titleBlock": {"set": {"index": 2, "span": 8}}})).unwrap();
    let tb = PageSetup::decode(s.map.style.page.as_deref().unwrap()).title_block;
    assert!(tb.custom_layout() && tb.layout[0] == TbSpan::new(12, true) && tb.layout[2].span == 8);
    s.execute("style.paper", json!({"titleBlock": {"autoLayout": true}})).unwrap();
    assert!(!PageSetup::decode(s.map.style.page.as_deref().unwrap()).title_block.custom_layout());
    assert!(s.execute("sheet.apply", json!({"id": "gibt es nicht"})).is_err());
    // Export ohne Pfad: Inhalt der Map als Vorlage
    let j = s.execute("sheet.export", json!({"name": "Mein Blatt"})).unwrap();
    assert_eq!(j["format"], FORMAT);
    assert_eq!(SheetTemplate::from_json(&j).unwrap().name, "Mein Blatt");
}

/// Ein Umbruch im Feld wird zum Leerzeichen, die Wörter kleben nicht zusammen.
#[test]
fn fields_are_one_line() {
    let mut s = Session::new(Map::new("Plan"));
    s.execute("style.paper", json!({"titleBlock": {"preset": "standard", "set": {"index": 1, "value": "PJ Labs\nWien\u{7}"}}})).unwrap();
    let ps = PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(ps.title_block.fields[1].1, "PJ Labs Wien");
}

#[test]
fn header_and_narrow_spans() {
    // leere Kopfzeile wird mit dem Papier gespeichert und überschreibt beim Anwenden
    let ps = PageSetup { canvas: true, ..Default::default() };
    let t = SheetTemplate::from_setup("Ohne Kopf", "", &ps, true);
    assert_eq!(t.header, Some(ps.header.clone()));
    let mut other = PageSetup { header: ["a".into(), "b".into(), "c".into()], ..Default::default() };
    t.apply(&mut other);
    assert!(!other.has_header());
    assert_eq!(SheetTemplate::from_setup("x", "", &ps, false).header, None);
    // schmaler Schriftkopf mit automatischer Aufteilung: zwei Spalten, also 6/12
    let mut tb = crate::page::TitleBlock { fields: TITLE_BLOCK_PRESETS[0].fields_owned(), ..Default::default() };
    assert!(tb.fields.len() > 2);
    tb.width_mm = 100.0;
    let sp = tb.spans();
    assert_eq!(sp.len(), tb.fields.len());
    assert_eq!(sp[1].span, 6);
}

/// Größe über den Befehl; sie bleibt beim Wechsel der Vorlage und geht mit in eigene Vorlagen.
#[test]
fn title_block_size_command_and_templates() {
    let mut ps = PageSetup::default();
    paper_params(&mut ps, &json!({"titleBlock": {"on": true}})).unwrap();
    assert_eq!(ps.title_block.size_pct, crate::page::TB_SIZE_NEW);
    paper_params(&mut ps, &json!({"titleBlock": {"size": 70}})).unwrap();
    paper_params(&mut ps, &json!({"titleBlock": {"preset": "technical"}})).unwrap();
    assert_eq!(ps.title_block.size_pct, 70.0);
    paper_params(&mut ps, &json!({"titleBlock": {"width": 140}})).unwrap();
    assert!((ps.title_block.box_mm() - 140.0).abs() < 0.01);
    let t = SheetTemplate::from_json(&SheetTemplate::from_setup("Eigen", "", &ps, false).to_json()).unwrap();
    let mut other = PageSetup::default();
    paper_params(&mut other, &json!({"titleBlock": {"on": true}})).unwrap();
    t.apply(&mut other);
    assert_eq!(other.title_block.size_pct, 70.0);
    assert!((other.title_block.box_mm() - 140.0).abs() < 0.01);
}

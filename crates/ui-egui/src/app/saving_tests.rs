//! Speichern unter, Name und Ort beim Exportieren, Druckerliste.

use super::buttons::Probe;
use super::*;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-speichern-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Unterordner")).unwrap();
    d
}

/// Die Seite offen, im Ordner `dir`.
fn page(dir: &std::path::Path) -> Probe {
    let mut p = Probe::new(0);
    p.app.beh.save_dir = Some(dir.into());
    p.app.backstage = Some(backstage::Page::SaveAs);
    p.frames(vec![], 3);
    p
}

fn click(p: &mut Probe, text: &str) {
    let (_, texts) = p.frames(vec![], 2);
    // rechts der Spalte des Datei-Bereichs: dort steht „Speichern“ auch
    let at = texts.iter().rev().find(|(r, t)| t == text && r.left() > 196.0).unwrap_or_else(|| panic!("„{text}“ fehlt: {texts:?}")).0.center();
    p.click(at);
    p.frames(vec![], 2);
}

#[test]
fn saves_under_the_name_into_the_folder_that_is_shown() {
    let d = folder("name");
    let mut p = page(&d);
    assert_eq!((p.app.save_page.name.as_str(), p.app.save_page.folder.as_ref()), ("Mitte", Some(&d)));
    click(&mut p, "Unterordner");
    p.app.save_page.name = "Mein Plan".into();
    click(&mut p, "Speichern");
    let file = d.join("Unterordner").join("Mein Plan.mm");
    assert!(file.is_file());
    assert_eq!((p.app.s.path.as_ref(), p.app.s.dirty, p.app.backstage), (Some(&file), false, None));
    // beim nächsten Mal beginnt die Seite dort, mit diesem Namen
    p.app.backstage = Some(backstage::Page::SaveAs);
    p.frames(vec![], 2);
    assert_eq!((p.app.save_page.name.as_str(), p.app.save_page.folder.clone()), ("Mein Plan", Some(d.join("Unterordner"))));
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn asks_before_replacing_another_file() {
    let d = folder("ersetzen");
    std::fs::write(d.join("Mitte.mm"), "alt").unwrap();
    let mut p = page(&d);
    native::take_requests();
    native::answer(None, false);
    click(&mut p, "Speichern");
    assert_eq!(std::fs::read_to_string(d.join("Mitte.mm")).unwrap(), "alt");
    assert_eq!(native::take_requests().len(), 1);
    assert!(p.app.s.path.is_none() && p.app.backstage.is_some());
    native::answer(None, true);
    click(&mut p, "Speichern");
    assert!(std::fs::read_to_string(d.join("Mitte.mm")).unwrap().contains("Mitte"));
    // die eigene Datei: wie Speichern, ohne Frage
    native::take_requests();
    p.app.backstage = Some(backstage::Page::SaveAs);
    p.app.s.dirty = true;
    click(&mut p, "Speichern");
    assert!(native::take_requests().is_empty() && !p.app.s.dirty);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn another_file_type_is_a_copy() {
    let d = folder("kopie");
    let mut p = page(&d);
    p.app.s.dirty = true;
    p.app.save_page.kind = Some("md");
    click(&mut p, "Speichern");
    assert!(d.join("Mitte.md").is_file());
    assert!(p.app.s.path.is_none() && p.app.s.dirty, "die Mindmap selbst ist damit nicht gespeichert");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn file_windows_start_next_to_the_map() {
    let d = folder("fenster");
    let mut a = headless::app(Map::new("Thema"));
    assert!(a.save_file(d.join("Datei.mm"), true, 0));
    native::take_requests();
    native::answer(None, false);
    a.export("pdf");
    a.save(true);
    let r = native::take_requests();
    assert_eq!(r.iter().map(|r| r.file_name.as_str()).collect::<Vec<_>>(), ["Datei.pdf", "Datei.mm"]);
    assert!(r.iter().all(|r| r.folder.as_ref() == Some(&d)), "{r:?}");
    std::fs::remove_dir_all(d).unwrap();
}

/// Ohne Drucker führt der Druckknopf zum PDF, wie mit einem PDF-Drucker in Word.
#[test]
fn without_a_printer_the_button_saves_a_pdf() {
    let mut p = Probe::new(0);
    p.app.backstage = Some(backstage::Page::Print);
    native::take_requests();
    native::answer(None, false);
    p.frames(vec![], 3);
    click(&mut p, "Drucken");
    let r = native::take_requests();
    assert!(r.len() == 1 && r[0].file_name.ends_with(".pdf"), "{r:?}");
}

#[test]
fn a_created_pdf_can_be_opened_from_the_page() {
    let d = folder("export");
    let mut p = Probe::new(0);
    p.app.backstage = Some(backstage::Page::Export);
    p.app.export_cat = backstage::ExportCat::Pdf;
    let shown = |p: &mut Probe| p.frames(vec![], 3).1.iter().any(|(_, t)| t == "Datei öffnen");
    assert!(!shown(&mut p));
    let file = d.join("Mitte.pdf");
    native::answer(Some(vec![file.clone()]), true);
    click(&mut p, "erstellen");
    native::answer(None, false);
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF"));
    assert_eq!(p.app.exported, Some(file));
    assert!(shown(&mut p));
    std::fs::remove_dir_all(d).unwrap();
}

/// AutoSpeichern ohne Datei speicherte bisher stillschweigend nichts.
#[test]
fn autosave_without_a_file_asks_for_one() {
    let mut a = headless::app(Map::new("Plan"));
    a.run("file.autosave");
    assert!(a.autosave && a.backstage == Some(backstage::Page::SaveAs));
    a.backstage = None;
    a.run("file.autosave");
    assert!(!a.autosave && a.backstage.is_none());
    a.s.path = Some("Plan.mm".into());
    a.run("file.autosave");
    assert!(a.autosave && a.backstage.is_none());
}

/// Importieren öffnet eine Mindmap wie Öffnen: Eine geschützte Datei fragt nach dem Kennwort.
#[test]
fn importing_a_protected_map_asks_for_the_password() {
    let d = folder("geschuetzt");
    let f = d.join("Geheim.mm");
    let mut s = Session::new(Map::new("Geheim"));
    s.password = Some("abc".into());
    s.save_to(f.clone()).unwrap();
    let mut a = headless::app(Map::new("Offen"));
    native::answer(Some(vec![f.clone()]), false);
    a.request(Pending::Import);
    assert!(a.password_dlg.is_some() && a.s.path.is_none());
    // als Ast einfügen geht nicht ohne Kennwort, der Grund steht da
    assert!(a.s.execute("file.merge", json!({"path": f})).unwrap_err().contains(crate::crypt::NEEDS_PASSWORD));
    native::answer(None, false);
    std::fs::remove_dir_all(d).unwrap();
}

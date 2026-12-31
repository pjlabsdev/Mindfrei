//! Der Datei-Bereich mit der Tastatur, wie in Word.

use super::*;
use crate::app::{buttons::Probe, surfaces::start};

fn press(p: &mut Probe, key: Key) {
    p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
}

fn open(page: Page) -> Probe {
    let mut p = start(|_| {});
    p.app.backstage = Some(page);
    p.frames(vec![], 6);
    p
}

/// Strg+P, Enter: „Drucken“ hat den Fokus. Ohne Drucker führt das zum PDF.
#[test]
fn enter_prints_at_once() {
    let mut p = open(Page::Print);
    p.frames(vec![], 20);
    crate::app::native::take_requests();
    press(&mut p, Key::Enter);
    assert!(!crate::app::native::take_requests().is_empty(), "Enter hat nicht gedruckt");
}

/// Beim Speichern ist der vorgeschlagene Name ausgewählt: Tippen ersetzt ihn.
#[test]
fn typing_replaces_the_suggested_name() {
    let mut p = open(Page::SaveAs);
    p.frames(vec![egui::Event::Text("Neuer Plan".into())], 2);
    assert_eq!(p.app.save_page.name, "Neuer Plan");
}

/// Beschriftung in dem Element mit dem Fokus.
fn focused(p: &mut Probe) -> Option<String> {
    let texts = p.frames(vec![], 1).1;
    let id = p.ctx.memory(|m| m.focused())?;
    let r = p.ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|w| w.rect))?;
    texts.into_iter().find(|t| r.contains(t.0.center())).map(|t| t.1)
}

/// Mit Tabulator zu „Öffnen“ und Enter: Wer etwas angesteuert hat, behält es beim Seitenwechsel.
#[test]
fn a_page_opened_by_key_keeps_the_place() {
    let mut p = open(Page::Home);
    let mut way = Vec::new();
    while way.last().map(String::as_str) != Some("Öffnen") {
        press(&mut p, Key::Tab);
        way.push(focused(&mut p).unwrap_or_default());
        assert!(way.len() < 20 && p.app.backstage == Some(Page::Home), "{way:?} {:?}", p.app.backstage);
    }
    press(&mut p, Key::Enter);
    assert_eq!((focused(&mut p).as_deref(), p.app.backstage), (Some("Öffnen"), Some(Page::Open)));
    press_esc(p);
}

/// Esc schließt den Bereich in einem Schritt, auch wenn etwas angesteuert ist.
fn press_esc(mut p: Probe) {
    press(&mut p, Key::Escape);
    assert!(p.app.backstage.is_none());
}

/// Mehrere Blätter: Bild ab, Strg+Ende und das Mausrad über dem Blatt blättern wie in Word.
#[test]
fn the_print_preview_turns_pages() {
    let mut p = start(|p| {
        p.app.s.map.style.page = Some(crate::page::PageSetup { scale_pct: 400.0, canvas: true, ..Default::default() }.encode());
        p.frames(vec![], 3);
    });
    p.app.backstage = Some(Page::Print);
    p.frames(vec![], 10);
    let at = |p: &Probe| p.app.export_preview.view().split(' ').next().unwrap_or_default().parse::<usize>().unwrap_or(0);
    assert_eq!(at(&p), 1);
    press(&mut p, Key::PageDown);
    assert_eq!(at(&p), 2);
    press(&mut p, Key::PageUp);
    press(&mut p, Key::PageUp);
    assert_eq!(at(&p), 1);
    let area = egui::pos2(p.size.x - 300.0, p.size.y / 2.0);
    let wheel = egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -1.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE };
    p.frames(vec![egui::Event::PointerMoved(area)], 2);
    p.frames(vec![wheel], 30);
    assert_eq!(at(&p), 2);
}

/// Rechtsklick auf eine Datei der Liste wie in Word: ihr Pfad kommt in die Zwischenablage, nicht der
/// der offenen Datei.
#[test]
fn a_listed_file_gives_its_path() {
    let mut p = surfaces::start(|_| {});
    let file = std::env::temp_dir().join("Liste").join("Urlaub.mm");
    p.app.remember(&file);
    p.app.backstage = Some(Page::Open);
    p.frames(vec![], 3);
    surfaces::right_click(&mut p, "Urlaub.mm");
    let texts = p.frames(vec![], 2).1;
    assert!(texts.iter().any(|(_, t)| t.trim() == "Dateispeicherort öffnen"));
    let at = texts.iter().rev().find(|(_, t)| t.trim() == "Pfad kopieren").unwrap().0.center();
    p.outside.clear();
    p.click(at);
    p.frames(vec![], 2);
    let copied = |p: &Probe, path: &str| p.outside.iter().any(|c| *c == format!("{:?}", egui::OutputCommand::CopyText(path.into())));
    assert!(copied(&p, &p.app.recent[0]) && p.app.backstage == Some(Page::Open), "gleich, nicht erst nach dem Schließen");
    // dasselbe unter „Informationen“ für die offene Datei
    p.app.s.path = Some(std::env::temp_dir().join("Offen.mm"));
    p.app.backstage = Some(Page::Info);
    p.outside.clear();
    p.press("Pfad kopieren");
    let open = p.app.s.path.clone().unwrap().display().to_string();
    assert!(copied(&p, &open));
}

/// Wie in Word: „Bestimmte Blätter“ gewählt, dann gleich die Nummern tippen.
#[test]
fn own_sheets_are_typed_at_once() {
    let mut p = open(Page::Print);
    p.press("Alle Blätter");
    p.press("Bestimmte Blätter");
    p.frames(vec![egui::Event::Text("2-3".into())], 2);
    assert_eq!((p.app.export_choice.sheets, p.app.export_choice.sheet_list.as_str()), (crate::app::output::SheetChoice::Own, "2-3"));
}

/// Der Bereich weicht erst, wenn eine Mindmap da ist: nicht nach „Abbrechen“ im Dateifenster und nicht nach
/// „Abbrechen“ auf die Frage nach dem Speichern.
#[test]
fn cancelling_keeps_the_file_area_open() {
    use crate::app::native;
    let dir = std::env::temp_dir().join(format!("mindfrei-abbrechen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Urlaub.mm");
    Session::new(Map::new("Urlaub")).save_to(file.clone()).unwrap();
    let mut p = open(Page::Open);
    native::answer(None, false);
    native::take_requests();
    p.press("Durchsuchen …");
    assert_eq!((native::take_requests().len(), p.app.backstage), (1, Some(Page::Open)));
    p.press("Importieren");
    assert_eq!((native::take_requests().len(), p.app.backstage), (1, Some(Page::Open)));
    // ungespeichert: erst die Frage, „Abbrechen“ führt zurück auf die Seite
    p.app.s.dirty = true;
    native::answer(Some(vec![file.clone()]), false);
    p.press("Durchsuchen …");
    assert!(p.app.confirm && p.app.backstage == Some(Page::Open));
    p.app.resolve_confirmation(Decision::Cancel);
    p.frames(vec![], 2);
    assert_eq!(p.app.backstage, Some(Page::Open));
    // geöffnet: die Mindmap ist zu sehen
    p.press("Durchsuchen …");
    p.app.resolve_confirmation(Decision::Discard);
    p.frames(vec![], 2);
    assert_eq!((p.app.s.path.as_ref(), p.app.backstage), (Some(&file), None));
    native::answer(None, false);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Menütaste auf einer Datei der Liste: Das Menü steht an der Zeile, Esc schließt nur das Menü, und
/// man steht danach wieder auf der Datei.
#[test]
fn a_listed_file_has_its_menu_on_the_keyboard() {
    let mut p = surfaces::start(|_| {});
    p.app.remember(&std::env::temp_dir().join("Liste").join("Urlaub.mm"));
    p.app.backstage = Some(Page::Open);
    p.frames(vec![], 3);
    // „MM“ steht im Dateisymbol am Anfang der Zeile
    let mut way = Vec::new();
    while way.last().map(String::as_str) != Some("MM") {
        press(&mut p, Key::Tab);
        way.push(focused(&mut p).unwrap_or_default());
        assert!(way.len() < 60, "Datei nicht erreicht: {way:?}");
    }
    let row = p.ctx.memory(|m| m.focused());
    press(&mut p, Key::Menu);
    let texts = p.frames(vec![], 2).1;
    assert!(texts.iter().any(|(_, t)| t.trim() == "Pfad kopieren"));
    press(&mut p, Key::ArrowDown);
    assert!(p.ctx.memory(|m| m.focused()).is_some_and(|f| Some(f) != row));
    press(&mut p, Key::Escape);
    p.frames(vec![], 2);
    assert!(!egui::Popup::is_any_open(&p.ctx) && p.app.backstage == Some(Page::Open));
    assert_eq!(p.ctx.memory(|m| m.focused()), row);
}

/// „Neuer Ordner“ unter Speichern unter: Esc bricht nur die Eingabe ab. Was nicht geht, steht in der
/// Sprache der Oberfläche da, und der neue Ordner ist danach gleich gewählt.
#[test]
fn a_new_folder_is_made_or_called_off() {
    let dir = std::env::temp_dir().join(format!("mindfrei-ordner-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Alt")).unwrap();
    let mut p = start(|_| {});
    p.app.s.path = Some(dir.join("Plan.mm"));
    p.app.backstage = Some(Page::SaveAs);
    p.frames(vec![], 6);
    assert_eq!(p.app.save_page.folder.as_ref(), Some(&dir));
    p.press("Neuer Ordner");
    p.frames(vec![], 2);
    press(&mut p, Key::Escape);
    p.frames(vec![], 2);
    assert_eq!(p.app.backstage, Some(Page::SaveAs), "Esc hat den ganzen Bereich geschlossen");
    p.press("Neuer Ordner");
    p.frames(vec![], 2);
    p.frames(vec![egui::Event::Text("Alt".into())], 2);
    press(&mut p, Key::Enter);
    let said = p.app.save_page.error().unwrap_or_default().to_string();
    assert!(said.contains("gibt es hier schon"), "{said}");
    p.frames(vec![egui::Event::Text("er".into())], 2);
    press(&mut p, Key::Enter);
    p.frames(vec![], 2);
    assert_eq!((p.app.save_page.folder.as_ref(), p.app.save_page.error()), (Some(&dir.join("Alter")), None));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Jede Seite und jede Kategorie der Einstellungen beginnt oben, auch wenn die vorige gerollt war.
#[test]
fn every_page_starts_at_the_top() {
    let mut p = open(Page::New);
    p.size.y = 500.0;
    p.frames(vec![], 3);
    let wheel = |p: &mut Probe| {
        p.frames(vec![egui::Event::PointerMoved(pos2(p.size.x - 300.0, 300.0))], 2);
        p.frames(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -10.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE }], 30);
    };
    let top = |p: &mut Probe, text: &str| p.frames(vec![], 30).1.into_iter().filter(|t| t.1 == text && t.0.left() > NAV_W).map(|t| t.0.top()).next();
    let start = top(&mut p, "Neu").unwrap();
    wheel(&mut p);
    assert!(top(&mut p, "Neu").is_none_or(|y| y < start - 50.0), "nicht gerollt");
    p.app.backstage = Some(Page::Options);
    p.app.opt_cat = OptCat::Editing;
    assert_eq!(top(&mut p, "Einstellungen"), Some(start));
    wheel(&mut p);
    assert!(top(&mut p, "Einstellungen").is_none_or(|y| y < start - 50.0), "nicht gerollt");
    p.app.opt_cat = OptCat::Shortcuts;
    assert_eq!(top(&mut p, "Einstellungen"), Some(start));
    // die Kategorien bleiben stehen
    p.size.y = 680.0;
    p.app.opt_cat = OptCat::Editing;
    let list = |p: &mut Probe| p.frames(vec![], 30).1.into_iter().filter(|t| t.1 == "Rechtschreibung" && t.0.left() < 500.0).map(|t| t.0.top()).next();
    let before = list(&mut p).unwrap();
    wheel(&mut p);
    assert!(top(&mut p, "Einstellungen").is_none_or(|y| y < start - 50.0), "nicht gerollt");
    let after = list(&mut p).unwrap();
    assert!(after > 100.0 && after <= before, "{before} {after}");
    // am Ende der Seite ist Schluss: die Liste schiebt es nicht weiter hinaus
    let low = |p: &mut Probe| p.frames(vec![], 30).1.into_iter().filter(|t| t.0.left() > 500.0).map(|t| t.0.top()).fold(f32::INFINITY, f32::min);
    for _ in 0..10 {
        wheel(&mut p);
    }
    let end = low(&mut p);
    wheel(&mut p);
    assert_eq!(low(&mut p), end);
}

/// Eine Datei, deren Name Umlaute als zwei Zeichen schreibt: Speichern trifft sie selbst und legt keine
/// zweite daneben, die gleich aussieht.
#[test]
fn saving_finds_a_name_from_the_mac() {
    let dir = std::env::temp_dir().join(format!("mindfrei-umlaut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Bu\u{308}ro.mm");
    Session::new(Map::new("Büro")).save_to(file.clone()).unwrap();
    let mut p = start(|_| {});
    p.app.s = Session::open(&file).unwrap();
    p.app.exec("node.addChild", serde_json::json!({"id": 0, "text": "neu"}));
    p.app.backstage = Some(Page::SaveAs);
    p.frames(vec![], 6);
    assert_eq!((p.app.save_page.name.as_str(), p.app.title_text().as_str()), ("Büro", "Büro.mm"));
    press(&mut p, Key::Enter);
    p.frames(vec![], 2);
    assert_eq!((p.app.backstage, p.app.s.dirty, p.app.s.path.as_ref()), (None, false, Some(&file)));
    assert_eq!(std::fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().is_ok_and(|e| e.path().extension().is_some_and(|x| x == "mm"))).count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

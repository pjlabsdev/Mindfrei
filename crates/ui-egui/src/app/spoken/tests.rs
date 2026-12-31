use super::super::buttons::Probe;
use super::*;

/// Namen und Werte aller Felder im letzten Bild.
fn fields(p: &mut Probe) -> Vec<(Role, String, String)> {
    p.frames(vec![], 2);
    let t = p.tree.take().expect("kein Baum für Vorleseprogramme");
    t.nodes.iter().filter(|(_, n)| is_field(n.role())).map(|(_, n)| (n.role(), n.label().unwrap_or("").to_string(), n.value().unwrap_or("").to_string())).collect()
}

fn probe() -> Probe {
    let p = Probe::new(0);
    p.ctx.enable_accesskit();
    p
}

#[test]
fn fields_are_named_after_their_labels() {
    let mut p = probe();
    p.app.run("dialog.watermark");
    let f = fields(&mut p);
    assert!(f.iter().any(|(r, n, _)| *r == Role::TextInput && n == "Text"), "{f:?}");
}

/// Die Beschriftungen der Seitenleiste sind gezeichnet; ihre Felder heißen trotzdem danach.
#[test]
fn every_field_of_the_side_pane_has_a_name() {
    for page in inspector::Page::ALL {
        let mut p = probe();
        p.app.open_format_pane(page);
        p.frames(vec![], 4);
        let f = fields(&mut p);
        assert!(!f.is_empty() && f.iter().all(|x| is_name(&x.1)), "{f:?}");
    }
}

/// Auch selbst gezeichnete Schaltflächen, Kacheln, Karten und Zeilen haben einen Namen, in jedem Fenster.
#[test]
fn everything_to_click_has_a_name() {
    let failed: std::sync::Mutex<Vec<String>> = Default::default();
    let list: Vec<_> = surfaces::SURFACES.iter().collect();
    shots::each(&list, |(name, setup)| {
        let mut p = surfaces::start(*setup);
        p.still();
        p.ctx.enable_accesskit();
        p.frames(vec![], 3);
        let tree = p.tree.take().unwrap();
        let screen = p.ctx.content_rect();
        let widgets: HashMap<TreeId, egui::WidgetRect> = p.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).map(|w| (w.id.accesskit_id(), *w)).collect());
        for (id, n) in &tree.nodes {
            let Some(w) = widgets.get(id).filter(|w| w.enabled && w.sense.senses_click() && w.sense.is_focusable() && screen.contains(w.rect.center())) else { continue };
            // die Fläche, die hinter einem Fenster alles sperrt
            let behind = w.layer_id.order != egui::Order::Background && w.rect.contains_rect(screen);
            if !behind && [n.label(), n.value(), n.placeholder()].iter().flatten().all(|t| t.trim().is_empty()) {
                failed.lock().unwrap().push(format!("{name}: {:?} {:?}", n.role(), w.rect));
            }
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Register heißen nach ihrem Text, nicht nach ihrem Infotext, und das offene ist als gewählt gemeldet.
#[test]
fn ribbon_tabs_say_which_one_is_open() {
    let mut p = probe();
    p.app.ribbon_tab = 1;
    p.frames(vec![], 3);
    let t = p.tree.take().unwrap();
    let tabs: Vec<(&str, bool)> = t.nodes.iter().filter(|(_, n)| n.role() == Role::Tab).filter_map(|(_, n)| Some((n.label()?, n.is_selected()?))).collect();
    assert!(tabs.contains(&("Start", false)) && tabs.contains(&("Einfügen", true)), "{tabs:?}");
    assert_eq!(tabs.iter().filter(|t| ["Start", "Einfügen", "Ansicht", "Überprüfen"].contains(&t.0) && t.1).count(), 1);
    assert!(t.nodes.iter().any(|(_, n)| n.role() == Role::Button && n.label() == Some("Datei")));
}

#[test]
fn the_selected_topic_and_notices_are_spoken() {
    let mut p = probe();
    let status = |p: &mut Probe| {
        p.frames(vec![], 2);
        let t = p.tree.take().unwrap();
        let (_, n) = t.nodes.iter().find(|(_, n)| n.role() == Role::Status).expect("keine Zeile zum Vorlesen");
        assert_eq!(n.live(), Some(Live::Polite));
        n.label().unwrap_or("").to_string()
    };
    p.app.s.sel = p.app.s.map.root;
    let root = status(&mut p);
    assert!(root.contains("Zentrales Thema") && root.contains("Unterpunkte: "), "{root}");
    let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
    p.app.s.sel = id;
    p.app.s.map.nodes[id].note = "x".into();
    let first = status(&mut p);
    assert!(first.starts_with(&p.app.s.map.nodes[id].text) && first.contains("Ebene 1") && first.contains("Notiz"), "{first}");
    let n = &mut p.app.s.map.nodes[id];
    (n.callout, n.formula) = (Some("Achtung\nhier".into()), Some("a^2".into()));
    let more = status(&mut p);
    assert!(more.contains("Callout: Achtung hier") && more.contains("Formel"), "{more}");
}

#[test]
fn a_new_format_is_spoken_until_another_topic_is_chosen() {
    crate::i18n::set(Some("de"));
    let mut p = probe();
    let kids = p.app.s.map.nodes[p.app.s.map.root].children.clone();
    p.app.pick_topic(kids[0]);
    p.app.run("node.italic");
    assert_eq!(p.app.spoken(), "Kursiv ein");
    p.app.run("node.italic");
    assert_eq!(p.app.spoken(), "Kursiv aus");
    // auch beim Schreiben, wo sonst das Feld selbst spricht
    p.app.start_edit(kids[0], false, None);
    p.frames(vec![], 2);
    p.app.run("node.underline");
    assert!(p.app.spoken().starts_with("Unterstrichen ein"), "{}", p.app.spoken());
    p.app.commit_edit();
    p.app.exec("node.font", json!({"id": kids[0], "size": 21.5}));
    assert_eq!(p.app.spoken(), "Schriftgröße: 21,5 Pt.");
    p.app.exec("edit.undo", json!({}));
    assert!(p.app.spoken().starts_with("Schriftgröße: "), "auch beim Rückgängigmachen");
    p.app.pick_topic(kids[1]);
    assert!(p.app.spoken().starts_with(&p.app.s.map.nodes[kids[1]].text));
}

/// Wer in ein Feld schreibt, bleibt darin, auch wenn dadurch eine Meldung erscheint oder verschwindet
/// und alles andere rückt. Felder ohne eigene Kennung verlören dabei die Tastatur. Alle Flächen: `SURFACE=alle`.
#[test]
fn typing_never_leaves_the_field() {
    use egui::{Event, Key, Modifiers};
    let failed: std::sync::Mutex<Vec<String>> = Default::default();
    let only = std::env::var("SURFACE").unwrap_or_default();
    let few = ["Seitenleiste Punkt", "Datei Speichern unter", "Tabelle in Text"];
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| if only.is_empty() { few.contains(n) } else { only == "alle" || n.contains(&only) }).collect();
    assert!(!list.is_empty());
    shots::each(&list, |(name, setup)| {
        let start = || {
            let mut p = surfaces::start(*setup);
            p.still();
            p.ctx.enable_accesskit();
            p.frames(vec![], 3);
            p
        };
        let mut p = start();
        let screen = p.ctx.content_rect();
        let tree = p.tree.take().unwrap();
        let ids: HashMap<TreeId, egui::WidgetRect> = p.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).map(|w| (w.id.accesskit_id(), *w)).collect());
        let all: Vec<egui::WidgetRect> = tree.nodes.iter().filter(|(_, n)| matches!(n.role(), Role::TextInput | Role::MultilineTextInput | Role::SpinButton)).filter_map(|(id, _)| ids.get(id).copied()).filter(|w| w.enabled && w.interact_rect.is_positive() && screen.contains(w.interact_rect.center())).collect();
        for (i, w) in all.iter().enumerate() {
            if i > 0 {
                p = start();
            }
            p.click(w.interact_rect.center());
            p.frames(vec![], 3);
            let Some(field) = p.ctx.memory(|m| m.focused()) else { continue };
            let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
            for (what, e) in [("Entf", key(Key::Delete)), ("Rück", key(Key::Backspace)), ("x", Event::Text("x".into())), ("/", Event::Text("/".into())), ("Rück 2", key(Key::Backspace)), ("Rück 3", key(Key::Backspace)), ("9", Event::Text("9".into())), ("99999", Event::Text("99999".into()))] {
                if what == "Entf" {
                    p.frame(vec![Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND } }]);
                }
                p.frames(vec![e], 2);
                let now = p.ctx.memory(|m| m.focused());
                if now != Some(field) {
                    failed.lock().unwrap().push(format!("{name}: Feld {i} {:?} nach {what}: {now:?}", w.rect));
                    break;
                }
            }
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

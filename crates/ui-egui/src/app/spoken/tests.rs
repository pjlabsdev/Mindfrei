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

/// Tasten in einem Feld gelten dem Feld: Sie löschen, verschieben und formatieren nichts auf der
/// Arbeitsfläche und wählen dort nichts anderes aus. Alle Flächen: `SURFACE=alle`.
#[test]
fn keys_in_a_field_stay_there() {
    use egui::{Event, Key, Modifiers};
    let failed: std::sync::Mutex<Vec<String>> = Default::default();
    let only = std::env::var("SURFACE").unwrap_or_default();
    let few = ["Seitenleiste Punkt", "Datei Speichern unter", "Tabelle in Text"];
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| if only.is_empty() { few.contains(n) } else { only == "alle" || n.contains(&only) }).collect();
    let cmd = Modifiers { ctrl: !cfg!(target_os = "macos"), ..Modifiers::COMMAND };
    let mut keys: Vec<(Modifiers, Key)> = Vec::new();
    for k in [Key::Delete, Key::Backspace, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End, Key::PageUp, Key::PageDown] {
        for m in [Modifiers::NONE, Modifiers::SHIFT, cmd, cmd | Modifiers::SHIFT, Modifiers::ALT, Modifiers::ALT | Modifiers::SHIFT] {
            keys.push((m, k));
        }
    }
    for k in [Key::B, Key::I, Key::U, Key::E, Key::L, Key::R, Key::M, Key::A, Key::Num1, Key::Num0, Key::Space, Key::Z, Key::Y, Key::Plus, Key::Minus, Key::T, Key::Q] {
        keys.push((cmd, k));
        keys.push((cmd | Modifiers::SHIFT, k));
    }
    // dasselbe Feld steht in vielen Flächen: einmal reicht
    let seen: std::sync::Mutex<std::collections::HashSet<String>> = Default::default();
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
            if !seen.lock().unwrap().insert(format!("{:?}", w.rect)) {
                continue;
            }
            p = start();
            p.click(w.interact_rect.center());
            p.frames(vec![], 3);
            let Some(field) = p.ctx.memory(|m| m.focused()) else { continue };
            let state = |p: &Probe| {
                let m = &p.app.s.map;
                let look: Vec<_> = m.preorder().into_iter().map(|i| (i, m.nodes[i].parent, m.nodes[i].children.clone(), m.nodes[i].bold, m.nodes[i].italic, m.nodes[i].font_scale, m.nodes[i].folded)).collect();
                (look, p.app.s.sel, p.app.multi.len(), p.app.backstage, p.app.ribbon_tab, m.page_index, p.app.view)
            };
            for &(m, k) in &keys {
                let before = state(&p);
                p.frames(vec![Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m }], 2);
                let now = p.ctx.memory(|m| m.focused());
                let after = state(&p);
                // wie in Word: Fett und Kursiv beim Schreiben am Punkt, Strg+Bild auf und ab wechselt den Reiter
                let meant = p.app.edit.is_some() && matches!(k, Key::B | Key::I | Key::U) || p.app.modal_open() && m.command && matches!(k, Key::PageUp | Key::PageDown);
                if after != before || now != Some(field) {
                    let what = if after.0 != before.0 { "Punkte" } else if after != before { "Auswahl" } else { "Fokus" };
                    if !meant {
                        failed.lock().unwrap().push(format!("{name}: Feld {i} {:?} nach {m:?} {k:?}: {what}", w.rect));
                    }
                    p = start();
                    p.click(w.interact_rect.center());
                    p.frames(vec![], 3);
                }
            }
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Rechtsklick, Mausrad und eine Taste, die daneben losgelassen wird, ändern nirgends etwas; Ziehen, das
/// mit Esc endet, auch nicht. Alle Flächen: `SURFACE=alle`.
#[test]
fn only_a_real_click_changes_something() {
    use egui::{Event, Modifiers, PointerButton};
    let failed: std::sync::Mutex<Vec<String>> = Default::default();
    let only = std::env::var("SURFACE").unwrap_or_default();
    let few = ["Seitenleiste mehrere", "Kanban"];
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| if only.is_empty() { few.contains(n) } else { only == "alle" || n.contains(&only) }).collect();
    let seen: std::sync::Mutex<std::collections::HashSet<String>> = Default::default();
    shots::each(&list, |(name, setup)| {
        let start = || {
            let mut p = surfaces::start(*setup);
            p.still();
            p.frames(vec![], 2);
            p
        };
        let mut p = start();
        let screen = p.ctx.content_rect();
        let all: Vec<egui::WidgetRect> = p.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).copied().collect());
        // ohne Vorgabe nur jedes vierte: Alle zusammen dauern Minuten
        let every = if only.is_empty() { 4 } else { 1 };
        for w in all.iter().filter(|w| w.enabled && (w.sense.senses_click() || w.sense.senses_drag()) && w.interact_rect.is_positive() && w.rect.width() < 700.0 && screen.contains(w.interact_rect.center())).step_by(every) {
            if !seen.lock().unwrap().insert(format!("{:?}{}", w.rect, p.app.view as u8)) {
                continue;
            }
            let at = w.interact_rect.center();
            let button = |button, pressed, pos| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
            let wheel = |y| Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: egui::vec2(0.0, y), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: Modifiers::NONE };
            let away = egui::pos2(3.0, screen.bottom() - 3.0);
            let key = |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
            let ways: [(&str, Vec<Event>); 4] = [
                ("Rechtsklick", vec![button(PointerButton::Secondary, true, at), button(PointerButton::Secondary, false, at)]),
                ("Mausrad", vec![wheel(-1.0), wheel(1.0), wheel(1.0)]),
                ("daneben losgelassen", vec![button(PointerButton::Primary, true, at), Event::PointerMoved(away), button(PointerButton::Primary, false, away)]),
                ("mit Esc abgebrochen", vec![button(PointerButton::Primary, true, at), Event::PointerMoved(at + egui::vec2(9.0, 9.0)), Event::PointerMoved(at + egui::vec2(60.0, 45.0)), key(egui::Key::Escape), button(PointerButton::Primary, false, at + egui::vec2(60.0, 45.0))]),
            ];
            for (what, events) in ways {
                // Griffe zum Ziehen wirken so; nur sie lassen sich abbrechen
                if w.sense.senses_drag() == (what == "daneben losgelassen") && what != "Rechtsklick" && what != "Mausrad" {
                    continue;
                }
                let state = |p: &Probe| ((p.app.s.map.clone(), p.app.s.undo.len(), p.app.s.dirty), p.app.view, p.app.backstage, p.app.beh.clone(), p.app.export_choice.clone());
                p.frames(vec![Event::PointerMoved(at)], 2);
                let before = state(&p);
                for e in events {
                    p.frames(vec![e], 2);
                }
                p.frames(vec![], 3);
                let after = state(&p);
                // Esc schließt den Datei-Bereich auch mitten im Markieren; der Seitenreiter springt wie ein Blatt in
                // Excel schon beim Drücken und beim Rechtsklick, der Kreis der Formatleiste ist ein Griff
                let meant = match what {
                    "mit Esc abgebrochen" => before.2.is_some() || *name == "Treffer auf allen Seiten",
                    "Rechtsklick" => *name == "Treffer auf allen Seiten",
                    _ => *name == "Formatleiste als Kreis",
                };
                if after != before && !meant {
                    let part = [after.0 != before.0, after.1 != before.1, after.2 != before.2, after.3 != before.3, after.4 != before.4];
                    failed.lock().unwrap().push(format!("{name}: {:?} {what} {part:?}", w.rect));
                }
                if after != before || what == "Rechtsklick" || what == "mit Esc abgebrochen" {
                    p = start();
                }
            }
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Regler ziehen und Esc: Der alte Wert ist wieder da, kein Schritt im Verlauf, und Loslassen ändert nichts mehr.
#[test]
fn escape_brings_the_slider_back() {
    use egui::{Event, Key, Modifiers, PointerButton};
    for name in ["Seitenleiste voll", "Seitenleiste mehrere", "Formatbereich Effekte"] {
        let setup = surfaces::SURFACES.iter().find(|s| s.0 == name).unwrap().1;
        let start = || {
            let mut p = surfaces::start(setup);
            p.still();
            p.frames(vec![], 2);
            p
        };
        let p = start();
        let screen = p.ctx.content_rect();
        let all: Vec<egui::WidgetRect> = p.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).copied().collect());
        let mut seen = 0;
        // die Schrift jedes Systems macht die Regler anders breit; welche Fläche einer ist, zeigt das Ziehen
        for w in all.iter().filter(|w| w.enabled && w.sense == egui::Sense::click_and_drag() && screen.contains_rect(w.rect) && w.rect.left() > screen.right() - 330.0 && w.rect.height() == 22.0 && w.rect.width() > 60.0) {
            let mut p = start();
            let (from, to) = (w.rect.center(), w.rect.right_center() - egui::vec2(14.0, 0.0));
            let (map, steps, dirty) = (p.app.s.map.clone(), p.app.s.undo.len(), p.app.s.dirty);
            let button = |pressed, pos| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            let pull = |p: &mut Probe| {
                for e in [Event::PointerMoved(from), button(true, from), Event::PointerMoved(from + egui::vec2(10.0, 0.0)), Event::PointerMoved(to)] {
                    p.frames(vec![e], 2);
                }
            };
            pull(&mut p);
            if p.app.s.map == map && p.app.shared_draft.is_none() {
                continue;
            }
            seen += 1;
            p.frames(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 2);
            p.frames(vec![button(false, to)], 3);
            assert!(p.app.s.map == map, "{name}: geändert");
            assert_eq!((p.app.s.undo.len(), p.app.s.dirty), (steps, dirty), "{name}");
            // ohne Esc gilt der Wert
            pull(&mut p);
            p.frames(vec![button(false, to)], 3);
            assert_eq!(p.app.s.undo.len(), steps + 1, "{name}: ein Schritt");
        }
        assert!(seen > 0, "{name}: kein Regler");
    }
}

/// Im Fenster etwas anklicken und es mit Esc schließen lässt die Mindmap, wie sie war. Ohne Vorgabe nur
/// jedes siebte Bedienelement, alle mit `SURFACE=alle`.
#[test]
fn cancel_leaves_everything() {
    use egui::{Event, Key, Modifiers, PointerButton};
    let failed: std::sync::Mutex<Vec<String>> = Default::default();
    let only = std::env::var("SURFACE").unwrap_or_default();
    // „Ersetzen“ und „Ändern“ wirken hier sofort, das Fenster bleibt offen
    let at_once = ["Suchen und Ersetzen", "Rechtschreibung"];
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| !at_once.iter().any(|a| n.starts_with(a)) && (["", "alle"].contains(&only.as_str()) || n.contains(&only))).collect();
    shots::each(&list, |(name, setup)| {
        let start = || {
            let mut p = surfaces::start(*setup);
            p.still();
            p.frames(vec![], 2);
            p
        };
        let p = start();
        if !p.app.modal_open() {
            return;
        }
        let screen = p.ctx.content_rect();
        let all: Vec<(egui::LayerId, egui::WidgetRect)> = p.ctx.viewport(|v| v.prev_pass.widgets.layers().flat_map(|(l, w)| w.iter().map(move |w| (*l, *w))).collect());
        for (layer, w) in all.iter().filter(|(l, w)| l.order != egui::Order::Background && w.enabled && w.sense.senses_click() && w.interact_rect.is_positive() && screen.contains(w.interact_rect.center()) && w.rect.width() < 700.0).step_by(if only.is_empty() { 7 } else { 1 }) {
            let at = w.interact_rect.center();
            let mut p = start();
            if p.ctx.layer_id_at(at) != Some(*layer) {
                continue;
            }
            let before = (p.app.s.map.clone(), p.app.s.undo.len(), p.app.view);
            let button = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            for e in [Event::PointerMoved(at), button(true), button(false)] {
                p.frames(vec![e], 2);
            }
            p.frames(vec![], 2);
            // ging es dabei zu, war es ein Knopf, der übernimmt
            if !p.app.modal_open() {
                continue;
            }
            let mut n = 0;
            while p.app.modal_open() && n < 6 {
                p.frames(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
                n += 1;
            }
            let after = (p.app.s.map.clone(), p.app.s.undo.len(), p.app.view);
            if n == 6 || after != before {
                failed.lock().unwrap().push(format!("{name}: {:?} {n}× Esc, Map {} Schritte {}→{}", w.rect, after.0 != before.0, before.1, after.1));
            }
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Große Schaltflächen trennen ihr Wort. Vorgelesen wird es ganz, in jedem Register.
#[test]
fn split_words_are_spoken_whole() {
    let mut seen = 0;
    for tab in crate::app::buttons::all_tabs() {
        let mut p = crate::app::buttons::Probe::new(tab);
        p.still();
        p.ctx.enable_accesskit();
        p.frames(vec![], 2);
        for n in p.tree.iter().flat_map(|t| t.nodes.iter().filter_map(|n| n.1.label())) {
            seen += 1;
            assert!(!n.replace("- und ", "").contains("- "), "Register {tab}: „{n}“");
        }
    }
    assert!(seen > 500, "nur {seen} Namen");
}

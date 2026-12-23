//! Name und Ort dessen, was gedrückt wurde. Der Name kommt aus der ersten Quelle, die etwas weiß:
//! Angaben für Vorleseprogramme, Infotext, Text auf der Schaltfläche.

use super::*;
use std::hash::{Hash, Hasher};

/// Der gedrückte Bereich ist ein Bedienelement, nicht der Hintergrund eines Fensters oder die Arbeitsfläche.
pub(super) fn is_control(app: &Mindfrei, ctx: &egui::Context, id: egui::Id) -> bool {
    let Some(w) = ctx.viewport(|v| v.prev_pass.widgets.get(id).cloned()) else { return true };
    if !w.sense.senses_click() {
        return false;
    }
    // die Arbeitsfläche füllt die Ansicht; Fenster sperren mit einer Fläche alles hinter sich
    let screen = ctx.content_rect();
    let huge = |r: Rect, of: Rect| r.width() > of.width() * 0.6 && r.height() > of.height() * 0.6;
    !huge(w.rect, screen) && !(w.layer_id.order == egui::Order::Background && app.dev.center.is_some_and(|c| huge(w.rect, c)))
}

/// Tasten, die etwas auslösen: Kürzel und Sondertasten. Getippter Text gehört nicht ins Protokoll.
pub(super) fn keys(i: &egui::InputState) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for e in &i.raw.events {
        match e {
            egui::Event::Key { key, pressed: true, repeat: false, modifiers: m, .. } => {
                let special = matches!(
                    key,
                    Key::Escape | Key::Enter | Key::Tab | Key::Delete | Key::Insert | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::F1 | Key::F2 | Key::F3 | Key::F4 | Key::F5 | Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 | Key::F11 | Key::F12
                );
                // Alt Gr schreibt auf deutschen Tastaturen Zeichen wie @ und meldet sich als Strg+Alt
                let typed = m.ctrl && m.alt && !cfg!(target_os = "macos") && i.raw.events.iter().any(|e| matches!(e, egui::Event::Text(_)));
                if special || ((m.command || m.ctrl || (m.alt && !cfg!(target_os = "macos"))) && !typed) {
                    out.push(ctx_free_name(*m, *key));
                }
            }
            egui::Event::Copy => out.push(crate::app::keys("⌘C")),
            egui::Event::Cut => out.push(crate::app::keys("⌘X")),
            egui::Event::Paste(_) => out.push(crate::app::keys("⌘V")),
            _ => {}
        }
    }
    (!out.is_empty()).then(|| out.join(", "))
}

fn ctx_free_name(m: Modifiers, key: Key) -> String {
    let mut s = String::new();
    if m.command || m.ctrl {
        s.push('⌘');
    }
    if m.alt {
        s.push('⌥');
    }
    if m.shift {
        s.push('⇧');
    }
    // einzeln übersetzt, damit jede Reihenfolge der Zusatztasten stimmt
    s.chars().map(|c| crate::app::keys(&c.to_string())).collect::<String>() + key.name()
}

fn each_text(s: &egui::Shape, f: &mut impl FnMut(Rect, &str)) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| each_text(s, f)),
        egui::Shape::Text(t) => f(Rect::from_min_size(t.pos, t.galley.size()), t.galley.text()),
        _ => {}
    }
}

/// Prüfsumme aller Texte, die in diesem Bild zu sehen sind.
pub(super) fn texts_hash(ctx: &egui::Context) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
    ctx.graphics(|g| {
        for l in layers.iter().filter(|l| l.order != egui::Order::Tooltip) {
            for c in g.get(*l).into_iter().flat_map(|p| p.all_entries()) {
                each_text(&c.shape, &mut |_, t| t.hash(&mut h));
            }
        }
    });
    h.finish()
}

/// Das kleinste anklickbare Element an der Stelle, auch ein ausgegrautes.
fn control_at(ctx: &egui::Context, at: Pos2) -> Option<egui::WidgetRect> {
    let layer = ctx.layer_id_at(at)?;
    ctx.viewport(|v| {
        let area = |w: &egui::WidgetRect| w.interact_rect.area();
        let in_layer = |p: &egui::WidgetRects| p.get_layer(layer).filter(|w| w.sense.senses_click() && w.interact_rect.contains(at)).min_by(|a, b| area(a).total_cmp(&area(b))).cloned();
        in_layer(&v.this_pass.widgets).or_else(|| in_layer(&v.prev_pass.widgets))
    })
}

/// Eine ausgegraute Schaltfläche an der Stelle?
pub(super) fn is_grey(ctx: &egui::Context, at: Pos2) -> bool {
    control_at(ctx, at).is_some_and(|w| !w.enabled)
}

fn texts_in(ctx: &egui::Context, w: &egui::WidgetRect) -> String {
    let mut found = Vec::new();
    ctx.graphics(|g| {
        for c in g.get(w.layer_id).into_iter().flat_map(|p| p.all_entries()) {
            each_text(&c.shape, &mut |r, t| {
                let t = t.trim();
                if w.rect.expand(2.0).contains_rect(r) && !t.is_empty() && !found.iter().any(|f| f == t) {
                    found.push(t.to_string());
                }
            });
        }
    });
    // große Schaltflächen trennen ihr Wort: „Rück-␤gängig“
    found.join(" ").replace("-\n", "").replace('\n', " ")
}

/// Text auf dem Bedienelement an der Stelle, solange es noch zu sehen ist.
pub(super) fn painted_at(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> String {
    control_at(ctx, at).filter(|w| is_control(app, ctx, w.id)).map(|w| texts_in(ctx, &w)).unwrap_or_default()
}

/// Text aus der Mindmap bleibt draußen, wenn er nicht verlangt ist.
fn private(app: &Mindfrei, at: Pos2, on_map: bool, s: &str) -> String {
    let s = s.trim();
    if app.beh.dev.content || s.is_empty() {
        return s.to_string();
    }
    let map = &app.s.map;
    let own = |t: &str| !t.is_empty() && (t == s || (on_map && (t.contains(s) || s.contains(t))));
    let hit = map.nodes.iter().filter(|n| n.alive).any(|n| own(n.text.trim()) || own(n.note.trim())) || map.page_titles().iter().any(|t| own(t.trim())) || app.tb_cells.iter().any(|c| on_map && c.0.contains(at));
    if hit { devlog::hidden(s) } else { s.to_string() }
}

/// Liegt die Stelle in der Ansicht mit der Mindmap und nicht in einem Fenster oder Menü darüber?
fn on_map(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> bool {
    app.backstage.is_none() && app.dev.center.is_some_and(|c| c.contains(at)) && ctx.layer_id_at(at).is_none_or(|l| l.order == egui::Order::Background)
}

pub(super) fn name(app: &Mindfrei, ctx: &egui::Context, id: Option<egui::Id>, at: Pos2, painted: &str) -> String {
    let map = on_map(app, ctx, at);
    let info = ctx.output(|o| {
        o.events.iter().find_map(|e| match e {
            egui::output::OutputEvent::Clicked(i) | egui::output::OutputEvent::DoubleClicked(i) | egui::output::OutputEvent::TripleClicked(i) => Some(i.clone()),
            _ => None,
        })
    });
    if let Some(i) = info.filter(|_| id.is_some()) {
        if i.current_text_value.is_some() {
            return match i.hint_text.filter(|h| !h.is_empty()) {
                Some(h) => format!("{} „{h}“", tr("Eingabefeld")),
                None => tr("Eingabefeld").into(),
            };
        }
        if let Some(l) = i.label.filter(|l| !l.trim().is_empty()) {
            let state = i.selected.map_or(String::new(), |on| format!(" ({})", tr(if on { "an" } else { "aus" })));
            return format!("„{}“{state}", private(app, at, map, &l.replace("-\n", "").replace('\n', " ")));
        }
    }
    let tip = syslook::clicked_tip(ctx);
    let label = private(app, at, map, painted);
    let named = match (label.is_empty(), tip) {
        (false, _) => format!("„{label}“"),
        (true, Some(t)) => format!("„{}“", private(app, at, map, &t)),
        (true, None) => String::new(),
    };
    if id.is_some() {
        return if named.is_empty() { tr("Schaltfläche ohne Namen").into() } else { named };
    }
    // nichts Klickbares getroffen: vielleicht eine graue Schaltfläche
    let grey = control_at(ctx, at).filter(|w| !w.enabled).map(|w| private(app, at, map, &texts_in(ctx, &w)));
    match grey {
        Some(g) if g.is_empty() => tr("Ausgegraute Schaltfläche").into(),
        Some(g) => format!("{} „{g}“", tr("Ausgegraute Schaltfläche")),
        None if map => tr("Arbeitsfläche").into(),
        None => tr("Leere Stelle").into(),
    }
}

/// Wo im Fenster gedrückt wurde.
pub(super) fn place(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> String {
    if let Some(l) = ctx.layer_id_at(at).filter(|l| l.order != egui::Order::Background) {
        return match state::window_title(ctx, l) {
            Some(w) => trf("Fenster „{}“", &[&w]),
            None => tr("Menü").into(),
        };
    }
    if let Some(p) = app.backstage {
        let page = if p == backstage::Page::Options { format!("{} › {}", tr(p.label()), tr(app.opt_cat.label())) } else { tr(p.label()).to_string() };
        return format!("{} › {page}", tr("Datei"));
    }
    match app.dev.center {
        Some(c) if c.contains(at) => tr(state::view_name(app.view)).into(),
        Some(c) if at.y < c.top() => trf("Register {}", &[&tr(ribbon::tab_label(app.ribbon_tab))]),
        Some(c) if at.y > c.bottom() => tr("Statusleiste").into(),
        Some(_) => tr("Seitenleiste").into(),
        None => tr("Programmfenster").into(),
    }
}

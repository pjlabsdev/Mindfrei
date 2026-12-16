//! KeyTips wie in Office und GridCraft (`keytips.rs`, MIT/Apache-2.0): Alt (allein gedrückt
//! und losgelassen) oder F10 blendet Buchstaben über den Registern ein; ein Buchstabe öffnet das
//! Register, die nächsten lösen den Knopf aus. Esc geht eine Stufe zurück.

use super::ribbon::{Tok, TB_TAB};
use super::*;

/// Registerbuchstaben: Datei, Start, Einfügen, Format, Gestalten, Design, Ansicht, Hilfe und das Kontextregister Schriftkopf.
pub const TAB_KEYS: [(&str, Option<usize>); 9] = [("D", None), ("R", Some(0)), ("F", Some(1)), ("O", Some(2)), ("G", Some(3)), ("E", Some(4)), ("W", Some(5)), ("H", Some(6)), ("T", Some(TB_TAB))];

/// (Register, Folge, Befehl, Beschriftung des Knopfs im Menüband)
pub const TABLE: &[(usize, &str, &str, &str)] = &[
    (0, "V", "edit.paste", "Einfügen"),
    (0, "X", "edit.cut", "Ausschneiden"),
    (0, "C", "edit.copy", "Kopieren"),
    (0, "DU", "edit.duplicate", "Duplizieren"),
    (0, "U", "node.child", "Unterpunkt"),
    (0, "N", "node.sibling", "Nachbar-\npunkt"),
    (0, "B", "node.edit", "Bearbeiten"),
    (0, "L", "node.delete", "Löschen"),
    (0, "HA", "node.main", "Hauptast"),
    (0, "Z", "edit.undo", "Rück-\ngängig"),
    (0, "Y", "edit.redo", "Wieder-\nholen"),
    (0, "O", "node.up", "Nach oben"),
    (0, "T", "node.down", "Nach unten"),
    (0, "K", "node.fold", "Einklappen"),
    (0, "K", "node.fold", "Ausklappen"),
    (0, "Q", "find.command", "Befehl suchen"),
    (0, "E", "find.replace", "Ersetzen"),
    (0, "A", "edit.selectAll", "Alles auswählen"),
    (0, "P", "node.parent", "Elternthema"),
    (0, "I", "node.before", "Thema davor"),
    (0, "S", "find", "Suchen"),
    (0, "W", "find.next", "Nächster Treffer"),
    (1, "U", "node.child", "Unterpunkt"),
    (1, "N", "node.sibling", "Nachbar-\npunkt"),
    (1, "H", "node.main", "Hauptast"),
    (1, "FT", "node.floating", "Freies Thema"),
    (1, "B", "arrow.start", "Beziehung"),
    (1, "R", "node.boundary", "Umrandung"),
    (1, "Z", "node.summary", "Zusammen-\nfassung"),
    (1, "O", "node.note", "Notiz"),
    (1, "L", "node.link", "Link"),
    (1, "A", "node.taskEdit", "Aufgabe"),
    (1, "K", "node.commentEdit", "Kommentar"),
    (1, "C", "node.callout", "Callout"),
    (1, "I", "node.imagePick", "Bild"),
    (1, "P", "node.tableEdit", "Tabelle"),
    (1, "FO", "node.formulaEdit", "Formel"),
    (1, "V", "node.linkPick", "Link zu Punkt"),
    (1, "T", "node.tagsEdit", "Tags"),
    (3, "M", "layout.mindmap", "Mindmap"),
    (3, "R", "layout.right", "Rechts"),
    (3, "L", "layout.left", "Links"),
    (3, "O", "layout.org", "Organi-\ngramm"),
    (3, "B", "layout.tree", "Baum"),
    (3, "Z", "layout.timeline", "Zeitachse"),
    (3, "F", "layout.fishbone", "Fisch-\ngräte"),
    (4, "N", "style.numbering", "Nummerierung"),
    (4, "DK", "design.Klassisch", "Klassisch"),
    (4, "DM", "design.Modern", "Modern"),
    (4, "DO", "design.Ozean", "Ozean"),
    (4, "DN", "design.Nordisch", "Nordisch"),
    (4, "DI", "design.Minimal", "Minimal"),
    (4, "DW", "design.Wald", "Wald"),
    (2, "S", "view.titleBlock", "Schriftkopf"),
    (TB_TAB, "S", "paper.tb.standard", "Standard"),
    (TB_TAB, "K", "paper.tb.compact", "Kompakt"),
    (TB_TAB, "T", "paper.tb.technical", "Technisch"),
    (TB_TAB, "P", "paper.tb.project", "Projekt"),
    (TB_TAB, "N", "paper.tb.minimal", "Nur Titel"),
    (2, "A", "branch.auto", "Automatisch"),
    (2, "1", "node.bold", "Fett"),
    (5, "B", "view.kanban", "Kanban"),
    (5, "I", "view.brainstorm", "Brain-\nstorming"),
    (5, "Z", "view.zen", "Zen-\nModus"),
    (5, "MK", "view.minimap", "Übersichtskarte"),
    (5, "AZ", "view.selection", "Auswahl\nzeigen"),
    (6, "Q", "find.command", "Befehl\nsuchen"),
    (5, "E", "view.fit", "Einpassen"),
    (5, "MM", "view.map", "Mindmap"),
    (5, "GL", "view.outline", "Gliede-\nrung"),
    (5, "GA", "view.gantt", "Gantt"),
    (5, "PR", "view.present", "Präsen-\ntation"),
    (5, "F", "view.focus", "Fokus"),
    (5, "V", "view.zoomIn", "Vergrößern"),
    (5, "K", "view.zoomOut", "Verkleinern"),
    (5, "1", "view.zoom100", "100 %"),
    (5, "AE", "view.collapseAll", "Alles\neinklappen"),
    (5, "AA", "view.expandAll", "Alles\nausklappen"),
    (5, "PE", "view.panel", "Eigenschaften"),
    (5, "MB", "view.ribbon", "Menüband minimieren"),
    (6, "T", "help.keys", "Tasten-\nkürzel"),
    (6, "Ü", "help.about", "Über\nMindfrei"),
    (6, "U", "help.update", "Nach\nUpdates"),
    (6, "E", "file.options", "Einstel-\nlungen"),
];

/// Zustand: `None` aus; `Some(None, "")` Registerebene; `Some(Some(tab), prefix)` Knopfebene.
#[derive(Default)]
pub struct KeyTips {
    pub level: Option<(Option<usize>, String)>,
    alt_armed: bool,
    alt_down: bool,
    pub(super) overflow: Option<Rect>,
    pub(super) mouse_menu: Option<usize>,
    pub(super) more: bool,
}

fn rects_id() -> egui::Id {
    egui::Id::unique("pj_ribbon_rects")
}

/// Die Knöpfe melden hier, wo sie liegen (Beschriftung → Rechteck), damit die KeyTips darüber erscheinen.
pub fn register(ctx: &egui::Context, label: &str, rect: Rect) {
    let key = label.split("  ").next().unwrap_or(label).to_string();
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<(String, Rect)>>(rects_id()).push((key, rect)));
}

pub fn clear_rects(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Vec<(String, Rect)>>(rects_id(), Vec::new()));
}

impl KeyTips {
    pub fn clear(&mut self) {
        self.level = None;
        self.more = false;
        self.alt_armed = false;
    }

    pub fn active(&self) -> bool {
        self.level.is_some()
    }

    /// Verarbeitet Tasten, bevor die übrigen Kürzel sie sehen.
    pub fn process(app: &mut Mindfrei, ctx: &egui::Context) {
        let editing = app.edit.is_some() || ctx.memory(|m| m.focused().is_some());
        let (focused, mods, click, keypress) = ctx.input(|i| (
            i.focused, i.modifiers, i.pointer.any_pressed(),
            i.events.iter().any(|e| matches!(e, egui::Event::Key { pressed: true, .. } | egui::Event::Text(_))),
        ));
        let was_alt = std::mem::replace(&mut app.keytips.alt_down, mods.alt);
        // Beim Wechsel von KeyTips zur Maus den angezeigten Inhalt beibehalten.
        if click && focused && app.keytips.more {
            app.keytips.mouse_menu = Some(app.ribbon_tab);
        }
        if !focused || app.backstage.is_some() || app.zen {
            app.keytips.mouse_menu = None;
        }
        if !focused || click || editing || app.backstage.is_some() || app.zen || mods.command || mods.ctrl {
            app.keytips.clear();
            return;
        }
        let toggle = !mods.alt && app.keytips.alt_armed && !keypress && !mods.shift;
        app.keytips.alt_armed = mods.alt && !mods.shift && !keypress && (!was_alt || app.keytips.alt_armed);
        if toggle || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F10)) {
            let open = !app.keytips.active();
            app.keytips.clear();
            if open {
                app.keytips.mouse_menu = None;
                app.keytips.level = Some((None, String::new()));
            }
        }
        let register = |name: &str| TAB_KEYS.iter().find(|(k, target)| *k == name && (*target != Some(TB_TAB) || app.tb_tools));
        // Auf dem Mac dient Option der Eingabe von Sonderzeichen.
        if !cfg!(target_os = "macos") && mods.alt && !mods.shift && !app.keytips.active()
            && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, repeat: false, .. }
                if register(key.name()).is_some()))) {
            app.keytips.level = Some((None, String::new()));
        }
        let Some((tab, prefix)) = app.keytips.level.clone() else { return };

        // Buchstaben und Esc abfangen
        let typed: Vec<String> = ctx.input_mut(|i| {
            let mut out = Vec::new();
            // Manche Plattformen liefern zusätzlich Text, andere nur Tastencodes.
            let has_text = i.events.iter().any(|e| matches!(e, egui::Event::Text(_)));
            i.events.retain(|e| match e {
                egui::Event::Text(t) => {
                    out.push(t.to_uppercase());
                    false
                }
                egui::Event::Key { key: Key::Escape, pressed: true, .. } => {
                    out.push("\u{1b}".into());
                    false
                }
                egui::Event::Key { key, pressed: true, repeat, .. } => {
                    if !has_text && !repeat && key.name().len() == 1 {
                        out.push(key.name().to_uppercase());
                    }
                    false
                }
                _ => true,
            });
            out
        });
        let (mut tab, mut prefix) = (tab, prefix);
        for t in typed {
            if t == "\u{1b}" {
                app.keytips.level = match &app.keytips.level {
                    Some((Some(_), p)) if !p.is_empty() => Some((tab, String::new())),
                    Some((Some(_), _)) if app.keytips.more => {
                        app.keytips.more = false;
                        Some((tab, String::new()))
                    }
                    Some((Some(_), _)) => Some((None, String::new())),
                    _ => None,
                };
                return;
            }
            match tab {
                None => {
                    let Some((_, target)) = register(&t) else { continue };
                    match target {
                        None => {
                            app.keytips.level = None;
                            app.run("file.backstage");
                            return;
                        }
                        Some(i) => {
                            app.ribbon_tab = *i;
                            app.ribbon_collapsed = false;
                            tab = Some(*i);
                            prefix.clear();
                            app.keytips.level = Some((tab, String::new()));
                        }
                    }
                }
                Some(tab_i) => {
                    if prefix.is_empty() && t == "0" && app.keytips.overflow.is_some() {
                        app.keytips.more = true;
                        continue;
                    }
                    let seq = format!("{prefix}{t}");
                    let entries: Vec<_> = TABLE.iter().filter(|(ti, k, _, _)| *ti == tab_i && k.starts_with(&seq)).collect();
                    if let Some((_, _, cmd, _)) = entries.iter().find(|(_, k, _, _)| *k == seq) {
                        if !enabled(app, cmd) {
                            continue;
                        }
                        app.keytips.clear();
                        let cmd = *cmd;
                        if cmd == "branch.auto" {
                            // über den Befehl: kein leerer Verlaufsschritt, wenn kein Ast gewählt ist
                            app.exec("format.branchColor", serde_json::json!({"color": null}));
                        } else {
                            app.run(cmd);
                        }
                        return;
                    } else if !entries.is_empty() {
                        prefix = seq;
                        app.keytips.level = Some((tab, prefix.clone()));
                    }
                }
            }
        }
    }

}

fn enabled(app: &Mindfrei, cmd: &str) -> bool {
    let root = app.s.sel == app.s.map.root;
    match cmd {
        "edit.cut" | "edit.duplicate" | "node.delete" | "node.up" | "node.down" |
        "node.before" | "node.parent" | "branch.auto" => !root,
        "node.summary" => !app.s.map.nodes[app.s.sel].children.is_empty(),
        "node.fold" => !root && !app.s.map.nodes[app.s.sel].children.is_empty(),
        "node.bold" => app.s.map.depth(app.s.sel) >= 2,
        "edit.undo" => !app.s.undo.is_empty(),
        "edit.redo" => !app.s.redo.is_empty(),
        "find.next" => !app.hits.is_empty(),
        "help.update" => !cfg!(target_arch = "wasm32"),
        _ => true,
    }
}

fn badge(painter: &egui::Painter, k: &Tok, text: &str, at: Pos2) {
    let g = painter.layout_no_wrap(text.into(), FontId::new(10.5, family(true)), k.text);
    let r = Rect::from_center_size(at, g.size() + vec2(7.0, 3.0));
    painter.rect_filled(r, 2.0, k.input_bg);
    painter.rect_stroke(r, 2.0, Stroke::new(1.0, k.dim), StrokeKind::Inside);
    painter.galley(r.min + vec2(3.5, 1.5), g, k.text);
}

/// Zeichnet die KeyTips über das Menüband.
pub fn paint(app: &Mindfrei, ctx: &egui::Context, tab_rects: &[(usize, Rect)], file_rect: Option<Rect>) {
    let Some((tab, prefix)) = &app.keytips.level else { return };
    let k = Tok::of(app.theme());
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("pj_keytips")));
    match tab {
        None => {
            if let Some(r) = file_rect {
                badge(&painter, &k, "D", r.center_bottom());
            }
            for (i, r) in tab_rects {
                if let Some((key, _)) = TAB_KEYS.iter().find(|(_, t)| *t == Some(*i)) {
                    badge(&painter, &k, key, r.center_bottom());
                }
            }
        }
        Some(t) => {
            let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
            if let Some(rect) = app.keytips.overflow.filter(|_| prefix.is_empty() && !app.keytips.more) {
                badge(&painter, &k, "0", rect.right_top() + vec2(-10.0, 29.0));
            }
            for (ti, seq, cmd, label) in TABLE {
                if ti != t || !seq.starts_with(prefix.as_str()) || !enabled(app, cmd) {
                    continue;
                }
                if let Some((_, r)) = rects.iter().find(|(l, _)| l == label) {
                    let rest = &seq[prefix.len()..];
                    let at = if r.height() > 40.0 { r.right_top() + vec2(-10.0, 29.0) } else { pos2(r.left() + 12.0, r.center().y) };
                    badge(&painter, &k, rest, at);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    fn frame(ctx: &egui::Context, app: &mut Mindfrei, modifiers: Modifiers, events: Vec<egui::Event>, focused: bool) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760.0, 500.0))),
            events: std::iter::once(egui::Event::ModifiersChanged(modifiers)).chain(events).collect(), focused, ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            KeyTips::process(app, ctx);
            ribbon::show(app, ui);
        });
        out.textures_delta.clear();
    }

    fn command_rect(ctx: &egui::Context, label: &str) -> Rect {
        let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
        rects.iter().find(|(l, _)| l == label).unwrap_or_else(|| panic!("Fehlt: {label}")).1
    }

    fn click(ctx: &egui::Context, app: &mut Mindfrei, pos: Pos2) {
        for pressed in [true, false] {
            let button = egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            frame(ctx, app, Modifiers::NONE, vec![egui::Event::PointerMoved(pos), button], true);
        }
        for _ in 0..3 {
            frame(ctx, app, Modifiers::NONE, vec![], true);
        }
    }

    fn overflow_format() -> (egui::Context, Mindfrei) {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.ribbon_tab = 2;
        for _ in 0..3 {
            frame(&ctx, &mut app, Modifiers::NONE, vec![], true);
        }
        let pos = app.keytips.overflow.unwrap().center();
        click(&ctx, &mut app, pos);
        (ctx, app)
    }

    #[test]
    fn overflow_keeps_all_ribbon_buttons_reachable() {
        for tab in 0..=ribbon::TB_TAB {
            let buttons = |width| {
                let ctx = egui::Context::default();
                let mut app = Mindfrei::with_settings(&ctx, Settings::default());
                if tab == ribbon::TB_TAB {
                    app.run("paper.tb.compact");
                }
                app.ribbon_tab = tab;
                for _ in 0..4 {
                    let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 500.0))), ..Default::default() };
                    ctx.run_ui(input, |ui| ribbon::show(&mut app, ui)).textures_delta.clear();
                }
                if let Some(rect) = app.keytips.overflow {
                    click(&ctx, &mut app, rect.center());
                }
                let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
                let mut labels: Vec<_> = rects.into_iter().map(|(label, rect)| {
                    assert!(rect.left() >= 0.0 && rect.right() <= width && rect.bottom() <= 500.0, "{tab} {label} {rect:?}");
                    label
                }).collect();
                if app.keytips.overflow.is_some() {
                    let more = labels.iter().position(|l| l == "Weitere").unwrap();
                    labels.remove(more);
                }
                labels.sort();
                labels
            };
            assert_eq!(buttons(760.0), buttons(2400.0), "Register {tab}");
        }
    }

    fn gallery(app: &mut Mindfrei, ctx: &egui::Context, tab: usize, button: &str) -> Vec<(String, Pos2)> {
        app.ribbon_tab = tab;
        for _ in 0..3 {
            frame(ctx, app, Modifiers::NONE, vec![], true);
        }
        click(ctx, app, command_rect(ctx, button).center());
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(760.0, 500.0));
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| ribbon::show(app, ui));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => {
                let rect = t.galley.rect.translate(t.pos.to_vec2());
                (screen.contains_rect(rect) && s.clip_rect.contains_rect(rect)).then(|| (t.galley.text().to_owned(), rect.center()))
            }
            _ => None,
        }).collect()
    }

    fn scroll_gallery(ctx: &egui::Context, app: &mut Mindfrei) {
        let wheel = egui::Event::MouseWheel { phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -900.0), modifiers: Modifiers::NONE };
        frame(ctx, app, Modifiers::NONE, vec![egui::Event::PointerMoved(pos2(440.0, 340.0)), wheel], true);
        for _ in 0..15 {
            frame(ctx, app, Modifiers::NONE, vec![], true);
        }
    }

    #[test]
    fn gallery_scrolls_to_last_design() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        gallery(&mut app, &ctx, 4, "Alle Designs");
        scroll_gallery(&ctx, &mut app);
        let last = crate::theme::designs().last().unwrap().name;
        let rect = command_rect(&ctx, last);
        assert!(rect.bottom() < 500.0 && rect.right() < 760.0, "{rect:?}");
        click(&ctx, &mut app, rect.center());
        assert_eq!(app.current_design().as_deref(), Some(last));
    }

    #[test]
    fn gallery_scrolls_to_last_symbol_in_nested_menu() {
        let (ctx, mut app) = overflow_format();
        let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
        let more = rects.iter().find(|(l, r)| l == "Weitere" && Some(*r) != app.keytips.overflow).unwrap().1;
        click(&ctx, &mut app, more.center());
        let last = mindfrei_core::model::icons().last().unwrap();
        let id = egui::Id::unique(("visible_icon", last));
        scroll_gallery(&ctx, &mut app);
        let rect = ctx.data(|d| d.get_temp::<Rect>(id)).expect("Letztes Symbol sichtbar");
        assert!(rect.right() < 760.0 && rect.bottom() < 500.0);
        click(&ctx, &mut app, rect.center());
        assert!(app.s.map.nodes[app.s.sel].icons.iter().any(|i| i == last));
    }

    fn paper_menu(scale: bool) -> (egui::Context, Mindfrei) {
        let (ctx, mut app) = overflow_format();
        app.run("paper.custom");
        for _ in 0..4 {
            frame(&ctx, &mut app, Modifiers::NONE, vec![], true);
        }
        let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
        let label = if scale { "Maßstab" } else { "Papier" };
        let pos = rects.iter().find(|(l, _)| l.starts_with(label)).unwrap().1.center();
        click(&ctx, &mut app, pos);
        (ctx, app)
    }

    fn label_center(ctx: &egui::Context, app: &mut Mindfrei, label: &str) -> Pos2 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760.0, 500.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| ribbon::show(app, ui));
        out.textures_delta.clear();
        out.shapes.iter().rev().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.galley.rect.center() + t.pos.to_vec2()),
            _ => None,
        }).unwrap_or_else(|| panic!("Fehlt: {label}"))
    }

    fn drag_label(ctx: &egui::Context, app: &mut Mindfrei, label: &str, offset: f32) {
        let start = label_center(ctx, app, label) + vec2(offset, 0.0);
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        frame(ctx, app, Modifiers::NONE, vec![egui::Event::PointerMoved(start), button(start, true)], true);
        let before = app.s.undo.len();
        for dx in [9.0, 18.0, 24.0] {
            frame(ctx, app, Modifiers::NONE, vec![egui::Event::PointerMoved(start + vec2(dx, 0.0))], true);
        }
        assert_eq!(app.s.undo.len(), before);
        frame(ctx, app, Modifiers::NONE, vec![button(start + vec2(24.0, 0.0), false)], true);
        assert_eq!(app.s.undo.len(), before + 1, "{label}");
    }

    fn paper_roundtrip(app: &mut Mindfrei, name: &str) -> crate::page::PageSetup {
        let dir = std::env::temp_dir().join(format!("mindfrei-paper-{name}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("Map.mm");
        app.s.path = Some(path.clone());
        assert!(app.save(false));
        let map = Session::open(&path).unwrap().map;
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(map.style.page, app.s.map.style.page);
        crate::page::PageSetup::decode(map.style.page.as_deref().unwrap())
    }

    #[test]
    fn paper_drag_escape_discards_typed_scale() {
        let (ctx, mut app) = paper_menu(true);
        let before = app.s.undo.len();
        let pos = label_center(&ctx, &mut app, "100");
        click(&ctx, &mut app, pos);
        frame(&ctx, &mut app, Modifiers::NONE, vec![egui::Event::Text("133".into())], true);
        assert!(matches!(app.paper_draft, Some((_, PaperDraft::Scale(133.0)))));
        frame(&ctx, &mut app, Modifiers::NONE, vec![key(Key::Escape)], true);
        app.finish_closed_paper_menu(&ctx);
        assert!(app.paper_draft.is_none());
        assert_eq!(app.s.undo.len(), before);
    }

    #[test]
    fn paper_drag_save_while_typing_width() {
        let (ctx, mut app) = paper_menu(false);
        let pos = label_center(&ctx, &mut app, "500");
        click(&ctx, &mut app, pos);
        for digit in ["6", "2", "5"] {
            frame(&ctx, &mut app, Modifiers::NONE, vec![egui::Event::Text(digit.into())], true);
        }
        let ps = paper_roundtrip(&mut app, "typing");
        assert_eq!(ps.custom, (625.0, 300.0));
    }

    #[test]
    fn paper_drag_custom_size() {
        let (ctx, mut app) = paper_menu(false);
        drag_label(&ctx, &mut app, "500", 0.0);
        drag_label(&ctx, &mut app, "300", 0.0);
        let ps = paper_roundtrip(&mut app, "size");
        assert!(ps.custom.0 > 500.0 && ps.custom.1 > 300.0);
    }

    #[test]
    fn paper_drag_margin() {
        let (ctx, mut app) = paper_menu(false);
        drag_label(&ctx, &mut app, "Rand", 48.0);
        let ps = paper_roundtrip(&mut app, "margin");
        assert!(ps.margin_mm > 10.0);
    }

    #[test]
    fn paper_drag_margin_typed_then_adjusted() {
        let (ctx, mut app) = paper_menu(false);
        let before = app.s.undo.len();
        let pos = label_center(&ctx, &mut app, "10");
        click(&ctx, &mut app, pos);
        for digit in ["1", "5"] {
            frame(&ctx, &mut app, Modifiers::NONE, vec![egui::Event::Text(digit.into())], true);
        }
        assert_eq!(app.s.undo.len(), before);
        frame(&ctx, &mut app, Modifiers::NONE, vec![key(Key::Enter)], true);
        assert_eq!(app.s.undo.len(), before + 1);
        drag_label(&ctx, &mut app, "Rand", 57.0);
        let ps = paper_roundtrip(&mut app, "margin-typed");
        assert!(ps.margin_mm > 15.0);
        app.undo();
        let ps = crate::page::PageSetup::decode(app.s.map.style.page.as_deref().unwrap());
        assert_eq!(ps.margin_mm, 15.0);
    }

    #[test]
    fn paper_drag_scale_preset_exits_fit_and_avoids_duplicate_undo() {
        let (ctx, mut app) = paper_menu(true);
        let fit = label_center(&ctx, &mut app, "Auf ein Blatt verkleinern");
        click(&ctx, &mut app, fit);
        let before = app.s.undo.len();
        let pos = label_center(&ctx, &mut app, "125 %");
        click(&ctx, &mut app, pos);
        let pos = label_center(&ctx, &mut app, "125 %");
        click(&ctx, &mut app, pos);
        assert_eq!(app.s.undo.len(), before + 1);
        let ps = paper_roundtrip(&mut app, "preset");
        assert_eq!(ps.scale_pct, 125.0);
        assert!(!ps.fit_one);
        app.undo();
        assert!(crate::page::PageSetup::decode(app.s.map.style.page.as_deref().unwrap()).fit_one);
    }

    #[test]
    fn paper_drag_scale() {
        let (ctx, mut app) = paper_menu(true);
        drag_label(&ctx, &mut app, "100", 0.0);
        let ps = paper_roundtrip(&mut app, "scale");
        assert!(ps.scale_pct > 100.0);
    }

    #[test]
    fn gallery_last_layout_can_be_applied() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let labels = gallery(&mut app, &ctx, 3, "Weitere");
        for kind in LayoutKind::ALL {
            assert!(labels.iter().any(|(l, _)| l == crate::i18n::tr(kind.label())), "{}", kind.label());
        }
        let last = *LayoutKind::ALL.last().unwrap();
        let pos = labels.iter().find(|(l, _)| l == crate::i18n::tr(last.label())).unwrap().1;
        click(&ctx, &mut app, pos);
        assert_eq!(app.s.map.style.layout, last);
        assert!(!egui::Popup::is_any_open(&ctx));
    }

    #[test]
    fn gallery_color_selection_and_automatic_reset() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let labels = gallery(&mut app, &ctx, 4, "Farben");
        for theme in &app.themes {
            assert!(labels.iter().any(|(l, _)| l == crate::i18n::tr(theme.name)), "{}", theme.name);
        }
        let last = app.themes.last().unwrap().name;
        let pos = labels.iter().find(|(l, _)| l == crate::i18n::tr(last)).unwrap().1;
        click(&ctx, &mut app, pos);
        assert_eq!(app.s.map.style.theme.as_deref(), Some(last));
        let labels = gallery(&mut app, &ctx, 4, "Farben");
        let automatic = crate::i18n::tr("Automatisch (hell/dunkel wie die Arbeitsfläche)");
        let pos = labels.iter().find(|(l, _)| l == automatic).unwrap().1;
        click(&ctx, &mut app, pos);
        assert!(app.s.map.style.theme.is_none());
        app.undo();
        assert_eq!(app.s.map.style.theme.as_deref(), Some(last));
    }

    #[test]
    fn overflow_preserves_group_label_space() {
        let (ctx, _app) = overflow_format();
        let top = command_rect(&ctx, "Entfernen");
        let lower = command_rect(&ctx, "Kopfzeile");
        assert!(lower.top() - top.top() >= 70.0, "{top:?}, {lower:?}");
    }

    #[test]
    fn overflow_keeps_header_menu_open() {
        let (ctx, mut app) = overflow_format();
        let header = command_rect(&ctx, "Kopfzeile");
        click(&ctx, &mut app, header.center());
        assert!(egui::Popup::is_any_open(&ctx));
        assert_eq!(command_rect(&ctx, "Kopfzeile"), header);
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760.0, 500.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| ribbon::show(&mut app, ui));
        out.textures_delta.clear();
        let preset = out.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == crate::i18n::tr("Titel · Datum · Seite x von y") => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        }).expect("Vorlage im Untermenü");
        click(&ctx, &mut app, preset);
        let page = app.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        assert_eq!(page.header[0], "{titel}");
        assert_eq!(page.header[1], "{datum}");
        frame(&ctx, &mut app, Modifiers::NONE, vec![key(Key::Escape)], true);
        assert!(app.keytips.mouse_menu.is_none());
    }

    #[test]
    fn title_block_keytips_follow_context() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let press = |app: &mut Mindfrei, k| {
            let up = egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
            frame(&ctx, app, Modifiers::NONE, vec![key(k), up], true);
        };
        press(&mut app, Key::F10);
        press(&mut app, Key::T);
        assert_ne!(app.ribbon_tab, TB_TAB);
        press(&mut app, Key::O);
        press(&mut app, Key::S);
        assert!(app.tb_tools && !app.keytips.active());
        press(&mut app, Key::F10);
        press(&mut app, Key::T);
        assert_eq!(app.keytips.level, Some((Some(TB_TAB), String::new())));
        press(&mut app, Key::N);
        let ps = crate::page::PageSetup::decode(app.s.map.style.page.as_deref().unwrap());
        assert_eq!(ps.title_block.fields.len(), 2);
    }

    #[test]
    fn keyboard_reaches_more_and_runs_one_command() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let press = |app: &mut Mindfrei, events| frame(&ctx, app, Modifiers::NONE, events, true);
        press(&mut app, vec![key(Key::F10)]);
        press(&mut app, vec![key(Key::W), egui::Event::Text("w".into())]);
        assert_eq!(app.keytips.level, Some((Some(5), String::new())));
        assert!(app.keytips.overflow.is_some());
        press(&mut app, vec![key(Key::Num0)]);
        press(&mut app, vec![]);
        assert!(app.keytips.more);
        let rects: Vec<(String, Rect)> = ctx.data(|d| d.get_temp(rects_id())).unwrap_or_default();
        assert!(rects.iter().any(|(label, _)| label == "Übersichtskarte"));
        press(&mut app, vec![key(Key::Escape)]);
        assert!(!app.keytips.more && app.keytips.active());
        let before = app.minimap;
        press(&mut app, vec![key(Key::M), egui::Event::Text("m".into())]);
        press(&mut app, vec![key(Key::K)]);
        assert_ne!(before, app.minimap);
        assert!(!app.keytips.active());
    }

    #[test]
    fn alt_tracks_edges_and_disabled_commands_stay_inactive() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.s.sel = app.s.map.root;
        frame(&ctx, &mut app, Modifiers::ALT, vec![key(Key::ArrowUp)], true);
        frame(&ctx, &mut app, Modifiers::ALT, vec![], true);
        frame(&ctx, &mut app, Modifiers::NONE, vec![], true);
        assert!(!app.keytips.active());
        frame(&ctx, &mut app, Modifiers::ALT, vec![], true);
        frame(&ctx, &mut app, Modifiers::NONE, vec![], true);
        assert!(app.keytips.active());
        frame(&ctx, &mut app, Modifiers::NONE, vec![key(Key::R), key(Key::L)], true);
        assert_eq!(app.keytips.level, Some((Some(0), String::new())));
        frame(&ctx, &mut app, Modifiers::NONE, vec![], false);
        assert!(!app.keytips.active());
    }

    #[test]
    fn no_prefix_conflicts() {
        for (t, k, c, _) in TABLE {
            for (t2, k2, c2, _) in TABLE {
                if t == t2 && (k != k2 || c != c2) && k2.starts_with(k) {
                    panic!("KeyTip {k} ({c}) verdeckt {k2} ({c2}) im Register {t}");
                }
            }
        }
    }
}

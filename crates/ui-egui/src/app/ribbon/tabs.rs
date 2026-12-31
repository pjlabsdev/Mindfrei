//! Registerzeile: Datei, feste Register, Kontext-Register und das Suchfeld. Was im schmalen
//! Fenster keinen Platz hat, steht in einer Liste hinter dem letzten Register.

use super::*;

/// Kontext-Register mit Name und Infotext, in der Reihenfolge der Zeile
const CONTEXT: [(usize, &str, &str); 9] = [
    (PT_TAB, "Format", "Aussehen der ausgewählten Punkte: Astfarbe, Markierung, Form und Symbole"),
    (LN_TAB, "Linienformat", "Aussehen der ausgewählten Beziehung: Form, Farbe, Pfeile, Vorder- und Hintergrund"),
    (TD_TAB, "Tabellenentwurf", "Formatvorlagen, Schattierung und Rahmen der Tabelle"),
    (TL_TAB, "Tabellenlayout", "Zeilen, Spalten, Größe, Ausrichtung und Daten der Tabelle"),
    (PP_TAB, "Papierformat", "Papiergröße, Ränder, Seitenfarbe und Hilfslinien"),
    (GR_TAB, "Raster", "Aussehen des Rasters und Ausrichten daran"),
    (GA_TAB, "Gantt", "Werkzeuge der Gantt-Ansicht: Aufgaben, Zeitskala, Balken, Soll-Ist-Vergleich und Export"),
    (TB_TAB, "Schriftkopf", "Werkzeuge für den Schriftkopf: Vorlage, Lage und Felder"),
    (IM_TAB, "Bildformat", "Bild des ausgewählten Punkts bearbeiten: Korrekturen, Farbe, Vorlagen, Lage und Größe"),
];

/// Abstand zwischen zwei Registern und vor den Kontext-Registern
const GAP: f32 = 2.0;
const CONTEXT_GAP: f32 = 6.0;
/// Breite des Suchfelds, wenn genug Platz ist, und mindestens
const SEARCH_W: f32 = 210.0;
const SEARCH_MIN: f32 = 130.0;
/// Breite der Schaltfläche, die die übrigen Register zeigt
const MORE_TABS_W: f32 = 28.0;

struct Tab {
    id: usize,
    name: &'static str,
    /// nur Kontext-Register erklären sich
    tip: Option<&'static str>,
    text_w: f32,
}

impl Tab {
    fn width(&self) -> f32 {
        self.text_w + 22.0 + GAP
    }
}

fn font(active: bool) -> FontId {
    FontId::new(13.5, if active { draw::ui_bold() } else { FontFamily::Proportional })
}

/// Die Register, die gerade gelten, mit ihrer Breite.
fn tabs(app: &Mindfrei, ui: &Ui, k: &Tok) -> Vec<Tab> {
    let shown = |id: usize| match id {
        PT_TAB => app.pt_tab_shown(),
        LN_TAB => app.line_tab_shown(),
        TD_TAB | TL_TAB => app.table_tabs_shown(),
        PP_TAB => app.page_tools,
        GR_TAB => app.grid_tab_shown(),
        GA_TAB => app.view == View::Gantt,
        TB_TAB => app.tb_tab_shown(),
        _ => app.im_tab_shown(),
    };
    let fixed = TAB_ORDER.iter().map(|&i| (i, TABS[i], None));
    let context = CONTEXT.iter().filter(|c| shown(c.0)).map(|&(i, n, t)| (i, n, Some(t)));
    fixed
        .chain(context)
        .map(|(id, name, tip)| {
            let name = crate::i18n::trc("Register", name);
            let text_w = ui.painter().layout_no_wrap(name.to_string(), font(app.ribbon_tab == id), k.text).size().x;
            Tab { id, name, tip, text_w }
        })
        .collect()
}

/// Welche Register in `avail` passen: von links, das aktive ist immer dabei.
pub(super) fn fitting(widths: &[f32], active: usize, avail: f32) -> Vec<usize> {
    if widths.iter().sum::<f32>() <= avail {
        return (0..widths.len()).collect();
    }
    let avail = avail - MORE_TABS_W;
    let keep = widths.get(active).copied().unwrap_or(0.0);
    let mut used = 0.0;
    let mut out = Vec::new();
    for (i, w) in widths.iter().enumerate() {
        // solange das aktive noch kommt, bleibt sein Platz frei
        let hold = if i < active { keep } else { 0.0 };
        if used + w + hold > avail {
            break;
        }
        used += w;
        out.push(i);
    }
    if active < widths.len() && !out.contains(&active) {
        out.push(active);
    }
    out
}

/// Klick auf ein Register: öffnen; ist es schon offen, blendet der Klick das Menüband aus.
fn pick(app: &mut Mindfrei, id: usize) {
    let open = app.ribbon_tab == id && !app.ribbon_collapsed;
    match id {
        TB_TAB if !open => app.open_title_block(None),
        PP_TAB if !open => app.open_page_tools(),
        GR_TAB if !open => app.open_grid_tools(),
        _ => {
            app.ribbon_tab = id;
            app.ribbon_collapsed = open;
        }
    }
}

pub(super) fn tab_row(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> (Vec<(usize, Rect)>, Option<Rect>) {
    let mut tab_rects = Vec::new();
    let mut file_rect = None;
    let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), TAB_ROW));
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.add_space(4.0);
            file_rect = Some(file_menu(app, ui, k));

            let found = found_text(app);
            let found_w = ui.painter().layout_no_wrap(found.clone(), FontId::proportional(12.0), k.dim).size().x;
            let all = tabs(app, ui, k);
            let mut widths: Vec<f32> = all.iter().map(Tab::width).collect();
            if let Some(w) = widths.get_mut(TABS.len()) {
                *w += CONTEXT_GAP;
            }
            let active = all.iter().position(|t| t.id == app.ribbon_tab).unwrap_or(usize::MAX);
            let shown = fitting(&widths, active, ui.available_width() - SEARCH_MIN - found_w - 12.0);
            for (i, t) in shown.iter().filter_map(|&i| Some((i, all.get(i)?))) {
                if i == TABS.len() {
                    ui.add_space(CONTEXT_GAP);
                }
                tab_rects.push((t.id, tab_button(app, ui, k, t)));
            }
            if shown.len() < all.len() {
                more_tabs(app, ui, k, all.iter().enumerate().filter(|(i, _)| !shown.contains(i)).map(|(_, t)| t));
            }
            if let Some(t) = turned(app, ui, row).and_then(|by| all.get(active.checked_add_signed(by)?)) {
                pick(app, t.id);
                ui.ctx().request_repaint();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(found).size(12.0).color(k.dim));
                ui.add_space(if found_w > 0.0 { 6.0 } else { 0.0 });
                search(app, ui);
            });
        });
    });
    ui.advance_cursor_after_rect(row);
    (tab_rects, file_rect)
}

/// Mausrad über dem offenen Menüband blättert wie in Word für Windows durch die Register; auf dem Mac
/// tut Word das nicht.
fn turned(app: &Mindfrei, ui: &Ui, row: Rect) -> Option<isize> {
    if cfg!(target_os = "macos") || app.ribbon_collapsed || app.dragging() || app.modal_open() || egui::Popup::is_any_open(ui.ctx()) {
        return None;
    }
    let over = Rect::from_min_max(row.min, pos2(row.right(), row.bottom() + CARD_GAP + CARD));
    let at = ui.input(|i| i.pointer.hover_pos()).filter(|&p| over.contains(p))?;
    if dialog::layer_at(ui.ctx(), at).is_some_and(|l| l != ui.layer_id()) {
        return None;
    }
    // nur ein Rad mit Rasten; auf dem Tastfeld wäre ein Wisch durch alle Register zu viel
    let turn = ui.input(|i| {
        let wheel = |e: &egui::Event| match e {
            egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, modifiers, .. } if modifiers.is_none() => delta.y,
            _ => 0.0,
        };
        i.events.iter().map(wheel).sum::<f32>()
    });
    (turn != 0.0).then_some(if turn > 0.0 { -1 } else { 1 })
}

/// Ein Register; Kontext-Register sehen aus wie die festen, wie in Word ohne eigene Farbe.
fn tab_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, t: &Tab) -> Rect {
    let active = app.ribbon_tab == t.id;
    let (r, resp) = ui.allocate_exact_size(vec2(t.text_w + 22.0, 30.0), Sense::click());
    paint_fill(ui, r.shrink2(vec2(2.0, 4.0)), 5.0, &resp, k, false, !active);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, t.name, font(active), if active { k.text } else { k.dim });
    if active && !app.ribbon_collapsed {
        let (mut x, mut w) = (r.center().x, t.text_w);
        if t.tip.is_none() {
            // Unterstrich gleitet zum neuen Register (wie in Office)
            x = motion::value(ui.ctx(), egui::Id::unique("pj_tab_ul_x"), x, motion::SHORT);
            w = motion::value(ui.ctx(), egui::Id::unique("pj_tab_ul_w"), w, motion::SHORT);
        }
        ui.painter().rect_filled(Rect::from_center_size(pos2(x, r.bottom() - 3.0), vec2(w, 2.0)), 1.0, k.text);
    }
    let resp = match t.tip {
        Some(tip) => resp.tip(crate::i18n::tr(tip)),
        None => resp,
    };
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_role(egui::accesskit::Role::Tab);
        n.set_label(t.name);
        n.set_selected(active);
    });
    // Doppelklick schaltet das Menüband um, gemessen am Stand vor dem ersten der beiden Klicks
    let before = egui::Id::unique("pj_tab_collapsed_before");
    if resp.double_clicked() {
        app.ribbon_collapsed = !ui.data(|d| d.get_temp(before)).unwrap_or(app.ribbon_collapsed);
    } else if resp.clicked() {
        ui.data_mut(|d| d.insert_temp(before, app.ribbon_collapsed));
        pick(app, t.id);
    }
    r
}

/// Die Register, die nicht in die Zeile passen.
fn more_tabs<'a>(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, hidden: impl Iterator<Item = &'a Tab>) {
    let (r, resp) = ui.allocate_exact_size(vec2(MORE_TABS_W - GAP, 26.0), Sense::click());
    paint_fill(ui, r, 5.0, &resp, k, false, true);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(16.0, 16.0)), Icon::Next, k.dim, k.accent);
    let resp = resp.tip_icon(crate::i18n::tr("Weitere Register"));
    syslook::popup(&resp).show(|ui| {
        for t in hidden {
            if ui.button(t.name).clicked() {
                pick(app, t.id);
                ui.close();
            }
        }
    });
}

/// Zahl der Treffer neben dem Suchfeld
fn found_text(app: &Mindfrei) -> String {
    match app.review.found.len() {
        0 if app.search.is_empty() => String::new(),
        0 => crate::i18n::tr("keine Treffer").into(),
        1 => crate::i18n::tr("1 Treffer").into(),
        n => crate::i18n::trf("{} Treffer", &[&n]),
    }
}

fn search(app: &mut Mindfrei, ui: &mut Ui) {
    let r = ui.add(egui::TextEdit::singleline(&mut app.search).hint_text(keys("Suchen (⌘F)")).desired_width(SEARCH_W).margin(vec2(8.0, 4.0)));
    if app.focus_search {
        super::super::dialog::focus_all(ui.ctx(), &r);
        app.focus_search = false;
    }
    if r.changed() {
        if app.search.is_empty() {
            app.review.results_closed = false;
        }
        app.run_search();
    }
    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        app.next_hit();
        r.request_focus();
    }
}

fn file_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> Rect {
    let font = FontId::proportional(13.5);
    let tw = ui.painter().layout_no_wrap(crate::i18n::tr("Datei").into(), font.clone(), k.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 24.0, 28.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r.shrink2(vec2(2.0, 2.0)), 5.0, k.hover);
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::tr("Datei"), font, k.dim);
    if resp.tip(crate::i18n::tr("Neu, Öffnen, Speichern, Exportieren")).clicked() {
        app.commit_edit();
        app.backstage = Some(super::super::backstage::Page::Home);
    }
    ui.add_space(6.0);
    r
}

#[cfg(test)]
mod tests {
    use super::fitting;

    #[test]
    fn the_active_tab_always_stays_in_the_row() {
        let w = [50.0; 6];
        assert_eq!(fitting(&w, 0, 300.0), [0, 1, 2, 3, 4, 5]);
        // eines zu wenig Platz: dazu kommt die Schaltfläche für die übrigen
        assert_eq!(fitting(&w, 0, 299.0), [0, 1, 2, 3, 4]);
        assert_eq!(fitting(&w, 5, 299.0), [0, 1, 2, 3, 5]);
        assert_eq!(fitting(&w, usize::MAX, 180.0), [0, 1, 2]);
        assert_eq!(fitting(&w, 3, 10.0), [3]);
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod wheel_tests {
    use super::*;

    #[test]
    fn the_wheel_turns_the_tabs() {
        let mut p = crate::app::surfaces::start(|_| {});
        p.app.ribbon_tab = 0;
        p.frames(vec![], 3);
        let wheel = |y: f32| egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, y), phase: egui::TouchPhase::Move, modifiers: Modifiers::NONE, source: egui::MouseWheelSource::Unknown };
        let mut turn = |at: Pos2, y: f32| {
            p.frames(vec![egui::Event::PointerMoved(at)], 2);
            p.frames(vec![wheel(y)], 3);
            p.app.ribbon_tab
        };
        let over = pos2(400.0, 100.0);
        assert_eq!((turn(over, -1.0), turn(over, -1.0), turn(over, 1.0), turn(over, 1.0), turn(over, 1.0)), (1, 2, 1, 0, 0));
        // über der Map rollt nur die Map
        assert_eq!(turn(pos2(700.0, 600.0), -1.0), 0);
    }
}

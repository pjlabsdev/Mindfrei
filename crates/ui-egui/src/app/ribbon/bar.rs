//! Menüband zeigen: Registerzeile, Überlauf und Datei-Knopf.

use super::*;

// ---------- Menüband ----------

pub fn show(app: &mut Mindfrei, root: &mut Ui) {
    keytips::clear_rects(root.ctx());
    quick::clear_notes(root.ctx());
    let k = Tok::of(app.theme());
    // Wie in Word: Titelleiste, Register und ein Rand rundum ums Menüband in einer Farbe;
    // unter der Karte bleibt derselbe Streifen wie links und rechts (RIM).
    let h = if app.ribbon_collapsed { TAB_ROW + 4.0 } else { 2.0 + TAB_ROW + CARD_GAP + CARD + RIM };
    let panel = egui::Panel::top("ribbon")
        .exact_size(h)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: RIM as i8, right: RIM as i8, top: 2, bottom: 0 }))
        .show(root, |ui| {
            let top = ui.cursor().min.y;
            let (tab_rects, file_rect) = tab_row(app, ui, &k);
            let ctx = ui.ctx().clone();
            if app.ribbon_collapsed {
                keytips::paint(app, &ctx, &tab_rects, file_rect);
                return;
            }
            let card = Rect::from_min_size(pos2(ui.max_rect().left(), top + TAB_ROW + CARD_GAP), vec2(ui.max_rect().width(), CARD));
            ui.painter().rect_filled(card, 10.0, k.card);
            ui.painter().rect_stroke(card, 10.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
            let inner = card.shrink2(vec2(10.0, 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                // Kein Querscrollen: was nicht ins Fenster passt, kommt hinter „Weitere“.
                if (app.ribbon_tab == TB_TAB && !app.tb_tab_shown()) || (app.ribbon_tab == PT_TAB && !app.pt_tab_shown()) || (matches!(app.ribbon_tab, TD_TAB | TL_TAB) && !app.table_tabs_shown()) || (app.ribbon_tab == PP_TAB && !app.page_tools) {
                    // gewählte Beziehung statt eines Punkts: weiter bei ihrem Aussehen
                    app.ribbon_tab = if app.ribbon_tab == PT_TAB && app.line_tab_shown() { LN_TAB } else { 2 };
                }
                if app.ribbon_tab == LN_TAB && !app.line_tab_shown() {
                    app.ribbon_tab = if app.pt_tab_shown() { PT_TAB } else { 2 };
                }
                if app.ribbon_tab == IM_TAB && !app.im_tab_shown() {
                    // Punkt ohne Bild gewählt (oder Bild entfernt): weiter beim Aussehen des Punkts
                    app.ribbon_tab = if app.pt_tab_shown() { PT_TAB } else { 2 };
                }
                let tab = app.ribbon_tab;
                let key = egui::Id::unique(("pj_ribbon_widths", tab));
                let widths: Vec<f32> = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
                let cut = overflow_cut(&widths, inner.width());
                let (_, mut measured) = with_flow(&widths, 0, cut, || {
                    ui.horizontal(|ui| draw_tab(app, ui, &k, tab));
                });
                if cut < widths.len() {
                    measured.resize(widths.len(), 0.0);
                    measured[cut..].copy_from_slice(&widths[cut..]);
                    let more = ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(inner.right() - MORE_W, inner.top()), inner.max)), |ui| {
                        big(ui, &k, Icon::Next, "Weitere", "Weitere Gruppen dieses Registers (Fenster zu schmal)", false, true)
                    });
                    let max_w = (ui.ctx().content_rect().width() - 40.0).max(300.0);
                    crate::app::syslook::popup(&more.inner).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                        // die übrigen Gruppen in Zeilen, so breit wie das Fenster
                        let mut start = cut;
                        while start < widths.len() {
                            let mut end = start + 1;
                            let mut used = measured[start];
                            while end < widths.len() && used + measured[end] <= max_w {
                                used += measured[end];
                                end += 1;
                            }
                            let (_, got) = with_flow(&measured, start, end, || {
                                ui.horizontal(|ui| draw_tab(app, ui, &k, tab));
                            });
                            let e = end.min(got.len());
                            if start < e {
                                measured[start..e].copy_from_slice(&got[start..e]);
                            }
                            start = end;
                        }
                    });
                }
                if measured != widths {
                    ui.ctx().data_mut(|d| d.insert_temp(key, measured));
                    ui.ctx().request_repaint();
                }
            });
            keytips::paint(app, &ctx, &tab_rects, file_rect);
        });
    quick::ribbon_context_menu(app, root.ctx(), panel.response.rect);
}

/// Breite der Schaltfläche „Weitere“ am rechten Rand.
pub const MORE_W: f32 = 66.0;

/// Wie viele Gruppen in die Zeile passen; der Rest kommt hinter „Weitere“.
pub fn overflow_cut(widths: &[f32], avail: f32) -> usize {
    let total: f32 = widths.iter().sum();
    if total <= avail {
        return widths.len();
    }
    let mut x = 0.0;
    for (i, w) in widths.iter().enumerate() {
        if x + w > avail - MORE_W {
            return i.max(1);
        }
        x += w;
    }
    widths.len()
}

pub(super) fn draw_tab(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, tab: usize) {
    match tab {
        0 => tab_start(app, ui, k),
        1 => tab_insert(app, ui, k),
        2 => tab_style(app, ui, k),
        3 => tab_design(app, ui, k),
        4 => tab_review(app, ui, k),
        5 => tab_view(app, ui, k),
        6 => tab_slides(app, ui, k),
        7 => tab_help(app, ui, k),
        PT_TAB => tab_format(app, ui, k),
        IM_TAB => tab_picture(app, ui, k),
        TD_TAB => crate::app::table_ui::tab_table_design(app, ui, k),
        TL_TAB => crate::app::table_ui::tab_table_layout(app, ui, k),
        PP_TAB => tab_page(app, ui, k),
        LN_TAB => tab_line(app, ui, k),
        _ => tab_title_block(app, ui, k),
    }
}

/// Breite jeder Gruppe eines Registers, wie im letzten Bild gemessen (für Tests).
#[cfg(test)]
pub fn group_widths(ctx: &egui::Context, tab: usize) -> Vec<f32> {
    ctx.data(|d| d.get_temp(egui::Id::unique(("pj_ribbon_widths", tab)))).unwrap_or_default()
}

pub(super) fn tab_row(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> (Vec<(usize, Rect)>, Option<Rect>) {
    let mut tab_rects = Vec::new();
    let mut file_rect = None;
    let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), TAB_ROW));
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(4.0);
            file_rect = Some(file_menu(app, ui, k));

            for (i, name) in TABS.iter().enumerate() {
                let name = &crate::i18n::trc("Register", name);
                let active = app.ribbon_tab == i;
                let font = FontId::new(13.5, if active { draw::ui_bold() } else { FontFamily::Proportional });
                let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.text).size().x;
                let (r, resp) = ui.allocate_exact_size(vec2(tw + 22.0, 30.0), Sense::click());
                tab_rects.push((i, r));
                paint_fill(ui, r.shrink2(vec2(2.0, 4.0)), 5.0, &resp, k, false, !active);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, *name, font, if active { k.text } else { k.dim });
                if active && !app.ribbon_collapsed {
                    // Unterstrich gleitet zum neuen Register (wie in Office)
                    let ctx = ui.ctx().clone();
                    let x = ctx.animate_value_with_time(egui::Id::unique("pj_tab_ul_x"), r.center().x, 0.16);
                    let w = ctx.animate_value_with_time(egui::Id::unique("pj_tab_ul_w"), tw, 0.16);
                    let ul = Rect::from_center_size(pos2(x, r.bottom() - 3.0), vec2(w, 2.0));
                    ui.painter().rect_filled(ul, 1.0, k.text);
                }
                if resp.double_clicked() {
                    app.ribbon_collapsed = !app.ribbon_collapsed;
                } else if resp.clicked() {
                    if active && !app.ribbon_collapsed {
                        app.ribbon_collapsed = true;
                    } else {
                        app.ribbon_tab = i;
                        app.ribbon_collapsed = false;
                    }
                }
            }

            // Kontext-Register hinter den festen Registern, wie in Word ohne eigene Farbe
            ui.add_space(6.0);
            if app.pt_tab_shown() {
                let resp = context_tab(app, ui, k, PT_TAB, "Punktformat", &mut tab_rects);
                if resp.tip(crate::i18n::tr("Aussehen der ausgewählten Punkte: Astfarbe, Markierung, Form und Symbole")).clicked() {
                    // wie die übrigen Register: zweiter Klick blendet das Menüband aus
                    toggle_tab(app, PT_TAB);
                }
            }
            if app.line_tab_shown() {
                let resp = context_tab(app, ui, k, LN_TAB, "Linienformat", &mut tab_rects);
                if resp.tip(crate::i18n::tr("Aussehen der ausgewählten Beziehung: Form, Farbe, Pfeile, Vorder- und Hintergrund")).clicked() {
                    toggle_tab(app, LN_TAB);
                }
            }
            if app.table_tabs_shown() {
                for (tab, name, tip) in [(TD_TAB, "Tabellenentwurf", "Formatvorlagen, Schattierung und Rahmen der Tabelle"), (TL_TAB, "Tabellenlayout", "Zeilen, Spalten, Größe, Ausrichtung und Daten der Tabelle")] {
                    let resp = context_tab(app, ui, k, tab, name, &mut tab_rects);
                    if resp.tip(crate::i18n::tr(tip)).clicked() {
                        app.ribbon_collapsed = app.ribbon_tab == tab && !app.ribbon_collapsed;
                        app.ribbon_tab = tab;
                    }
                }
            }
            if app.page_tools {
                let resp = context_tab(app, ui, k, PP_TAB, "Papierformat", &mut tab_rects);
                if resp.tip(crate::i18n::tr("Papiergröße, Ränder, Papierfarbe, Hilfslinien und Raster")).clicked() {
                    if app.ribbon_tab == PP_TAB && !app.ribbon_collapsed {
                        app.ribbon_collapsed = true;
                    } else {
                        app.open_page_tools();
                    }
                }
            }
            if app.tb_tab_shown() {
                let resp = context_tab(app, ui, k, TB_TAB, "Schriftkopf", &mut tab_rects);
                if resp.tip(crate::i18n::tr("Werkzeuge für den Schriftkopf: Vorlage, Lage und Felder")).clicked() {
                    app.open_title_block(None);
                }
            }
            if app.im_tab_shown() {
                let resp = context_tab(app, ui, k, IM_TAB, "Bildformat", &mut tab_rects);
                if resp.tip(crate::i18n::tr("Bild des ausgewählten Punkts bearbeiten: Korrekturen, Farbe, Vorlagen, Lage und Größe")).clicked() {
                    toggle_tab(app, IM_TAB);
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                let label = match app.review.found.len() {
                    0 if app.search.is_empty() => String::new(),
                    0 => crate::i18n::tr("keine Treffer").into(),
                    1 => crate::i18n::tr("1 Treffer").into(),
                    n => crate::i18n::trf("{} Treffer", &[&n]),
                };
                ui.label(RichText::new(label).size(12.0).color(k.dim));
                let r = ui.add(
                    egui::TextEdit::singleline(&mut app.search)
                        .hint_text(keys("Suchen (⌘F)"))
                        .desired_width(210.0)
                        .margin(vec2(8.0, 4.0)),
                );
                if app.focus_search {
                    r.request_focus();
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
            });
        });
    });
    ui.advance_cursor_after_rect(row);
    (tab_rects, file_rect)
}

pub(super) fn file_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> Rect {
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

/// Kontext-Register öffnen; ist es schon offen, blendet der Klick das Menüband aus.
fn toggle_tab(app: &mut Mindfrei, tab: usize) {
    if app.ribbon_tab == tab && !app.ribbon_collapsed {
        app.ribbon_collapsed = true;
    } else {
        app.ribbon_tab = tab;
        app.ribbon_collapsed = false;
    }
}

/// Ein Kontext-Register (Punktformat, Papierformat, Schriftkopf, Bildformat): sieht aus wie die festen Register.
fn context_tab(app: &Mindfrei, ui: &mut Ui, k: &Tok, tab: usize, name: &str, tab_rects: &mut Vec<(usize, Rect)>) -> egui::Response {
    let name = crate::i18n::trc("Register", name);
    let active = app.ribbon_tab == tab;
    let font = FontId::new(13.5, if active { draw::ui_bold() } else { FontFamily::Proportional });
    let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.text).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 22.0, 30.0), Sense::click());
    tab_rects.push((tab, r));
    paint_fill(ui, r.shrink2(vec2(2.0, 4.0)), 5.0, &resp, k, false, !active);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, name, font, if active { k.text } else { k.dim });
    if active && !app.ribbon_collapsed {
        ui.painter().rect_filled(Rect::from_center_size(pos2(r.center().x, r.bottom() - 3.0), vec2(tw, 2.0)), 1.0, k.text);
    }
    resp
}

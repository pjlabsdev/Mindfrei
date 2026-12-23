//! Menüband zeigen: Karte mit den Gruppen des Registers, Überlauf hinter „Weitere“.

use super::*;

// ---------- Menüband ----------

pub fn show(app: &mut Mindfrei, root: &mut Ui) {
    keytips::clear_rects(root.ctx());
    quick::clear_notes(root.ctx());
    let k = Tok::of(app.theme());
    // Wie in Word: Titelleiste, Register und ein Rand rundum ums Menüband in einer Farbe;
    // unter der Karte bleibt derselbe Streifen wie links und rechts (RIM).
    let (low, full) = (TAB_ROW + 4.0, 2.0 + TAB_ROW + CARD_GAP + CARD + RIM);
    // auf- und zuklappen: die Karte schiebt sich unter die Registerzeile
    let h = motion::value(root.ctx(), egui::Id::unique("pj_ribbon_h"), if app.ribbon_collapsed { low } else { full }, motion::SHORT);
    let panel = egui::Panel::top("ribbon")
        .exact_size(h)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: RIM as i8, right: RIM as i8, top: 2, bottom: 0 }))
        .show(root, |ui| {
            let top = ui.cursor().min.y;
            let (tab_rects, file_rect) = tab_row(app, ui, &k);
            let ctx = ui.ctx().clone();
            if app.ribbon_collapsed && h <= low + 0.5 {
                keytips::paint(app, &ctx, &tab_rects, file_rect);
                return;
            }
            if h < full {
                let below = Rect::everything_below(top + TAB_ROW).intersect(Rect::everything_above(top - 2.0 + h));
                ui.set_clip_rect(ui.clip_rect().intersect(below));
            }
            let card = Rect::from_min_size(pos2(ui.max_rect().left(), top + TAB_ROW + CARD_GAP + h - full), vec2(ui.max_rect().width(), CARD));
            ui.painter().rect_filled(card, 10.0, k.card);
            ui.painter().rect_stroke(card, 10.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
            let inner = card.shrink2(vec2(10.0, 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                // Kein Querscrollen: was nicht ins Fenster passt, kommt hinter „Weitere“.
                if (app.ribbon_tab == TB_TAB && !app.tb_tab_shown()) || (app.ribbon_tab == PT_TAB && !app.pt_tab_shown()) || (matches!(app.ribbon_tab, TD_TAB | TL_TAB) && !app.table_tabs_shown()) || (app.ribbon_tab == PP_TAB && !app.page_tools) {
                    // gewählte Beziehung statt eines Punkts: weiter bei ihrem Aussehen
                    app.ribbon_tab = if app.ribbon_tab == PT_TAB && app.line_tab_shown() { LN_TAB } else { 2 };
                }
                if app.ribbon_tab == GR_TAB && !app.grid_tools {
                    app.ribbon_tab = VIEW_TAB;
                }
                if app.ribbon_tab == LN_TAB && !app.line_tab_shown() {
                    app.ribbon_tab = if app.pt_tab_shown() { PT_TAB } else { 2 };
                }
                if app.ribbon_tab == IM_TAB && !app.im_tab_shown() {
                    // Punkt ohne Bild gewählt (oder Bild entfernt): weiter beim Aussehen des Punkts
                    app.ribbon_tab = if app.pt_tab_shown() { PT_TAB } else { 2 };
                }
                let tab = app.ribbon_tab;
                // Inhalt des neuen Registers kommt weich herein
                let shown = motion::since(ui.ctx(), egui::Id::unique("pj_ribbon_tab"), &tab, motion::SHORT);
                if shown < 1.0 {
                    ui.multiply_opacity(shown);
                }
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
                    let mut menu = MoreMenu::begin(ui.ctx(), tab, &more.inner);
                    let close = menu.close_behavior();
                    crate::app::syslook::popup(&more.inner).open_bool(&mut menu.open).close_behavior(close).show(|ui| {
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
                                ui.horizontal_top(|ui| {
                                    // die Gruppennamen sind nur gemalt und brauchen ihren Platz im Rahmen
                                    ui.set_min_height(CARD - 12.0);
                                    draw_tab(app, ui, &k, tab)
                                });
                            });
                            let e = end.min(got.len());
                            if start < e {
                                measured[start..e].copy_from_slice(&got[start..e]);
                            }
                            start = end;
                        }
                    });
                    menu.end(ui.ctx());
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

/// Zustand des Menüs „Weitere“. egui merkt sich nur ein offenes Menü: Klappt eine Schaltfläche darin
/// ihr eigenes auf, gälte dieses hier als geschlossen, und mit ihm verschwände auch das neue.
struct MoreMenu {
    id: egui::Id,
    tab: usize,
    open: bool,
    /// Eine Schaltfläche des Menüs hat gerade ihr eigenes Menü offen
    nested: bool,
}

impl MoreMenu {
    fn begin(ctx: &egui::Context, tab: usize, button: &egui::Response) -> Self {
        let id = egui::Id::unique("pj_ribbon_more");
        let pass = ctx.cumulative_pass_nr();
        // offen ist es nur, wenn es im vorigen Bild gezeigt wurde (anderes Register, breiteres Fenster)
        // und Esc seither nicht alle Menüs geschlossen hat (`Popup::close_all`)
        let shown = ctx.data(|d| d.get_temp::<(usize, u64)>(id)).is_some_and(|(t, p)| t == tab && p + 1 >= pass);
        let was = shown && egui::Popup::is_any_open(ctx);
        let open = was != button.clicked();
        let nested = was && open && egui::Popup::is_any_open(ctx) && !egui::Popup::is_id_open(ctx, id);
        if open && !nested {
            egui::Popup::open_id(ctx, id);
        }
        Self { id, tab, open, nested }
    }

    /// Klicks in das Menü einer Schaltfläche liegen neben diesem hier und schließen es nicht.
    fn close_behavior(&self) -> egui::PopupCloseBehavior {
        if self.nested { egui::PopupCloseBehavior::IgnoreClicks } else { egui::PopupCloseBehavior::CloseOnClickOutside }
    }

    fn end(self, ctx: &egui::Context) {
        // ist im inneren Menü gewählt oder daneben geklickt, gehen beide zu
        if self.open && (!self.nested || egui::Popup::is_any_open(ctx)) {
            let pass = ctx.cumulative_pass_nr();
            ctx.data_mut(|d| d.insert_temp(self.id, (self.tab, pass)));
        } else {
            ctx.data_mut(|d| d.remove::<(usize, u64)>(self.id));
            egui::Popup::close_id(ctx, self.id);
        }
    }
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
        GR_TAB => tab_grid(app, ui, k),
        _ => tab_title_block(app, ui, k),
    }
}

/// Breite jeder Gruppe eines Registers, wie im letzten Bild gemessen (für Tests).
#[cfg(test)]
pub fn group_widths(ctx: &egui::Context, tab: usize) -> Vec<f32> {
    ctx.data(|d| d.get_temp(egui::Id::unique(("pj_ribbon_widths", tab)))).unwrap_or_default()
}

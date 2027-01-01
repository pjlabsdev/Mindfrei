//! Menü „⋯“ und Kontextmenüs von Symbolleiste und Menüband.

use super::*;

/// Was ein Menüeintrag tut
#[derive(Clone)]
enum Act {
    /// Befehl in die Leiste aufnehmen oder herausnehmen
    Toggle(String),
    /// Eintrag an dieser Stelle entfernen (auch Trennzeichen)
    RemoveAt(usize),
    Customize,
    Below(bool),
    Labels(bool),
    Hidden(bool),
    Collapse(bool),
    /// Design auf einen Platz vorne im Menüband (`None`: kein Favorit mehr)
    Favorite(mindfrei_core::design_groups::Favorite, Option<usize>),
}

enum Row {
    Sep,
    /// Text (übersetzt), Häkchen, wählbar, Wirkung (`None` nur ohne „wählbar“)
    Entry(String, bool, Option<Act>),
}

fn entry(text: &str, act: Act) -> Row {
    Row::Entry(crate::i18n::tr(text).into(), false, Some(act))
}

/// Menü „Symbolleiste für den Schnellzugriff anpassen“: Häkchen vor den Befehlen, die schon
/// in der Leiste stehen, darunter „Weitere Befehle …“ und die Lage.
pub fn customize_menu(app: &mut Mindfrei, ui: &mut Ui) {
    let k = Tok::palette(ui.visuals().dark_mode);
    syslook::menu_head(ui, crate::i18n::tr("Symbolleiste für den Schnellzugriff anpassen"));
    let mut rows: Vec<Row> = MENU.iter().map(|id| Row::Entry(name_of(id), app.quick.has(id), Some(Act::Toggle(id.to_string())))).collect();
    rows.push(Row::Sep);
    rows.push(entry("Weitere Befehle …", Act::Customize));
    rows.extend(place_rows(&app.quick));
    menu(app, ui, &k, rows);
}

/// Lage, Beschriftung und Ausblenden: in allen drei Menüs gleich.
fn place_rows(q: &QuickAccess) -> Vec<Row> {
    if q.hidden {
        return vec![entry("Symbolleiste für den Schnellzugriff anzeigen", Act::Hidden(false))];
    }
    let mut v = vec![entry(if q.below { "Über dem Menüband anzeigen" } else { "Unter dem Menüband anzeigen" }, Act::Below(!q.below))];
    if q.below {
        v.push(entry(if q.labels { "Befehlsbezeichnungen ausblenden" } else { "Befehlsbezeichnungen anzeigen" }, Act::Labels(!q.labels)));
    }
    v.push(entry("Symbolleiste für den Schnellzugriff ausblenden", Act::Hidden(true)));
    v
}

/// Gemeinsamer Schluss der Kontextmenüs
fn common_rows(app: &Mindfrei) -> Vec<Row> {
    let mut v = vec![entry("Symbolleiste für den Schnellzugriff anpassen …", Act::Customize)];
    v.extend(place_rows(&app.quick));
    v.push(Row::Sep);
    v.push(Row::Entry(crate::i18n::tr("Menüband reduzieren").into(), app.ribbon_collapsed, Some(Act::Collapse(!app.ribbon_collapsed))));
    v
}

/// Rechtsklick auf einen Eintrag der Symbolleiste.
pub(super) fn item_menu(app: &mut Mindfrei, ui: &mut Ui, index: usize) {
    let k = Tok::palette(ui.visuals().dark_mode);
    let mut rows = vec![entry("Aus Symbolleiste für den Schnellzugriff entfernen", Act::RemoveAt(index))];
    rows.extend(common_rows(app));
    menu(app, ui, &k, rows);
}

/// Karte eines eigenen Designs im Menüband, wie sie sich beim Rechtsklick meldet
pub(super) const OWN_CARD: &str = "ownDesign.";

/// Rechtsklick auf eine Designkarte: an welcher Stelle sie vorne im Menüband steht.
fn favorite_rows(cmd: Option<&str>) -> Vec<Row> {
    use mindfrei_core::design_groups::Favorite;
    let Some(f) = cmd.and_then(|c| c.strip_prefix("design.").map(|n| (n, false)).or_else(|| c.strip_prefix(OWN_CARD).map(|n| (n, true)))).map(|(n, own)| Favorite { name: n.into(), own }) else { return Vec::new() };
    let at = mindfrei_core::design_groups::load().place_of(&f);
    let mut rows: Vec<Row> = ["Im Menüband an 1. Stelle zeigen", "Im Menüband an 2. Stelle zeigen", "Im Menüband an 3. Stelle zeigen"]
        .into_iter()
        .enumerate()
        .map(|(i, t)| Row::Entry(crate::i18n::tr(t).into(), at == Some(i), Some(Act::Favorite(f.clone(), Some(i)))))
        .collect();
    if at.is_some() {
        rows.push(entry("Aus den Favoriten entfernen", Act::Favorite(f.clone(), None)));
    }
    rows.push(Row::Sep);
    rows
}

/// Zeichnet die Einträge wie ein Office-Menü (Spalte für Häkchen, ganze Zeile hebt sich hervor)
/// und führt den gewählten aus.
fn menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, rows: Vec<Row>) {
    const LEAD: f32 = 30.0;
    let font = FontId::proportional(13.0);
    let w = rows.iter().filter_map(|r| match r {
        Row::Entry(t, ..) => Some(ui.painter().layout_no_wrap(t.clone(), font.clone(), k.text).size().x),
        Row::Sep => None,
    });
    let w = w.fold(ui.min_rect().width(), |a, b| a.max(b + LEAD + 16.0));
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.set_width(w);
    let mut chosen = None;
    for r in rows {
        let Row::Entry(text, checked, act) = r else {
            let (r, _) = ui.allocate_exact_size(vec2(w, 9.0), Sense::hover());
            ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, k.separator));
            continue;
        };
        let enabled = act.is_some();
        let (r, resp) = ui.allocate_exact_size(vec2(w, 27.0), if enabled { Sense::click() } else { Sense::hover() });
        if enabled && resp.hovered() {
            ui.painter().rect_filled(r, 4.0, k.hover);
        }
        if checked {
            crate::app::sheet_ui::office::check_mark(ui.painter(), pos2(r.left() + 15.0, r.center().y), k.accent);
        }
        ui.painter().text(pos2(r.left() + LEAD, r.center().y), Align2::LEFT_CENTER, text, font.clone(), if enabled { k.text } else { k.disabled });
        if resp.clicked() {
            chosen = act;
        }
    }
    let Some(act) = chosen else { return };
    ui.close();
    let q = &mut app.quick;
    match act {
        Act::Toggle(id) => q.toggle(&id),
        Act::RemoveAt(i) if i < q.items.len() => {
            q.items.remove(i);
        }
        Act::RemoveAt(_) => {}
        Act::Customize => app.run("quick.customize"),
        Act::Below(on) => q.below = on,
        Act::Labels(on) => q.labels = on,
        Act::Hidden(on) => q.hidden = on,
        Act::Collapse(on) => app.ribbon_collapsed = on,
        Act::Favorite(f, place) => {
            crate::app::ribbon::design_favorites::set(app, &f, place);
        }
    }
}

// ---------- Rechtsklick im Menüband ----------

/// Ein gezeichneter Knopf: Ebene, Fläche, Beschriftung (deutscher Schlüssel) und Symbol
type Note = (egui::LayerId, Rect, String, Icon);

fn notes_id() -> egui::Id {
    egui::Id::unique("pj_quick_notes")
}

/// Die Knöpfe des Menübands melden sich hier, damit der Rechtsklick ihren Befehl kennt.
pub fn note(ui: &Ui, label: &str, icon: Icon, rect: Rect) {
    let n: Note = (ui.layer_id(), rect, label.to_string(), icon);
    ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<Vec<Note>>(notes_id()).push(n));
}

/// Wie [`note`] für Felder, Kacheln und Pfeile, die ihren Befehl selbst kennen
pub fn named(ui: &Ui, id: &str, rect: Rect) {
    note(ui, &format!("={id}"), Icon::Command, rect);
}

pub fn clear_notes(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp::<Vec<Note>>(notes_id(), Vec::new()));
}

/// Symbole der Schaltflächen im Menüband selbst und wo sie liegen (für Tests).
#[cfg(test)]
pub fn icon_notes(ctx: &egui::Context) -> Vec<(Rect, Icon)> {
    let notes: Vec<Note> = ctx.data(|d| d.get_temp(notes_id())).unwrap_or_default();
    notes.into_iter().filter(|n| n.0.order == egui::Order::Background && !n.2.starts_with('=')).map(|n| (n.1, n.3)).collect()
}

/// Kontextmenü des Menübands wie in Word: den Knopf unter dem Zeiger zur Symbolleiste hinzufügen
/// oder entfernen, Symbolleiste anpassen und verschieben, Menüband reduzieren.
pub fn ribbon_context_menu(app: &mut Mindfrei, ctx: &egui::Context, area: Rect) {
    let id = egui::Id::unique("pj_ribbon_ctx");
    let hit = ctx.input(|i| i.pointer.secondary_clicked().then(|| i.pointer.interact_pos()).flatten()).filter(|p| area.contains(*p));
    if let Some(pos) = hit {
        let layer = ctx.layer_id_at(pos);
        // nur wenn nichts über dem Menüband liegt (Dialog, geöffnetes Menü)
        if layer.is_none_or(|l| l.order == egui::Order::Background) {
            let notes: Vec<Note> = ctx.data(|d| d.get_temp(notes_id())).unwrap_or_default();
            let cmd = notes.iter().rev().find(|n| n.0.order == egui::Order::Background && n.1.contains(pos)).and_then(|n| match n.2.strip_prefix('=') {
                Some(own) if own.starts_with(OWN_CARD) => Some(own),
                _ => command_of(app.ribbon_tab, &n.2, n.3),
            });
            ctx.data_mut(|d| d.insert_temp(id, (pos, cmd.map(String::from))));
            egui::Popup::open_id(ctx, id);
        }
    }
    let Some((pos, cmd)) = ctx.data(|d| d.get_temp::<(Pos2, Option<String>)>(id)) else { return };
    egui::Popup::new(id, ctx.clone(), pos, egui::LayerId::background()).kind(egui::PopupKind::Menu).open_memory(None).layout(egui::Layout::top_down_justified(egui::Align::Min)).show(|ui| {
        let k = Tok::palette(ui.visuals().dark_mode);
        let has = cmd.as_deref().is_some_and(|c| app.quick.has(c));
        let text = if has { "Aus Symbolleiste für den Schnellzugriff entfernen" } else { "Zu Symbolleiste für den Schnellzugriff hinzufügen" };
        let mut rows = favorite_rows(cmd.as_deref());
        // eigene Designs haben keinen Befehl für die Symbolleiste
        if !cmd.as_deref().is_some_and(|c| c.starts_with(OWN_CARD)) {
            rows.push(Row::Entry(crate::i18n::tr(text).into(), false, cmd.map(Act::Toggle)));
        }
        rows.extend(common_rows(app));
        menu(app, ui, &k, rows);
    });
}

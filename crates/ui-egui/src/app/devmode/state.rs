//! Zustand der App vor und nach einem Klick. Der Unterschied ist das, was er ausgelöst hat.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Titel der Fenster, die gerade zu sehen sind, und das Bild, in dem sie sich meldeten.
type Windows = (u64, BTreeMap<String, egui::Id>);

fn windows_key() -> egui::Id {
    egui::Id::unique("pj_fenster")
}

/// Ein Dialog meldet, dass er in diesem Bild zu sehen ist.
pub(in crate::app) fn window_shown(ctx: &egui::Context, id: egui::Id, title: &str) {
    if !devlog::on() {
        return;
    }
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let w = d.get_temp_mut_or_default::<Windows>(windows_key());
        if w.0 != frame {
            *w = (frame, BTreeMap::new());
        }
        w.1.insert(title.to_string(), id);
    });
}

fn windows(ctx: &egui::Context) -> BTreeMap<String, egui::Id> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<Windows>(windows_key())).filter(|w| frame.saturating_sub(w.0) <= 1).map(|w| w.1).unwrap_or_default()
}

/// Titel des Fensters mit dieser Ebene; `None` bei Menüs.
pub(super) fn window_title(ctx: &egui::Context, layer: egui::LayerId) -> Option<String> {
    windows(ctx).into_iter().find(|(_, id)| *id == layer.id).map(|w| w.0)
}

/// Titel des Fensters, das mit dieser Ebene alles hinter sich sperrt.
pub(super) fn barred_by(ctx: &egui::Context, layer: egui::LayerId) -> Option<String> {
    windows(ctx).into_iter().find(|(_, id)| dialog::barrier(*id) == layer.id).map(|w| w.0)
}

pub(super) fn view_name(v: View) -> &'static str {
    match v {
        View::Map => "Mindmap",
        View::Outline => "Gliederung",
        View::Gantt => "Gantt",
        View::Brainstorm => "Brainstorming",
        View::Kanban => "Kanban",
    }
}

/// Einstellungen, die sich von selbst ändern oder unten eigens stehen
const SKIP: &[&str] = &["recent", "recent_times", "last_file", "last_update_check", "recent_colors"];

pub(super) struct State {
    /// Name (deutsch) und Wert
    values: Vec<(&'static str, String)>,
    settings: BTreeMap<String, String>,
    windows: BTreeSet<String>,
}

fn yes_no(b: bool) -> String {
    tr(if b { "ja" } else { "nein" }).into()
}

/// Einstellungen als flache Liste `gantt.today = true`.
fn flatten(at: &str, v: &serde_json::Value, out: &mut BTreeMap<String, String>) {
    match v {
        serde_json::Value::Object(o) => {
            for (k, x) in o {
                if at.is_empty() && SKIP.contains(&k.as_str()) {
                    continue;
                }
                flatten(&if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, x, out);
            }
        }
        other => {
            // 20.205961227416992 kommt von der Umrechnung, nicht vom Benutzer
            let s = other.as_f64().filter(|_| other.is_f64()).map_or_else(|| other.to_string(), |x| ((x * 1000.0).round() / 1000.0).to_string());
            out.insert(at.to_string(), if s.chars().count() > 60 { devlog::hidden(&s) } else { s });
        }
    }
}

/// Einstellungen, die der Benutzer geändert hat.
pub(super) fn own_settings(app: &Mindfrei) -> String {
    let flat = |s: Settings| {
        let mut m = BTreeMap::new();
        flatten("", &serde_json::to_value(s).unwrap_or_default(), &mut m);
        m.remove("author");
        m
    };
    let usual = flat(Settings::default());
    flat(app.current_settings()).into_iter().filter(|(k, v)| usual.get(k) != Some(v)).map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

/// Wie das Programmfenster auf dem Bildschirm liegt.
fn shape(ctx: &egui::Context) -> &'static str {
    let (full, max) = ctx.input(|i| (i.viewport().fullscreen, i.viewport().maximized));
    match (full, max) {
        (Some(true), _) => "Vollbild",
        (_, Some(true)) => "maximiert",
        _ => "Fenster",
    }
}

/// Was man wissen muss, um eine Handlung nachzustellen, ohne Texte aus der Map.
pub(super) fn describe(app: &Mindfrei, ctx: &egui::Context) -> String {
    let m = &app.s.map;
    let mut out = vec![
        format!("{}: {}", tr("Ansicht"), tr(view_name(app.view))),
        format!("{}: {}", tr("Register"), tr(ribbon::tab_label(app.ribbon_tab))),
        format!("{}: {}", tr("Punkte"), m.nodes.iter().filter(|n| n.alive).count()),
        format!("{}: {}", tr("Beziehungen"), m.arrows.len()),
        trf("Seite {} von {}", &[&(m.page_index + 1), &m.page_count()]),
        format!("{}: {}", tr("Anordnung"), m.style.layout.id()),
    ];
    let chosen = match (app.sel_arrow, app.deselected == Some(app.s.sel), m.nodes.get(app.s.sel)) {
        (Some(i), ..) => trf("Beziehung {}", &[&i]),
        (None, false, Some(n)) => {
            let mut t = trf("Punkt {} (Ebene {}, {} Unterpunkte)", &[&app.s.sel, &m.depth(app.s.sel), &n.children.len()]);
            if !app.multi.is_empty() {
                t = several(app);
            }
            if let Some(c) = cells(app) {
                t.push_str(&format!(", {} {c}", tr("Zelle")));
            }
            t
        }
        _ => tr("nichts").into(),
    };
    out.push(format!("{}: {chosen}", tr("Auswahl")));
    if m.style.page.is_some() {
        out.push(tr("mit Papierformat").into());
    }
    out.push(format!("{} {:.0} %", tr("Zoom"), app.zoom * 100.0));
    let size = ctx.content_rect().size();
    out.push(format!("{} {:.0}×{:.0} (×{:.2})", tr(shape(ctx)), size.x, size.y, ctx.pixels_per_point()));
    out.push(tr(if ctx.global_style().visuals.dark_mode { "dunkel" } else { "hell" }).into());
    for (on, name) in [(app.zen, "Zen-Modus"), (app.present.is_some(), "Präsentation"), (app.view_root.is_some(), "Fokus auf Teilbaum"), (app.show_panel, "Seitenleiste")] {
        if on {
            out.push(tr(name).into());
        }
    }
    if let Some(p) = app.backstage {
        out.push(format!("{} › {}", tr("Datei"), tr(p.label())));
    }
    out.join(" · ")
}

/// Das Eingabefeld mit der Schreibmarke.
pub(super) fn focus(ctx: &egui::Context) -> Option<egui::WidgetRect> {
    let id = ctx.memory(|m| m.focused()).filter(|_| ctx.text_edit_focused())?;
    ctx.viewport(|v| v.prev_pass.widgets.get(id).copied())
}

/// Beschriftung des Eingabefelds mit der Schreibmarke.
pub(super) fn field(app: &Mindfrei, ctx: &egui::Context) -> Option<String> {
    let w = focus(ctx)?;
    let l = app.dev.painted.label(ctx, &w).or_else(|| app.dev.painted.column(ctx, &w))?;
    Some(format!("„{l}“"))
}

/// Einfügemarke oder Markierung in einer Tabelle: „B2“, „A1:B3“.
pub(super) fn cells(app: &Mindfrei) -> Option<String> {
    let c = app.tbl.cur.as_ref()?;
    let name = |(row, col): (usize, usize)| mindfrei_core::table::cell_name(row, col);
    Some(if c.anchor == c.head { name(c.anchor) } else { format!("{}:{}", name(c.anchor), name(c.head)) })
}

/// Mehrere ausgewählte Punkte: „3 Punkte (2, 5, 7)“.
fn several(app: &Mindfrei) -> String {
    let all: BTreeSet<NodeId> = app.multi.iter().copied().chain([app.s.sel]).collect();
    format!("{} ({})", trf("{} Punkte", &[&all.len()]), list(&all))
}

/// Die ersten Nummern: „2, 5, 7, …“
fn list(all: &BTreeSet<NodeId>) -> String {
    let mut ids: Vec<String> = all.iter().take(8).map(ToString::to_string).collect();
    if all.len() > ids.len() {
        ids.push("…".into());
    }
    ids.join(", ")
}

/// Stifte und Schalter, die nur am Bild etwas ändern.
fn tools(app: &Mindfrei) -> Vec<(&'static str, String)> {
    use table_ui::DrawTool;
    use views::InkTool;
    let ink = match app.ink.tool {
        InkTool::None => "Zeiger",
        InkTool::Laser => "Laserpointer",
        InkTool::Pen => "Stift",
        InkTool::Marker => "Marker",
        InkTool::Eraser => "Radierer",
    };
    let pen = match app.tbl.tool {
        DrawTool::Off => "nein",
        DrawTool::Pen => "Stift",
        DrawTool::Eraser => "Radierer",
    };
    let line = &app.tbl.line;
    vec![
        ("Zelle", cells(app).unwrap_or_else(|| tr("nein").into())),
        ("Gitternetz", yes_no(app.tbl.gridlines)),
        ("Tabelle zeichnen", tr(pen).into()),
        ("Linie", format!("{} {} pt {}", line.kind.id(), line.width, line.color)),
        ("Schattierung", app.tbl.shade.clone().unwrap_or_else(|| "–".into())),
        ("Werkzeug", tr(ink).into()),
        ("Verknüpfen", yes_no(app.gantt_links.by_click)),
        ("Verknüpfung", app.gantt_links.sel.map_or_else(|| "–".into(), |(from, to)| format!("{from} › {to}"))),
        ("Bild zuschneiden", yes_no(app.img_crop.is_some())),
    ]
}

impl State {
    pub(super) fn of(app: &Mindfrei, ctx: &egui::Context) -> State {
        let content = app.beh.dev.content;
        let typed = |s: &str| if s.is_empty() { "–".to_string() } else if content { s.to_string() } else { devlog::hidden(s) };
        let selection = match (app.sel_arrow, app.deselected == Some(app.s.sel)) {
            (Some(i), _) => trf("Beziehung {}", &[&i]),
            (None, true) => tr("nichts").into(),
            (None, false) if app.multi.is_empty() => trf("Punkt {}", &[&app.s.sel]),
            _ => several(app),
        };
        let closed: BTreeSet<NodeId> = app.gantt_view.closed.iter().copied().collect();
        let mut values = vec![
            ("Ansicht", tr(view_name(app.view)).to_string()),
            ("Dateibereich", app.backstage.map_or_else(|| tr("geschlossen").into(), |p| tr(p.label()).into())),
            ("Seite der Einstellungen", tr(app.opt_cat.label()).into()),
            ("Register", tr(ribbon::tab_label(app.ribbon_tab)).to_string()),
            ("Auswahl", selection),
            ("Schritte für Rückgängig", app.s.undo.len().to_string()),
            ("Schritte für Wiederholen", app.s.redo.len().to_string()),
            ("Ungespeicherte Änderungen", yes_no(app.s.dirty)),
            ("Datei", app.s.path.as_ref().map_or_else(|| "–".into(), |p| p.display().to_string())),
            ("Seite", (app.s.map.page_index + 1).to_string()),
            ("Zoom", format!("{:.0} %", app.zoom * 100.0)),
            ("Ausschnitt", format!("{:.0}/{:.0}", app.pan.x, app.pan.y)),
            ("Fokus auf Teilbaum", app.view_root.map_or_else(|| tr("nein").into(), |i| i.to_string())),
            ("Zen-Modus", yes_no(app.zen)),
            ("Präsentation", app.present.map_or_else(|| tr("nein").into(), |i| (i + 1).to_string())),
            ("Folienleiste", yes_no(app.slides.open)),
            ("Bedienungshilfe", yes_no(app.manual.open)),
            ("Befehlssuche", yes_no(app.palette.is_some())),
            ("Format übertragen", yes_no(app.painter_from.is_some())),
            ("Beziehung zeichnen", yes_no(app.link_from.is_some())),
            ("Text wird bearbeitet", yes_no(app.edit.is_some() || app.label_edit.is_some() || app.tb_edit.is_some())),
            ("Eingabefeld aktiv", field(app, ctx).unwrap_or_else(|| yes_no(ctx.text_edit_focused()))),
            ("Menü offen", yes_no(app.dev.menu)),
            ("Im Gantt zugeklappt", if closed.is_empty() { "–".into() } else { list(&closed) }),
            ("Suche", typed(&app.search)),
            ("Kommentar", app.current_comment().map_or_else(|| "–".into(), |(id, n)| format!("{} ({})", trf("Punkt {}", &[&id]), n + 1))),
            ("Export", format!("{} {}", app.export_image, app.export_doc)),
            ("Makro-Aufnahme", yes_no(app.s.recorder.is_some())),
            ("Vorschau", app.export_preview.view()),
            ("Programmfenster", tr(shape(ctx)).into()),
        ];
        values.extend(tools(app));
        // Werte in Einstellungen, die Texte sind, gehören dem Benutzer
        values.push(("Autor", typed(&app.author)));
        let mut settings = BTreeMap::new();
        flatten("", &serde_json::to_value(app.current_settings()).unwrap_or_default(), &mut settings);
        settings.remove("author");
        let windows = windows(ctx).into_keys().collect();
        State { values, settings, windows }
    }

    /// Alles, was danach anders ist.
    pub(super) fn changes(&self, after: &State) -> Vec<String> {
        let mut out = Vec::new();
        for (name, now) in &after.values {
            if let Some((_, was)) = self.values.iter().find(|v| v.0 == *name).filter(|v| v.1 != *now) {
                out.push(format!("{}: {was} → {now}", tr(name)));
            }
        }
        for w in after.windows.difference(&self.windows) {
            out.push(trf("Fenster geöffnet: {}", &[w]));
        }
        for w in self.windows.difference(&after.windows) {
            out.push(trf("Fenster geschlossen: {}", &[w]));
        }
        for (k, now) in &after.settings {
            let was = self.settings.get(k).map_or("–", String::as_str);
            if was != now {
                out.push(format!("{} {k}: {was} → {now}", tr("Einstellung")));
            }
        }
        for k in self.settings.keys().filter(|k| !after.settings.contains_key(*k)) {
            out.push(format!("{} {k}: –", tr("Einstellung")));
        }
        out
    }
}

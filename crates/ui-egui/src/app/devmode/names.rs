//! Name und Ort dessen, was gedrückt wurde. Der Name kommt aus der ersten Quelle, die etwas weiß:
//! eigene Angabe ([`syslook::Tips::means`]), Angaben für Vorleseprogramme, Text auf der
//! Schaltfläche, Infotext, Beschriftung daneben.

use super::*;
use egui::Role;

/// Was nach einem Klick zu erwarten ist.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Expect {
    /// Eine Schaltfläche muss etwas auslösen; sonst ist etwas faul.
    Effect,
    /// auf der Arbeitsfläche und auf leeren Stellen darf auch nichts geschehen
    Maybe,
    /// Die Wirkung ist oft nur zu sehen: Schreibmarke im Feld, Häkchen, getönte Zeile.
    Shown,
    /// der erste Klick eines Doppelklicks: Gemeint ist erst der zweite
    First,
}

/// Das Gedrückte ist ein Bedienelement, nicht der Hintergrund eines Fensters oder Menüs, die
/// Titelleiste oder die Arbeitsfläche.
pub(super) fn is_control(app: &Mindfrei, ctx: &egui::Context, w: &egui::WidgetRect) -> bool {
    // „move“: So nennt egui die Fläche hinter allem, was in einem Fenster oder Menü liegt
    if app.dev.title.is_some_and(|t| t.0 == w.id) || w.id == w.layer_id.id.with("move") {
        return false;
    }
    // die Arbeitsfläche füllt die Ansicht; Fenster sperren mit einer Fläche alles hinter sich
    let huge = |of: Rect| w.rect.width() > of.width() * 0.6 && w.rect.height() > of.height() * 0.6;
    !huge(ctx.content_rect()) && !(w.layer_id.order == egui::Order::Background && app.dev.center.is_some_and(huge))
}

/// Das kleinste anklickbare Element an der Stelle, auch ein ausgegrautes oder eines, das ein
/// Fenster davor sperrt.
pub(super) fn control_at(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> Option<egui::WidgetRect> {
    let layer = dialog::layer_at(ctx, at)?;
    let layer = if state::barred_by(ctx, layer).is_some() { egui::LayerId::background() } else { layer };
    let small = |a: &egui::WidgetRect, b: &egui::WidgetRect| a.interact_rect.area().total_cmp(&b.interact_rect.area());
    let w = ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.sense.senses_click() && w.interact_rect.contains(at)).min_by(|a, b| small(a, b)).copied())?;
    is_control(app, ctx, &w).then_some(w)
}

/// Text in einer Zeile; große Schaltflächen trennen ihr Wort: „Rück-␤gängig“.
pub(super) fn one_line(s: &str) -> String {
    s.replace("-\n", "").replace('\n', " ").trim().to_string()
}

/// Beschriftung eines Bedienelements und Überschrift seiner Spalte. Auf der Mindmap stehen daneben nur
/// die Texte anderer Punkte.
pub(super) fn labels(app: &Mindfrei, ctx: &egui::Context, w: &egui::WidgetRect) -> (Option<String>, Option<String>) {
    let map = app.view == View::Map && app.backstage.is_none() && w.layer_id.order == egui::Order::Background;
    if map && app.dev.center.is_some_and(|c| c.contains(w.rect.center())) {
        return (None, None);
    }
    (app.dev.painted.label(ctx, w), app.dev.painted.column(ctx, w))
}

/// Gehört der Text zur Oberfläche, oder ist er zu kurz, um etwas zu verraten (Zahl, Maß, Kürzel)?
fn harmless(s: &str) -> bool {
    let known = |s: &str| {
        let bare = s.trim().trim_end_matches([':', '…']).trim_end();
        let field = crate::page::HEADER_FIELDS.iter().any(|f| f.0 == s.trim());
        s.chars().filter(|c| c.is_alphabetic()).count() <= 3 || field || crate::i18n::ours(s.trim()) || crate::i18n::ours(bare)
    };
    // auch als Punkt einer Aufzählung
    let s = s.trim().trim_start_matches('•').trim_start();
    // „Schmal (12,7 mm)“
    let sized = s.strip_suffix(')').and_then(|s| s.split_once(" (")).is_some_and(|(name, size)| known(name) && known(size));
    known(s) || sized || crate::i18n::ours_filled(s, known)
}

/// Liegt die Stelle in der Ansicht mit der Mindmap und nicht in einem Fenster oder Menü darüber?
pub(super) fn on_map(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> bool {
    app.backstage.is_none() && app.dev.center.is_some_and(|c| c.contains(at)) && above(ctx, at).is_none()
}

/// Ein Text in einer Zeile. Was jemand geschrieben hat, bleibt draußen, wenn es nicht verlangt ist:
/// `Err` nennt davon nur die Länge.
fn seen(app: &Mindfrei, on_map: bool, s: &str) -> Result<String, String> {
    let line = one_line(s);
    if app.beh.dev.content || line.is_empty() {
        return Ok(line);
    }
    let map = &app.s.map;
    let own = |t: &str| !t.is_empty() && (t == line || t.contains(line.as_str()) || line.contains(t));
    let written = on_map && (map.nodes.iter().filter(|n| n.alive).any(|n| own(n.text.trim()) || own(n.note.trim())) || map.page_titles().iter().any(|t| own(t.trim())));
    if harmless(s) && !written { Ok(line) } else { Err(devlog::hidden(&line)) }
}

fn private(app: &Mindfrei, on_map: bool, s: &str) -> String {
    seen(app, on_map, s).unwrap_or_else(|hidden| hidden)
}

/// Was von einem Text auf dem Bildschirm im Protokoll steht; `Err`, wenn es nur die Länge ist.
pub(super) fn reading(app: &Mindfrei, (layer, r, t): &painted::Text) -> Result<String, String> {
    let on_map = app.backstage.is_none() && layer.order == egui::Order::Background && app.dev.center.is_some_and(|c| c.contains(r.center()));
    let t = seen(app, on_map, t.text())?;
    Ok(if t.chars().count() > 40 { t.chars().take(39).chain(['…']).collect() } else { t })
}

/// Texte auf dem Bedienelement: Name aus der Oberfläche und alles Übrige, meist der Wert.
fn painted(app: &Mindfrei, p: &Press) -> (String, String) {
    let (names, values): (Vec<_>, Vec<_>) = p.painted.iter().partition(|t| crate::i18n::ours(t.trim()) && t.chars().any(char::is_alphabetic));
    let join = |v: Vec<&String>| {
        let mut out = String::new();
        for t in v.into_iter().map(|t| private(app, p.on_map, t)) {
            // „Durchsuchen …“ steht auf der Karte, die Erklärung darunter gehört nicht zum Namen
            if out.is_empty() || out.chars().count() + t.chars().count() < 40 {
                out = [out, t].join(" ").trim().to_string();
            }
        }
        out
    };
    (join(names), join(values))
}

/// Anfang eines Infotexts oder eines Hinweises im Feld: „Suchen“ aus „Suchen (Strg+F)“.
fn first_part(text: &str) -> String {
    let full = one_line(text);
    syslook::button_name("", &full).unwrap_or_else(|| full.split(". ").next().unwrap_or_default().to_string())
}

/// Derselbe Anfang für das Protokoll. Er gehört zur Oberfläche, wenn dort ein Text so beginnt.
pub(super) fn opening(app: &Mindfrei, on_map: bool, text: &str) -> String {
    let short = first_part(text);
    if app.beh.dev.content || crate::i18n::ours_begins(&short) { short } else { private(app, on_map, &short) }
}

/// Hinweis, der in einem leeren Eingabefeld zu lesen ist.
pub(super) fn empty_hint(app: &Mindfrei, w: &egui::WidgetRect) -> Option<String> {
    app.dev.painted.on(w).iter().map(|t| first_part(t)).find(|t| !t.is_empty() && crate::i18n::ours(t))
}

pub(super) fn greyed(name: &str) -> String {
    [tr("Ausgegraute Schaltfläche").to_string(), if name.is_empty() { String::new() } else { format!("„{name}“") }].join(" ").trim_end().to_string()
}

/// Name des Gedrückten, und was ein Klick darauf auslösen müsste.
pub(super) fn name(app: &Mindfrei, p: &Press) -> (String, Expect) {
    // der Ort sagt schon alles
    if p.title {
        return (String::new(), Expect::Maybe);
    }
    let (words, value) = painted(app, p);
    if p.grey {
        return (greyed([words, value, p.label.clone().unwrap_or_default()].iter().find(|t| !t.is_empty()).map_or("", String::as_str)), Expect::Maybe);
    }
    if let Some(own) = &p.own {
        return (own.clone(), Expect::Maybe);
    }
    let (tip, beside) = (p.tip.as_deref().filter(|t| !t.is_empty()).map(|t| opening(app, p.on_map, t)), p.label.clone());
    if p.barred.is_some() {
        let there = [words, value, tip.or(beside).unwrap_or_default()].into_iter().find(|t| !t.is_empty());
        return (there.map_or_else(|| tr(if p.control { "Schaltfläche" } else { "Leere Stelle" }).into(), |t| format!("„{t}“")), Expect::Maybe);
    }
    // „Schriftgröße“ (12)
    let with = |name: Option<String>, value: &str| match name.filter(|n| !n.is_empty()) {
        Some(n) if value.is_empty() => format!("„{n}“"),
        Some(n) => format!("„{n}“ ({value})"),
        None => String::new(),
    };
    if let Some(i) = &p.info {
        // Zahlenfeld „Breite“ (10 mm); ohne Beschriftung sagt immerhin der Wert, was es ist
        let field = |what: &str, name: Option<String>, value: &str| {
            let named = with(name.or_else(|| p.column.clone()), value);
            let rest = if named.is_empty() && !value.is_empty() { format!("({value})") } else { named };
            format!("{} {rest}", tr(what)).trim_end().to_string()
        };
        // eine Farbe im Farbmenü heißt nach ihrem Wert: „#fdfcfa“
        let color = |l: &str| i.role == Role::RadioButton && l.strip_prefix('#').is_some_and(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()));
        let label = i.label.as_deref().filter(|l| !l.trim().is_empty()).map(|l| if color(l) { l.into() } else { private(app, p.on_map, l) });
        let hint = i.hint_text.as_deref().filter(|h| !h.trim().is_empty()).map(|h| opening(app, p.on_map, h));
        // Text, der sich nur markieren lässt, nimmt die Tastatur nicht an; eine klickbare Beschriftung schon
        let button = p.widget.is_some_and(|w| w.sense.is_focusable());
        match i.role {
            Role::TextInput | Role::MultilineTextInput | Role::SearchInput => return (field("Eingabefeld", beside.or(tip).or(hint), ""), Expect::Shown),
            Role::Label | Role::Paragraph | Role::Heading if !button => return (format!("{} {}", tr("Text"), with(label, "")).trim_end().into(), Expect::Shown),
            Role::ComboBox => return (field("Auswahlliste", beside.or(tip), &private(app, p.on_map, i.current_text_value.as_deref().unwrap_or_default())), Expect::Effect),
            Role::Slider => return (field("Regler", label.or(beside).or(tip), ""), Expect::Effect),
            // seine Pfeile nennen sich selbst
            Role::SpinButton => return (field("Zahlenfeld", beside.or(tip), label.as_ref().unwrap_or(&value)), if label.is_some() { Expect::Effect } else { Expect::Shown }),
            Role::ScrollBar => return (tr("Rollbalken").into(), Expect::Maybe),
            _ => {}
        }
        // ein Kästchen ohne Text daneben heißt nach seinem Infotext
        if let Some(l) = label.or_else(|| i.selected.and(tip.clone().or(beside.clone()).or(p.column.clone()))) {
            return match (i.role, i.selected) {
                (_, None) => (with(Some(l), ""), Expect::Effect),
                // Kästchen und Abschnitte nennen schon ihren neuen Zustand, Schalter den bisherigen
                (Role::CheckBox, Some(on)) => (format!("„{l}“ → {}", tr(if on { "an" } else { "aus" })), Expect::Shown),
                (Role::DisclosureTriangle, Some(open)) => (format!("„{l}“ → {}", tr(if open { "offen" } else { "geschlossen" })), Expect::Shown),
                (Role::Switch, Some(on)) => (with(Some(l), tr(if on { "an" } else { "aus" })), Expect::Shown),
                // alles andere ist eins von mehreren: „nicht gewählt“ ist dort der Normalfall
                (_, Some(true)) => (with(Some(l), tr("gewählt")), Expect::Maybe),
                (_, Some(false)) => (with(Some(l), ""), Expect::Shown),
            };
        }
    }
    let Some(w) = p.widget else {
        let drag = p.turn == press::Turn::Drag;
        return match &p.under {
            Some(u) if p.on_map => (u.clone(), Expect::Maybe),
            _ if p.on_map => (tr("Arbeitsfläche").into(), Expect::Maybe),
            // auch beim Ziehen eines Fensters
            _ => (if drag { String::new() } else { tr("Leere Stelle").into() }, Expect::Maybe),
        };
    };
    if w.rect.width().min(w.rect.height()) <= 18.0 && w.rect.width().max(w.rect.height()) >= 80.0 && w.sense.senses_drag() && p.painted.is_empty() {
        return (tr("Rollbalken").into(), Expect::Maybe);
    }
    let found = match (tip, words.chars().filter(|c| c.is_alphabetic()).count()) {
        (tip, 0) => with(tip.or(beside), &value),
        // „F“ und „K“ allein sagen wenig: Der Infotext nennt die Schaltfläche
        (Some(t), 1 | 2) => with(Some(t), [words, value.clone()].join(" ").trim()),
        _ => with(Some(words), &value),
    };
    let found = if found.is_empty() { with(Some(value), "") } else { found };
    (if found.is_empty() { format!("{} ({:.0}×{:.0})", tr("Schaltfläche ohne Namen"), w.rect.width(), w.rect.height()) } else { found }, Expect::Effect)
}

/// Der Name, soweit er schon beim Drücken feststeht.
pub(super) fn draft(app: &Mindfrei, p: &Press) -> String {
    let (words, value) = painted(app, p);
    let text = [words, value, p.label.clone().unwrap_or_default()].into_iter().find(|t| !t.is_empty());
    text.map_or_else(|| tr(if p.on_map { "Arbeitsfläche" } else { "Schaltfläche" }).to_string(), |t| format!("„{t}“"))
}

/// Schwebende Flächen, die weder Fenster noch Menü sind
const FLOATING: [(&str, &str); 4] = [("pj_minibar", "Kleine Formatleiste"), ("pj_minibar_dot", "Kleine Formatleiste"), ("pj_palette", "Befehlssuche"), ("pj_tb_editor", "Schriftkopf")];

/// Fenster, Menü oder Hinweis über der App an dieser Stelle.
fn above(ctx: &egui::Context, at: Pos2) -> Option<egui::LayerId> {
    dialog::layer_at(ctx, at).filter(|l| l.order != egui::Order::Background && state::barred_by(ctx, *l).is_none())
}

/// Wo im Fenster gedrückt wurde.
pub(super) fn place(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> String {
    let above = above(ctx, at);
    let window = above.and_then(|l| state::window_title(ctx, l));
    if let Some(w) = window {
        return trf("Fenster „{}“", &[&w]);
    }
    if app.dev.title.is_some_and(|t| t.1.contains(at)) {
        return tr("Titelleiste").into();
    }
    if let Some(l) = above {
        let named = FLOATING.iter().find(|f| egui::Id::unique(f.0) == l.id).map(|f| f.1);
        return tr(named.unwrap_or(if l.order == egui::Order::Tooltip { "Hinweis" } else { "Menü" })).into();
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

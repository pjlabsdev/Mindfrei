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

/// Das kleinste anklickbare Element an der Stelle, auch ein ausgegrautes oder eines, das ein
/// Fenster davor sperrt.
pub(super) fn control_at(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> Option<egui::WidgetRect> {
    let layer = ctx.layer_id_at(at)?;
    let layer = if state::barred_by(ctx, layer).is_some() { egui::LayerId::background() } else { layer };
    let small = |a: &egui::WidgetRect, b: &egui::WidgetRect| a.interact_rect.area().total_cmp(&b.interact_rect.area());
    let w = ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.sense.senses_click() && w.interact_rect.contains(at)).min_by(|a, b| small(a, b)).copied())?;
    is_control(app, ctx, &w).then_some(w)
}

/// Text in einer Zeile; große Schaltflächen trennen ihr Wort: „Rück-␤gängig“.
pub(super) fn one_line(s: &str) -> String {
    s.replace("-\n", "").replace('\n', " ").trim().to_string()
}

/// Gehört der Text zur Oberfläche, oder ist er zu kurz, um etwas zu verraten (Zahl, Maß, Kürzel)?
fn harmless(s: &str) -> bool {
    let known = |s: &str| {
        let bare = s.trim().trim_end_matches([':', '…']).trim_end();
        s.chars().filter(|c| c.is_alphabetic()).count() <= 3 || crate::i18n::ours(s.trim()) || crate::i18n::ours(bare)
    };
    known(s) || crate::i18n::ours_filled(s.trim(), known)
}

/// Liegt die Stelle in der Ansicht mit der Mindmap und nicht in einem Fenster oder Menü darüber?
pub(super) fn on_map(app: &Mindfrei, ctx: &egui::Context, at: Pos2) -> bool {
    app.backstage.is_none() && app.dev.center.is_some_and(|c| c.contains(at)) && above(ctx, at).is_none()
}

/// Was jemand geschrieben hat, bleibt draußen, wenn es nicht verlangt ist.
fn private(app: &Mindfrei, p: &Press, s: &str) -> String {
    let line = one_line(s);
    if app.beh.dev.content || line.is_empty() {
        return line;
    }
    let map = &app.s.map;
    let own = |t: &str| !t.is_empty() && (t == line || t.contains(line.as_str()) || line.contains(t));
    let written = p.on_map && (map.nodes.iter().filter(|n| n.alive).any(|n| own(n.text.trim()) || own(n.note.trim())) || map.page_titles().iter().any(|t| own(t.trim())));
    if harmless(s) && !written { line } else { devlog::hidden(&line) }
}

/// Texte auf dem Bedienelement: Name aus der Oberfläche und alles Übrige, meist der Wert.
fn painted(app: &Mindfrei, p: &Press) -> (String, String) {
    let (names, values): (Vec<_>, Vec<_>) = p.painted.iter().partition(|t| crate::i18n::ours(t.trim()) && t.chars().any(char::is_alphabetic));
    let join = |v: Vec<&String>| {
        let mut out = String::new();
        for t in v.into_iter().map(|t| private(app, p, t)) {
            // „Durchsuchen …“ steht auf der Karte, die Erklärung darunter gehört nicht zum Namen
            if out.is_empty() || out.chars().count() + t.chars().count() < 40 {
                out = [out, t].join(" ").trim().to_string();
            }
        }
        out
    };
    (join(names), join(values))
}

/// Anfang des Infotexts; er gehört zur Oberfläche, wenn dort ein Text so beginnt.
fn tip(app: &Mindfrei, p: &Press) -> Option<String> {
    let full = one_line(p.tip.as_deref()?);
    let short = syslook::button_name("", &full).unwrap_or(full);
    Some(if app.beh.dev.content || crate::i18n::ours_begins(&short) { short } else { private(app, p, &short) })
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
    if p.barred.is_some() {
        let there = [words, value, p.label.clone().unwrap_or_default()].into_iter().find(|t| !t.is_empty());
        return (there.map_or_else(|| tr("Leere Stelle").into(), |t| format!("„{t}“")), Expect::Maybe);
    }
    let (tip, beside) = (tip(app, p), p.label.clone());
    // „Schriftgröße“ (12)
    let with = |name: Option<String>, value: &str| match name.filter(|n| !n.is_empty()) {
        Some(n) if value.is_empty() => format!("„{n}“"),
        Some(n) => format!("„{n}“ ({value})"),
        None => String::new(),
    };
    let kind = |what: &str, name: Option<String>, value: &str| [tr(what).to_string(), with(name, value)].join(" ").trim_end().to_string();
    if let Some(i) = &p.info {
        let label = i.label.as_deref().filter(|l| !l.trim().is_empty()).map(|l| private(app, p, l));
        let hint = i.hint_text.as_deref().filter(|h| !h.trim().is_empty()).map(|h| private(app, p, h));
        match i.role {
            Role::TextInput | Role::MultilineTextInput | Role::SearchInput => return (kind("Eingabefeld", beside.or(tip).or(hint), ""), Expect::Shown),
            Role::Label | Role::Paragraph | Role::Heading => return (kind("Text", label, ""), Expect::Shown),
            Role::ComboBox => return (kind("Auswahlliste", beside.or(tip), &private(app, p, i.current_text_value.as_deref().unwrap_or_default())), Expect::Effect),
            Role::Slider => return (kind("Regler", label.or(beside).or(tip), ""), Expect::Effect),
            Role::SpinButton => return (kind("Zahlenfeld", beside.or(tip), &value), Expect::Shown),
            Role::ScrollBar => return (tr("Rollbalken").into(), Expect::Maybe),
            _ => {}
        }
        if let Some(l) = label {
            // In Menüs und Listen und bei Optionsfeldern ist „nicht gewählt“ der Normalfall
            let choice = p.in_menu || matches!(i.role, Role::RadioButton | Role::Tab | Role::ListBoxOption);
            return match i.selected {
                None => (with(Some(l), ""), Expect::Effect),
                // ein Kästchen nennt schon seinen neuen Zustand, alles andere den bisherigen
                Some(on) if i.role == Role::CheckBox => (format!("„{l}“ → {}", tr(if on { "an" } else { "aus" })), Expect::Shown),
                Some(true) if choice => (with(Some(l), tr("gewählt")), Expect::Maybe),
                Some(false) if choice => (with(Some(l), ""), Expect::Shown),
                Some(on) => (with(Some(l), tr(if on { "an" } else { "aus" })), Expect::Shown),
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
const FLOATING: [(&str, &str); 3] = [("pj_minibar", "Kleine Formatleiste"), ("pj_palette", "Befehlssuche"), ("pj_tb_editor", "Schriftkopf")];

/// Liegt die Stelle in einem Menü oder einer aufgeklappten Liste?
pub(super) fn in_menu(ctx: &egui::Context, at: Pos2) -> bool {
    ctx.layer_id_at(at).is_some_and(|l| l.order == egui::Order::Foreground && state::window_title(ctx, l).is_none())
}

/// Fenster, Menü oder Hinweis über der App an dieser Stelle.
fn above(ctx: &egui::Context, at: Pos2) -> Option<egui::LayerId> {
    ctx.layer_id_at(at).filter(|l| l.order != egui::Order::Background && state::barred_by(ctx, *l).is_none())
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

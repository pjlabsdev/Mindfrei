//! Eine Maustaste vom Drücken bis zum Loslassen. Erst dann steht fest, ob es ein Klick war, ein
//! Ziehen oder ein zu langes Drücken, das nicht als Klick zählt. Wie es davor aussah, merkt sich
//! schon das Drücken: Eingabefelder und Regler reagieren sofort.

use super::*;
use names::Expect;
use egui::output::OutputEvent;
use egui::PointerButton;

/// so weit darf sich der Zeiger bei einem Klick bewegen (wie in egui)
const STILL: f32 = 6.0;
/// Zeit zum Drücken selbst: `max_double_click_delay` zählt von Loslassen zu Loslassen (Sekunden)
const HOLD: f64 = 0.1;

/// Was aus dem Druck geworden ist.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Turn {
    Open,
    /// Klick, Doppelklick, Rechtsklick …
    Click(&'static str),
    /// festgehalten, ohne zu ziehen
    Held,
    Drag,
}

pub(super) struct Press {
    button: PointerButton,
    pub(super) at: Pos2,
    time: f64,
    /// gedrückt gehalten, in Sekunden
    held: f64,
    /// Bedienelement unter dem Zeiger, das auf einen Klick reagiert, und das, was ein Ziehen bewegt
    pub(super) widget: Option<egui::WidgetRect>,
    drag: Option<egui::WidgetRect>,
    /// darunter liegt etwas Ausgegrautes
    pub(super) grey: bool,
    /// ein Menüeintrag, dessen Untermenü schon das Zeigen geöffnet hat
    unfolded: bool,
    pub(super) title: bool,
    pub(super) on_map: bool,
    /// Titel des Fensters, das alles hinter sich sperrt
    pub(super) barred: Option<String>,
    /// ein Bedienelement, auch wenn der Druck es nicht erreicht hat
    pub(super) control: bool,
    place: String,
    /// Texte darauf und Beschriftung daneben, bevor der Druck etwas geändert hat
    pub(super) painted: Vec<String>,
    pub(super) label: Option<String>,
    /// Überschrift der Spalte, in der es steht
    pub(super) column: Option<String>,
    /// was auf der Arbeitsfläche unter dem Zeiger lag
    pub(super) under: Option<String>,
    /// wie es sich selbst nennt: „Balken von Punkt 3“
    pub(super) own: Option<String>,
    /// Angaben des Bedienelements für Vorleseprogramme, Infotext
    pub(super) info: Option<egui::WidgetInfo>,
    pub(super) tip: Option<String>,
    pub(super) turn: Turn,
    down: bool,
    /// schon ein Bild alt
    seen: bool,
    named: bool,
    expect: Expect,
}

impl Press {
    fn new(app: &Mindfrei, ctx: &egui::Context, at: Pos2, button: PointerButton) -> Self {
        // egui kennt nur, was am Ende des Bilds unter dem Zeiger liegt
        let gone = ctx.input(|i| i.pointer.interact_pos()).is_some_and(|q| q.distance(at) > STILL);
        let under = names::control_at(app, ctx, at);
        let barred = dialog::layer_at(ctx, at).and_then(|l| state::barred_by(ctx, l));
        let (click, drag) = if gone { (under.filter(|w| w.enabled && barred.is_none()), None) } else { ctx.viewport(|v| (v.hits.click, v.hits.drag)) };
        let widget = click.filter(|w| names::is_control(app, ctx, w));
        // auch Ausgegrautes hat einen Namen
        let there = widget.or(under);
        syslook::ask_name(ctx, there.filter(|_| barred.is_some()).map(|w| w.id));
        let (label, column) = there.map(|w| names::labels(app, ctx, &w)).unwrap_or_default();
        let menu = |w: egui::WidgetRect| egui::LayerId::new(egui::Order::Foreground, egui::containers::menu::SubMenu::id_from_widget_id(w.id));
        Press {
            button,
            at,
            time: ctx.input(|i| i.time),
            held: 0.0,
            title: click.is_some_and(|w| app.dev.title.is_some_and(|t| t.0 == w.id)),
            grey: widget.is_none() && there.is_some_and(|w| !w.enabled),
            unfolded: widget.is_some_and(|w| ctx.memory(|m| m.areas().is_visible(&menu(w)))),
            widget,
            drag,
            on_map: names::on_map(app, ctx, at),
            barred,
            control: there.is_some(),
            place: names::place(app, ctx, at),
            painted: there.map(|w| app.dev.painted.on(&w)).unwrap_or_default(),
            label,
            column,
            under: None,
            own: None,
            info: None,
            tip: None,
            turn: Turn::Open,
            down: true,
            seen: false,
            named: false,
            expect: Expect::Shown,
        }
    }

    pub(super) fn down(&self) -> bool {
        self.down
    }

    /// Art und Text der ersten Zeile: „Rechtsklick „Duplizieren“ · Register Start · x=20 y=30“
    fn line(&self, name: &str) -> (Kind, String) {
        let how = match self.turn {
            Turn::Drag if self.button != PointerButton::Primary => button_name(self.button),
            Turn::Held => "Lange gedrückt:",
            Turn::Click(what) if what != "Klick" => what,
            _ => "",
        };
        let what = [tr(how), name].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let place = [what.as_str(), &self.place].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        (if self.turn == Turn::Drag { Kind::Drag } else { Kind::Click }, format!("{place} · x={:.0} y={:.0}", self.at.x, self.at.y))
    }

    /// Ein Ziehen kann etwas anderes meinen als ein Klick an derselben Stelle: das Fenster statt der
    /// Schaltfläche darin.
    fn dragged(&mut self, app: &Mindfrei, ctx: &egui::Context) {
        if self.widget.map(|w| w.id) == self.drag.map(|w| w.id) {
            return;
        }
        self.widget = self.drag.filter(|w| names::is_control(app, ctx, w));
        self.painted = self.widget.map(|w| app.dev.painted.on(&w)).unwrap_or_default();
        (self.label, self.column) = self.widget.map(|w| names::labels(app, ctx, &w)).unwrap_or_default();
        let by = self.drag.map(|w| w.id);
        (self.tip, self.own, self.info) = (syslook::pressed_tip(ctx, by), syslook::pressed_name(ctx, by), None);
    }
}

fn button_name(b: PointerButton) -> &'static str {
    match b {
        PointerButton::Primary => "Klick",
        PointerButton::Secondary => "Rechtsklick",
        PointerButton::Middle => "Mittelklick",
        PointerButton::Extra1 | PointerButton::Extra2 => "Zusatztaste der Maus",
    }
}

impl Mindfrei {
    /// Drücken und Loslassen in diesem Bild, der Reihe nach.
    pub(super) fn watch_pointer(&mut self, ctx: &egui::Context) {
        let events: Vec<(Pos2, PointerButton, bool)> = ctx.input(|i| {
            let press = |e: &egui::Event| if let egui::Event::PointerButton { pos, button, pressed, .. } = e { Some((*pos, *button, *pressed)) } else { None };
            i.raw.events.iter().filter_map(press).collect()
        });
        for (n, &(at, button, down)) in events.iter().enumerate() {
            if down {
                let up = events[n + 1..].iter().any(|e| e.1 == button && !e.2);
                self.pointer_down(ctx, at, button, up);
            } else {
                self.pointer_up(ctx, at, button);
            }
        }
        let (dragging, any_down, now) = ctx.input(|i| (i.pointer.is_decidedly_dragging(), i.pointer.any_down(), i.pointer.latest_pos()));
        let Some(p) = self.dev.press().filter(|p| p.down) else { return };
        if !any_down {
            // das Loslassen ging verloren
            p.down = false;
        } else if p.turn == Turn::Open && dragging {
            p.turn = if now.is_some_and(|q| q.distance(p.at) > STILL) { Turn::Drag } else { Turn::Held };
            // die Titelleiste zieht ab hier das System, das Loslassen kommt nicht an
            p.down = !(p.title && p.turn == Turn::Drag);
        }
    }

    /// `up`: Das Loslassen kommt noch in demselben Bild.
    fn pointer_down(&mut self, ctx: &egui::Context, at: Pos2, button: PointerButton, up: bool) {
        // eine zweite Taste, während die erste gedrückt ist, gehört zu derselben Handlung
        if self.dev.press().is_some_and(|p| p.down && p.button != button) {
            return;
        }
        // losgelassen und wieder gedrückt in einem Bild
        if self.dev.act.as_ref().is_some_and(|a| a.press.is_some() && a.over() && a.age == 0) {
            if !up {
                // was das Loslassen auslöst, geschieht erst noch
                self.dev.next = Some((at, button));
                return;
            }
            if self.dev.press().is_some_and(|p| p.follows(at, ctx)) {
                return;
            }
            // egui meldet je Bild nur den letzten Klick
            devlog::add(Level::Warn, Kind::Blocked, tr("Ging verloren: Mindfrei war beschäftigt, und es kam gleich noch ein Klick"));
            self.dev.act = None;
        }
        // Klicks im Protokoll selbst gehören nicht hinein
        if !self.dev.win.holds(ctx, at) {
            self.begin_press(ctx, at, button);
        }
    }

    pub(super) fn begin_press(&mut self, ctx: &egui::Context, at: Pos2, button: PointerButton) {
        let p = Press::new(self, ctx, at, button);
        if let Some(was) = self.dev.press().filter(|p| p.button == button && p.follows(at, ctx)) {
            was.expect = Expect::First;
        }
        let (kind, text) = p.line(&names::draft(self, &p));
        self.begin(ctx, kind, &text, Some(p));
    }

    fn pointer_up(&mut self, ctx: &egui::Context, at: Pos2, button: PointerButton) {
        let (double, click, now) = ctx.input(|i| (i.pointer.button_double_clicked(button), i.pointer.button_clicked(button), i.time));
        let Some(p) = self.dev.press().filter(|p| p.down && p.button == button) else { return };
        (p.down, p.held) = (false, now - p.time);
        let moved = p.at.distance(at) > STILL;
        if p.turn == Turn::Open {
            p.turn = match (double, click, moved) {
                (true, ..) if button == PointerButton::Primary => Turn::Click("Doppelklick"),
                (_, true, _) => Turn::Click(button_name(button)),
                (.., true) => Turn::Drag,
                _ => Turn::Held,
            };
        }
        if moved && !matches!(p.turn, Turn::Click(_)) {
            let text = trf("losgelassen bei x={} y={} nach {} s", &[&at.x.round(), &at.y.round(), &crate::i18n::number(p.held, 1)]);
            devlog::add(Level::Info, Kind::Drag, text);
        }
    }

    /// Am Ende eines Bilds: was das Gedrückte über sich sagt, und sein Name, sobald feststeht, was
    /// daraus wurde.
    pub(super) fn name_press(&mut self, ctx: &egui::Context) {
        let (under, grey) = (self.dev.under.take(), self.dev.grey.take());
        let Some(mut p) = self.dev.act.as_mut().and_then(|a| a.press.take()) else { return };
        if !p.seen {
            p.seen = true;
            p.under = under;
        }
        if !p.named {
            let by = p.widget.map(|w| w.id);
            // was der Klick erst geändert hat, war nicht gemeint
            p.own = p.own.or_else(|| syslook::pressed_name(ctx, by));
            // der Infotext kann an einem Rahmen um das Gedrückte hängen
            p.tip = syslook::pressed_tip(ctx, by).or_else(|| syslook::pressed_tip(ctx, None)).or(p.tip);
            p.info = spoken(ctx, by).or(p.info);
            if p.turn == Turn::Drag {
                p.dragged(self, ctx);
            }
            if p.turn != Turn::Open {
                p.named = true;
                let (name, expect) = match grey.filter(|_| p.turn == Turn::Click("Klick")) {
                    Some(g) => (names::greyed(&g), Expect::Maybe),
                    None => names::name(self, &p),
                };
                p.expect = expect;
                let (kind, text) = p.line(&name);
                devlog::name_action(kind, &text);
            }
        }
        if let Some(a) = &mut self.dev.act {
            a.press = Some(p);
        }
    }
}

/// Was das Gedrückte Vorleseprogrammen über sich sagt. egui nennt nur Bedienelemente, die in diesem
/// Bild reagiert haben, aber nicht ihre Kennung: Ein Feld, das der Druck verlässt, kann sich auch melden.
/// Meldet sich eins zweimal, zählt das zweite Mal: Ein Zahlenfeld ist zuerst eine Schaltfläche.
fn spoken(ctx: &egui::Context, id: Option<egui::Id>) -> Option<egui::WidgetInfo> {
    let focus = id.is_some() && ctx.memory(|m| m.focused()) == id;
    let dragged = id.is_some() && ctx.viewport(|v| v.interact_widgets.dragged) == id;
    ctx.output(|o| {
        let find = |f: &dyn Fn(&OutputEvent) -> Option<&egui::WidgetInfo>| o.events.iter().rev().find_map(f).cloned();
        find(&|e| match e {
            OutputEvent::Clicked(i) | OutputEvent::DoubleClicked(i) | OutputEvent::TripleClicked(i) => Some(i),
            _ => None,
        })
        .or_else(|| find(&|e| if let OutputEvent::ValueChanged(i) = e { dragged.then_some(i) } else { None }))
        .or_else(|| find(&|e| if let OutputEvent::FocusGained(i) = e { focus.then_some(i) } else { None }))
    })
}

impl Press {
    /// Wäre ein Druck an dieser Stelle jetzt der zweite Klick eines Doppelklicks?
    fn follows(&self, at: Pos2, ctx: &egui::Context) -> bool {
        self.at.distance(at) <= STILL && ctx.input(|i| i.time) - self.time < ctx.options(|o| o.input_options.max_double_click_delay) + HOLD
    }

    /// Nichts hat sich geändert, niemand hat etwas gemeldet: Was heißt das, und ist es auffällig?
    pub(super) fn verdict(&self) -> Option<(Level, Kind, String)> {
        let level = if self.expect == Expect::Effect { Level::Warn } else { Level::Debug };
        Some(match self.turn {
            Turn::Open => return None,
            _ if self.barred.is_some() => (Level::Info, Kind::Blocked, trf("Gesperrt, solange das Fenster „{}“ offen ist", &[self.barred.as_ref()?])),
            Turn::Drag if self.title => return None,
            Turn::Drag => (Level::Info, Kind::Blocked, tr("Das Ziehen hat nichts Messbares ausgelöst").into()),
            Turn::Held => (level, Kind::Blocked, trf("Zu lange gedrückt ({} s): Das zählt nicht als Klick", &[&crate::i18n::number(self.held, 1)])),
            Turn::Click(_) if self.unfolded => (Level::Debug, Kind::Effect, tr("Das Untermenü war schon offen").into()),
            Turn::Click(_) if self.expect == Expect::First => (level, Kind::Effect, tr("Der erste Klick eines Doppelklicks").into()),
            Turn::Click(_) if self.expect == Expect::Shown => (level, Kind::Effect, tr("Nur am Bedienelement selbst zu sehen").into()),
            Turn::Click(_) => (level, Kind::Blocked, tr("Der Klick hat nichts Messbares ausgelöst").into()),
        })
    }
}

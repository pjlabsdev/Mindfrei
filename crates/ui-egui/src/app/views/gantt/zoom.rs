//! Zeitskala der Gantt-Ansicht: Stufen, Zoom mit dem Mausrad, Rollen zu heute, Zuklappen.

use super::*;

/// Grenzen für die Breite eines Tages
pub(in crate::app) const DAY_W: std::ops::RangeInclusive<f32> = 0.8..=60.0;

/// Stufen der Zeitskala: Befehl, Name, Breite eines Tages (0 = passend).
pub(in crate::app) const SCALES: [(&str, &str, f32); 4] = [("view.ganttScaleFit", "Ganzer Plan", 0.0), ("view.ganttScaleDays", "Tage", 28.0), ("view.ganttScaleWeeks", "Wochen", 10.0), ("view.ganttScaleMonths", "Monate", 2.5)];

/// Zustand der Ansicht, der nicht gespeichert wird.
#[derive(Default)]
pub(in crate::app) struct GanttView {
    /// zugeklappte Punkte
    pub closed: HashSet<NodeId>,
    /// Breite eines Tages im letzten Bild (auch bei „Ganzer Plan“)
    pub day_w: f32,
    /// im nächsten Bild zu heute rollen
    pub go_today: bool,
    /// Rollposition fürs nächste Bild
    pub scroll_x: Option<f32>,
    /// Fortschritt, der gerade gezogen wird (0 bis 1)
    pub progress: Option<(NodeId, f32)>,
    /// Zeilen und Balken unterwegs an ihren neuen Platz
    pub(super) slots: motion::slots::Slots,
    /// Rollposition und Platz der Zeitachse im letzten Bild
    pub(super) seen_x: (f32, f32),
    /// die nächste Zeitskala wird angefahren; Skala am Anfang und Beginn
    pub glide: bool,
    run: Option<(f32, f64)>,
}

impl GanttView {
    /// Breite eines Tages in diesem Bild auf dem Weg zu `goal`.
    pub(super) fn width_now(&mut self, ctx: &egui::Context, goal: f32) -> f32 {
        if std::mem::take(&mut self.glide) {
            self.run = (motion::on() && self.day_w > 0.0).then(|| (self.day_w, ctx.input(|i| i.time)));
        }
        let Some((from, start)) = self.run else { return goal };
        let t = motion::progress(ctx, start, motion::LONG);
        if t >= 1.0 || goal <= 0.0 {
            self.run = None;
            return goal;
        }
        from * (goal / from).powf(t)
    }
}

impl Mindfrei {
    /// Vergrößern oder verkleinern, ausgehend von der gerade gezeigten Skala.
    pub(in crate::app) fn gantt_zoom(&mut self, factor: f32) {
        let now = if self.gantt.day_w > 0.0 { self.gantt.day_w } else { self.gantt_view.day_w.max(1.0) };
        self.gantt.day_w = (now * factor).clamp(*DAY_W.start(), *DAY_W.end());
    }

    /// Strg/⌘ und Mausrad oder zwei Finger: der Tag unter dem Zeiger bleibt, wo er ist. `left` ist der
    /// linke Rand des Diagramms, `scroll` die Rollposition des letzten Bilds.
    pub(super) fn gantt_wheel(&mut self, ui: &Ui, over: Rect, left: f32, scroll: f32) {
        let (f, at) = ui.input(|i| (i.zoom_delta(), i.pointer.hover_pos()));
        let Some(at) = at.filter(|p| f != 1.0 && over.contains(*p) && ui.ui_contains_pointer()) else { return };
        let old = self.gantt_view.day_w.max(0.1);
        self.gantt_view.run = None;
        self.gantt_zoom(f);
        let px = (at.x - left).max(0.0);
        self.gantt_view.scroll_x = Some(((scroll + px) * self.gantt.day_w / old - px).max(0.0));
        ui.ctx().request_repaint();
    }

    /// Auswahl der Zeitskala und „Heute“ in der Werkzeugzeile; liefert den gewählten Befehl.
    pub(super) fn gantt_scale_tools(&self, ui: &mut Ui) -> Option<&'static str> {
        let mut out = None;
        let cur = SCALES.iter().find(|s| s.2 == self.gantt.day_w).map_or("Eigene Skala", |s| s.1);
        crate::app::syslook::combo("gantt_scale")
            .width(110.0)
            .selected_text(crate::i18n::tr(cur))
            .show_ui(ui, |ui| {
                for (cmd, name, w) in SCALES {
                    if ui.selectable_label(self.gantt.day_w == w, crate::i18n::tr(name)).clicked() {
                        out = Some(cmd);
                    }
                }
            })
            .response
            .tip(super::super::super::keys(crate::i18n::tr("Zeitskala; stufenlos mit ⌘ und Mausrad")));
        if crate::app::syslook::pane_button(ui, None, crate::i18n::tr("Heute")).tip(crate::i18n::tr("Zum heutigen Tag rollen")).clicked() {
            out = Some("view.ganttGoToday");
        }
        out
    }

    pub(in crate::app) fn gantt_toggle(&mut self, id: NodeId) {
        if !self.gantt_view.closed.remove(&id) {
            self.gantt_view.closed.insert(id);
        }
    }
}

//! Seiten „Schriftart“ und „Absatz“.

use super::*;
use crate::app::dialog::label_width;
use mindfrei_core::look::{self, Caps, Strike, Underline};

fn underline_name(u: Option<Underline>) -> &'static str {
    let name = match u {
        None => return trc("Zeile", "(ohne)"),
        Some(Underline::Single) => return trc("Zeile", "Einfach"),
        Some(Underline::Words) => "Nur Wörter",
        Some(Underline::Double) => "Doppelt",
        Some(Underline::Thick) => "Dick",
        Some(Underline::Dotted) => "Gepunktet",
        Some(Underline::Dashed) => "Gestrichelt",
        Some(Underline::LongDash) => "Lang gestrichelt",
        Some(Underline::DotDash) => "Punkt-Strich",
        Some(Underline::DotDotDash) => "Punkt-Punkt-Strich",
        Some(Underline::Wavy) => "Gewellt",
    };
    trc("Unterstreichung", name)
}

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

/// Kontrollkästchen mit Zahlenfeld: aus = wie das Design. `true`: hier wurde etwas geändert.
fn optional(ui: &mut Ui, label: &str, v: &mut Option<f32>, start: f32, range: std::ops::RangeInclusive<f32>, mixed: bool) -> bool {
    let mut on = v.is_some();
    let mut changed = ui.add(syslook::Check::new(&mut on, tr(label)).mixed(mixed)).changed();
    if changed {
        *v = on.then(|| v.unwrap_or(start));
    }
    match v {
        _ if mixed => {
            ui.label("");
        }
        Some(x) => changed |= syslook::cm_field(ui, x, range).changed(),
        None => {
            ui.label(RichText::new(tr("Automatisch")).weak());
        }
    }
    ui.end_row();
    changed
}

impl TopicFormat {
    pub(super) fn ui(&mut self, app: &mut Mindfrei, ui: &mut Ui, part: Part) {
        match part {
            Part::Font => self.font_ui(app, ui),
            Part::Paragraph => self.paragraph_ui(ui),
        }
    }

    fn font_ui(&mut self, app: &mut Mindfrei, ui: &mut Ui) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            below(ui, "Schriftart:", |ui| {
                let open = self.is_mixed("family");
                let shown = if open { String::new() } else { self.font.clone().unwrap_or_else(|| self.map_font.clone()) };
                if let Some(f) = ribbon::font_picker(ui, "dlg_font_family", &shown, self.font.is_none() && !open, true, true) {
                    self.font = f;
                    self.settle("family");
                }
            });
            below(ui, "Schriftschnitt:", |ui| self.style_choice(ui));
            below(ui, "Schriftgrad:", |ui| {
                // gilt schon beim Tippen, damit ein Klick auf OK die Größe übernimmt
                let shown = if self.is_mixed("size") { f32::NAN } else { self.size };
                if let Some(v) = syslook::size_box(ui, (), shown, syslook::Take::Typing) {
                    self.size = v;
                    self.settle("size");
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            below(ui, "Schriftfarbe:", |ui| {
                let open = self.is_mixed("color");
                if color_list(app, ui, &mut self.color, "Automatisch", open) {
                    self.settle("color");
                }
            });
            below(ui, "Unterstreichung:", |ui| {
                let open = self.is_mixed("underline");
                let kinds: &[Underline] = if self.in_cell { &[Underline::Single] } else { &Underline::ALL };
                syslook::combo("dlg_underline").width(150.0).selected_text(if open { "" } else { underline_name(self.underline) }).show_ui(ui, |ui| {
                    for u in std::iter::once(None).chain(kinds.iter().copied().map(Some)) {
                        if ui.selectable_label(!open && self.underline == u, underline_name(u)).clicked() {
                            self.underline = u;
                            self.settle("underline");
                        }
                    }
                });
            });
        });
        section(ui, "Effekte");
        // zwei Spalten wie in Word
        egui::Grid::new("dlg_font_effects").num_columns(2).min_col_width(170.0).show(ui, |ui| {
            // je Spalte höchstens eins von zweien, wie in Word; in Tabellenzellen gibt es nur die einfache Linie
            for (line, strike, caps, name) in [(Strike::Single, "Durchgestrichen", Caps::Small, "Kapitälchen"), (Strike::Double, "Doppelt durchgestrichen", Caps::All, "Großbuchstaben")] {
                let mut on = self.strike == Some(line);
                let gate = if self.in_cell && line == Strike::Double { Gate::closed(gates::ONE_LINE) } else { Gate::OPEN };
                let open = self.is_mixed("strike");
                if ui.gated(gate, strike, |ui| ui.add(syslook::Check::new(&mut on, tr(strike)).mixed(open))).inner.changed() {
                    self.strike = on.then_some(line);
                    self.settle("strike");
                }
                let mut on = self.caps == Some(caps);
                let gate = if self.in_cell { Gate::closed(gates::NO_CAPS) } else { Gate::OPEN };
                let open = self.is_mixed("caps");
                if ui.gated(gate, name, |ui| ui.add(syslook::Check::new(&mut on, tr(name)).mixed(open))).inner.changed() {
                    self.caps = on.then_some(caps);
                    self.settle("caps");
                }
                ui.end_row();
            }
            let open = self.is_mixed("mode");
            for (mode, label) in [("super", "Hochgestellt"), ("sub", "Tiefgestellt")] {
                let mut on = self.script == mode;
                let r = ui.gated(self.no_script.map_or(Gate::OPEN, Gate::closed), label, |ui| ui.add(syslook::Check::new(&mut on, tr(label)).mixed(open))).inner;
                if r.changed() {
                    self.script = if on { mode } else { "normal" };
                    self.settle("mode");
                }
                r.tip(tr("Ziffern und + − = ( ) hoch- oder tiefstellen"));
                ui.end_row();
            }
        });
        section(ui, "Zeichenabstand");
        ui.gated(if self.in_cell { Gate::closed(gates::NO_SPACING) } else { Gate::OPEN }, "Zeichenabstand", |ui| self.letters_row(ui));
        section(ui, "Vorschau");
        self.preview(ui);
    }

    /// „Normal“, „Erweitert“ oder „Schmal“ und um wie viel, wie in Word
    fn letters_row(&mut self, ui: &mut Ui) {
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, label_width(ui, &["Abstand:"]), tr("Abstand:"));
            let open = self.is_mixed("letterSpacing");
            let sign = if self.letters == 0.0 { 0.0 } else { self.letters.signum() };
            let kinds = [("Normal", 0.0), ("Erweitert", 1.0), ("Schmal", -1.0)];
            let shown = kinds.iter().find(|k| k.1 == sign && !open).map_or("", |k| trc("Zeichenabstand", k.0));
            syslook::combo("dlg_letters").width(110.0).selected_text(shown).show_ui(ui, |ui| {
                for (name, s) in kinds {
                    if ui.selectable_label(!open && s == sign, trc("Zeichenabstand", name)).clicked() {
                        // ohne bisherigen Abstand beginnt es wie in Word mit einem Punkt
                        let by = if open || sign == 0.0 { 1.0 } else { self.letters.abs() };
                        self.letters = (s * by).max(*look::LETTER_SPACING.start());
                        self.settle("letterSpacing");
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(trc("Zeichenabstand", "Um:"));
            let mut by = if open { f32::NAN } else { self.letters.abs() };
            let most = if sign < 0.0 { -*look::LETTER_SPACING.start() } else { *look::LETTER_SPACING.end() };
            if syslook::spin(ui, &mut by, 0.0..=most, 0.1, 80.0, |d| d.max_decimals(2).suffix(" pt")).changed() && by.is_finite() {
                self.letters = if sign < 0.0 && !open { -by } else { by };
                self.settle("letterSpacing");
            }
        });
    }

    /// Schriftschnitt als Liste wie in Word: Standard, Kursiv, Fett, Fett Kursiv
    fn style_choice(&mut self, ui: &mut Ui) {
        const STYLES: [(&str, (bool, bool)); 4] = [("Standard", (false, false)), ("Kursiv", (false, true)), ("Fett", (true, false)), ("Fett Kursiv", (true, true))];
        // Zentrales Thema und Hauptthemen sind immer fett: nur die fetten Schnitte anbieten
        let items: Vec<_> = STYLES.into_iter().filter(|s| s.1.0 || !self.always_bold).collect();
        let mut cur = (self.bold || self.always_bold, self.italic);
        let open = self.is_mixed("bold") || self.is_mixed("italic");
        let shown = items.iter().find(|s| s.1 == cur).map_or("", |s| crate::i18n::trc("Schriftschnitt", s.0));
        let mut picked = false;
        let r = syslook::combo("dlg_font_style").width(130.0).selected_text(if open { "" } else { shown }).show_ui(ui, |ui| {
            for (l, v) in items {
                if ui.selectable_label(!open && cur == v, crate::i18n::trc("Schriftschnitt", l)).clicked() {
                    (cur, picked) = (v, true);
                }
            }
        });
        if self.always_bold {
            r.response.tip(tr("Zentrales Thema und Hauptthemen sind immer fett"));
        }
        if picked {
            self.italic = cur.1;
            self.settle("italic");
            self.settle("bold");
            if !self.always_bold {
                self.bold = cur.0;
            }
        }
    }

    /// Beispieltext in der gewählten Schrift, höchstens so groß, dass er in den Rahmen passt
    fn preview(&self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.0), Sense::hover());
        let p = ui.painter().with_clip_rect(r);
        let paper = Color32::WHITE;
        p.rect(r, 2.0, paper, Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color), StrokeKind::Inside);
        let color = self.color.as_deref().and_then(parse_hex).unwrap_or(Color32::from_gray(0x24));
        let name = self.font.as_deref().unwrap_or(&self.map_font);
        let family = fonts_rt::family_of(crate::fonts::resolve(name).unwrap_or(crate::fonts::DEFAULT), self.bold);
        let format = egui::TextFormat { font_id: FontId::new(self.size.min(48.0), family), color, italics: self.italic, extra_letter_spacing: self.letters.max(-0.25 * self.size) * self.size.min(48.0) / self.size.max(1.0), ..Default::default() };
        let text = if self.sample.trim().is_empty() { tr("Beispieltext").to_string() } else { crate::more::script_text(&self.sample, self.script).unwrap_or_else(|| self.sample.clone()) };
        let mut job = egui::text::LayoutJob::single_section(text, format);
        job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 16.0);
        let g = p.layout_job(draw::with_caps(ui.ctx(), job, self.caps));
        let at = Rect::from_center_size(r.center(), g.size());
        // Grundlinie links und rechts vom Text, wie in Word
        let y = at.top() + g.rows.first().map_or(at.height() * 0.8, |row| row.pos.y + row.glyphs.first().map_or(at.height() * 0.8, |g| g.pos.y));
        let ink = Stroke::new(1.0, Color32::from_gray(0x24));
        let len = (at.left() - 14.0 - r.left()).min(90.0);
        if len > 8.0 {
            p.hline(r.left() + 2.0..=r.left() + len, y, ink);
            p.hline(r.right() - len..=r.right() - 2.0, y, ink);
        }
        if let (Some(u), Some(row)) = (self.underline, g.rows.first()) {
            let text = row.text();
            let x = |s: &str| at.left() + g.pos_from_cursor(egui::text::CCursor::new(s.chars().count())).left();
            let spans = if u == Underline::Words { draw::word_spans(&text, &x) } else { vec![(at.left(), x(&text))] };
            let size = self.size.min(48.0);
            for (a, b) in spans {
                draw::paint_underline(&mut draw::EguiPen { painter: &p }, u, (a.max(at.left()), b), y + size * 0.16, size, color);
            }
        }
        let size = self.size.min(48.0);
        let end = at.right();
        p.galley(at.min, g, color);
        if let Some(s) = self.strike {
            draw::paint_strike(&mut draw::EguiPen { painter: &p }, s, (at.left(), end), y - size * 0.93, size, color);
        }
    }

    fn paragraph_ui(&mut self, ui: &mut Ui) {
        let w = label_width(ui, &["Ausrichtung:", "Zeilenabstand:"]);
        heading(ui, "Allgemein");
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, w, tr("Ausrichtung:"));
            // verschieden ausgerichtet: leer wie in Word, bis jemand wählt
            let mut to = if self.is_mixed("align") { some("") } else { self.align.clone() };
            choice(ui, "dlg_align", &mut to, &[("Automatisch", None), ("Linksbündig", some("left")), ("Zentriert", some("center")), ("Rechtsbündig", some("right"))]);
            if to != some("") {
                self.align = to;
                self.settle("align");
            }
        });
        section(ui, "Abstand");
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, w, tr("Zeilenabstand:"));
            self.spacing_choice(ui);
            // verschieden: erst die Liste, sonst stünde hier das Maß des ersten Punkts
            if self.is_mixed("value") {
                return;
            }
            ui.add_space(8.0);
            ui.label(tr("Maß:"));
            if syslook::spin(ui, &mut self.spacing, 0.8..=3.0, 0.05, 66.0, |d| d.max_decimals(2)).changed() {
                self.settle("value");
            }
        });
        section(ui, "Größe");
        self.size_rows(ui);
        section(ui, "Vorschau");
        self.paragraph_preview(ui);
    }

    /// Zeilenabstand als Liste wie in Word; „Mehrfach“ steht für jedes andere Maß.
    fn spacing_choice(&mut self, ui: &mut Ui) {
        const STEPS: [(&str, f32); 3] = [("Einfach", 1.0), ("1,5 Zeilen", 1.5), ("Doppelt", 2.0)];
        let open = self.is_mixed("value");
        let is = |s: f32| !open && (self.spacing - s).abs() < 0.01;
        let shown = if open { "" } else { STEPS.iter().find(|s| is(s.1)).map_or("Mehrfach", |s| s.0) };
        let mut to = None;
        syslook::combo("dlg_spacing").width(110.0).selected_text(if open { "" } else { trc("Zeile", shown) }).show_ui(ui, |ui| {
            for (l, v) in STEPS {
                if ui.selectable_label(is(v), trc("Zeile", l)).clicked() {
                    to = Some(v);
                }
            }
            if ui.selectable_label(shown == "Mehrfach", tr("Mehrfach")).clicked() && shown != "Mehrfach" {
                to = Some(1.15);
            }
        });
        if let Some(v) = to {
            self.spacing = v;
            self.settle("value");
        }
    }

    fn size_rows(&mut self, ui: &mut Ui) {
        egui::Grid::new("dlg_size").num_columns(2).spacing(vec2(14.0, 6.0)).min_col_width(110.0).show(ui, |ui| {
            for (key, label, start, range) in [("width", "Textbreite", 160.0, 20.0..=2000.0), ("height", "Mindesthöhe", 40.0, 8.0..=2000.0), ("padding", "Innenrand", 10.0, 0.0..=80.0)] {
                let open = self.is_mixed(key);
                let v = match key {
                    "width" => &mut self.width,
                    "height" => &mut self.height,
                    _ => &mut self.padding,
                };
                if optional(ui, label, v, start, range, open) {
                    self.settle(key);
                }
            }
        });
    }

    /// Ausrichtung und Zeilenabstand an einem kleinen Absatz, davor ein blasser zum Vergleich
    fn paragraph_preview(&self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::hover());
        let p = ui.painter().with_clip_rect(r);
        p.rect(r, 2.0, Color32::WHITE, Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color), StrokeKind::Inside);
        let halign = match self.align.as_deref() {
            Some("center") => egui::Align::Center,
            Some("right") => egui::Align::Max,
            _ => egui::Align::Min,
        };
        let inner = r.shrink2(vec2(22.0, 8.0));
        let mut top = inner.top();
        for (key, n, grey, spacing) in [("Vorhergehender Absatz", 5, 0xB4, 1.0), ("Beispieltext", 14, 0x24, self.spacing)] {
            let color = Color32::from_gray(grey);
            let text = vec![tr(key); n].join(" ");
            let format = egui::TextFormat { font_id: FontId::proportional(9.0), color, line_height: Some(11.0 * spacing), ..Default::default() };
            let mut job = egui::text::LayoutJob::single_section(text, format);
            (job.wrap.max_width, job.halign) = (inner.width(), halign);
            let g = p.layout_job(draw::with_caps(ui.ctx(), job, self.caps));
            let x = match halign {
                egui::Align::Min => inner.left(),
                egui::Align::Center => inner.center().x,
                egui::Align::Max => inner.right(),
            };
            let h = g.size().y;
            p.galley(pos2(x, top), g, color);
            top += h + 2.0;
        }
    }
}

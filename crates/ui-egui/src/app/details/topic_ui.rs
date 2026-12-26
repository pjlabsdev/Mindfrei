//! Seiten „Schriftart“ und „Absatz“.

use super::*;
use crate::app::dialog::label_width;

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

/// Kontrollkästchen mit Zahlenfeld: aus = wie das Design
fn optional(ui: &mut Ui, label: &str, v: &mut Option<f32>, start: f32, range: std::ops::RangeInclusive<f32>) {
    let mut on = v.is_some();
    if ui.sys_checkbox(&mut on, tr(label)).changed() {
        *v = on.then_some(start);
    }
    match v {
        Some(x) => {
            syslook::cm_field(ui, x, range);
        }
        None => {
            ui.label(RichText::new(tr("Automatisch")).weak());
        }
    }
    ui.end_row();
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
                let shown = self.font.clone().unwrap_or_else(|| self.map_font.clone());
                if let Some(f) = ribbon::font_picker(ui, "dlg_font_family", &shown, self.font.is_none(), true, true) {
                    self.font = f;
                }
            });
            below(ui, "Schriftschnitt:", |ui| self.style_choice(ui));
            below(ui, "Schriftgrad:", |ui| {
                // gilt schon beim Tippen, damit ein Klick auf OK die Größe übernimmt
                if let Some(v) = syslook::size_box(ui, (), self.size, syslook::Take::Typing) {
                    self.size = v;
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            below(ui, "Schriftfarbe:", |ui| color_list(app, ui, &mut self.color, "Automatisch"));
            below(ui, "Unterstreichung:", |ui| {
                let name = |on: bool| trc("Zeile", if on { "Einfach" } else { "(ohne)" });
                syslook::combo("dlg_underline").width(130.0).selected_text(name(self.underline)).show_ui(ui, |ui| {
                    for on in [false, true] {
                        ui.selectable_value(&mut self.underline, on, name(on));
                    }
                });
            });
        });
        section(ui, "Effekte");
        // zwei Spalten wie in Word
        egui::Grid::new("dlg_font_effects").num_columns(2).min_col_width(170.0).show(ui, |ui| {
            ui.sys_checkbox(&mut self.strike, tr("Durchgestrichen"));
            // höchstens eins von beiden, wie in Word; in Tabellenzellen gibt es sie nicht
            for (mode, label) in [("super", "Hochgestellt"), ("sub", "Tiefgestellt")] {
                let mut on = self.script == mode;
                let r = ui.gated(self.no_script.map_or(Gate::OPEN, Gate::closed), label, |ui| ui.sys_checkbox(&mut on, tr(label))).inner;
                if r.changed() {
                    self.script = if on { mode } else { "normal" };
                }
                r.tip(tr("Ziffern und + − = ( ) hoch- oder tiefstellen"));
                ui.end_row();
                if mode == "super" {
                    ui.label("");
                }
            }
        });
        section(ui, "Vorschau");
        self.preview(ui);
    }

    /// Schriftschnitt als Liste wie in Word: Standard, Kursiv, Fett, Fett Kursiv
    fn style_choice(&mut self, ui: &mut Ui) {
        const STYLES: [(&str, (bool, bool)); 4] = [("Standard", (false, false)), ("Kursiv", (false, true)), ("Fett", (true, false)), ("Fett Kursiv", (true, true))];
        // Zentrales Thema und Hauptthemen sind immer fett: nur die fetten Schnitte anbieten
        let items: Vec<_> = STYLES.into_iter().filter(|s| s.1.0 || !self.always_bold).collect();
        let mut cur = (self.bold || self.always_bold, self.italic);
        let shown = items.iter().find(|s| s.1 == cur).map_or("–", |s| crate::i18n::trc("Schriftschnitt", s.0));
        let before = cur;
        let r = syslook::combo("dlg_font_style").width(130.0).selected_text(shown).show_ui(ui, |ui| {
            for (l, v) in items {
                ui.selectable_value(&mut cur, v, crate::i18n::trc("Schriftschnitt", l));
            }
        });
        if self.always_bold {
            r.response.tip(tr("Zentrales Thema und Hauptthemen sind immer fett"));
        }
        if cur != before {
            self.italic = cur.1;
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
        let line = |on: bool| if on { Stroke::new(1.2, color) } else { Stroke::NONE };
        let name = self.font.as_deref().unwrap_or(&self.map_font);
        let family = fonts_rt::family_of(crate::fonts::resolve(name).unwrap_or(crate::fonts::DEFAULT), self.bold);
        let format = egui::TextFormat { font_id: FontId::new(self.size.min(48.0), family), color, italics: self.italic, underline: line(self.underline), strikethrough: line(self.strike), ..Default::default() };
        let text = if self.sample.trim().is_empty() { tr("Beispieltext").to_string() } else { crate::more::script_text(&self.sample, self.script).unwrap_or_else(|| self.sample.clone()) };
        let mut job = egui::text::LayoutJob::single_section(text, format);
        job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 16.0);
        let g = p.layout_job(job);
        let at = Rect::from_center_size(r.center(), g.size());
        // Grundlinie links und rechts vom Text, wie in Word
        let y = at.top() + g.rows.first().map_or(at.height() * 0.8, |row| row.pos.y + row.glyphs.first().map_or(at.height() * 0.8, |g| g.pos.y));
        let ink = Stroke::new(1.0, Color32::from_gray(0x24));
        let len = (at.left() - 14.0 - r.left()).min(90.0);
        if len > 8.0 {
            p.hline(r.left() + 2.0..=r.left() + len, y, ink);
            p.hline(r.right() - len..=r.right() - 2.0, y, ink);
        }
        p.galley(at.min, g, color);
    }

    fn paragraph_ui(&mut self, ui: &mut Ui) {
        let w = label_width(ui, &["Ausrichtung:", "Zeilenabstand:"]);
        heading(ui, "Allgemein");
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, w, tr("Ausrichtung:"));
            choice(ui, "dlg_align", &mut self.align, &[("Automatisch", None), ("Linksbündig", some("left")), ("Zentriert", some("center")), ("Rechtsbündig", some("right"))]);
        });
        section(ui, "Abstand");
        syslook::field_row(ui, |ui| {
            syslook::field_label(ui, w, tr("Zeilenabstand:"));
            self.spacing_choice(ui);
            ui.add_space(8.0);
            ui.label(tr("Maß:"));
            syslook::spin(ui, &mut self.spacing, 0.8..=3.0, 0.05, 66.0, |d| d.max_decimals(2));
        });
        section(ui, "Größe");
        self.size_rows(ui);
        section(ui, "Vorschau");
        self.paragraph_preview(ui);
    }

    /// Zeilenabstand als Liste wie in Word; „Mehrfach“ steht für jedes andere Maß.
    fn spacing_choice(&mut self, ui: &mut Ui) {
        const STEPS: [(&str, f32); 3] = [("Einfach", 1.0), ("1,5 Zeilen", 1.5), ("Doppelt", 2.0)];
        let is = |s: f32| (self.spacing - s).abs() < 0.01;
        let shown = STEPS.iter().find(|s| is(s.1)).map_or("Mehrfach", |s| s.0);
        let mut to = None;
        syslook::combo("dlg_spacing").width(110.0).selected_text(trc("Zeile", shown)).show_ui(ui, |ui| {
            for (l, v) in STEPS {
                if ui.selectable_label(is(v), trc("Zeile", l)).clicked() {
                    to = Some(v);
                }
            }
            if ui.selectable_label(shown == "Mehrfach", tr("Mehrfach")).clicked() && shown != "Mehrfach" {
                to = Some(1.15);
            }
        });
        self.spacing = to.unwrap_or(self.spacing);
    }

    fn size_rows(&mut self, ui: &mut Ui) {
        egui::Grid::new("dlg_size").num_columns(2).spacing(vec2(14.0, 6.0)).min_col_width(110.0).show(ui, |ui| {
            optional(ui, "Textbreite", &mut self.width, 160.0, 20.0..=2000.0);
            optional(ui, "Mindesthöhe", &mut self.height, 40.0, 8.0..=2000.0);
            optional(ui, "Innenrand", &mut self.padding, 10.0, 0.0..=80.0);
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
            let g = p.layout_job(job);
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

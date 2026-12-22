//! Seiten „Schriftart“, „Absatz“ und „Thema formatieren“.

use super::topic::Line;
use super::*;

const SHAPES: [(&str, &str); 24] = [
    ("Abgerundet", "rounded"),
    ("Rechteck", "rect"),
    ("Kapsel", "capsule"),
    ("Ellipse", "ellipse"),
    ("Kreis", "circle"),
    ("Raute", "diamond"),
    ("Sechseck", "hexagon"),
    ("Achteck", "octagon"),
    ("Dreieck", "triangle"),
    ("Parallelogramm", "parallelogram"),
    ("Zylinder", "cylinder"),
    ("Pfeil", "arrow"),
    ("Sprechblase", "speech"),
    ("Wolke", "cloud"),
    ("Welle", "wave"),
    ("Blume", "flower"),
    ("Explosion", "burst"),
    ("Herz", "heart"),
    ("Stern", "star"),
    ("Etikett", "tag"),
    ("Laubblatt", "leaf"),
    ("Zettel", "sticky"),
    ("Unterstrichen", "underline"),
    ("Nur Text", "plain"),
];

fn some(s: &str) -> Option<String> {
    Some(s.to_string())
}

fn grid(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::Grid::new(id).num_columns(2).spacing(vec2(14.0, 8.0)).min_col_width(110.0).show(ui, add);
}

/// Kontrollkästchen mit Zahlenfeld: aus = wie das Design
fn optional(ui: &mut Ui, label: &str, v: &mut Option<f32>, start: f32, range: std::ops::RangeInclusive<f32>, unit: &str) {
    let mut on = v.is_some();
    if ui.sys_checkbox(&mut on, tr(label)).changed() {
        *v = on.then_some(start);
    }
    match v {
        Some(x) => {
            ui.add(syslook::number_field(x).range(range).speed(0.5).max_decimals(1).suffix(format!(" {unit}")));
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
            Part::Topic => self.topic_ui(app, ui),
        }
    }

    fn font_ui(&mut self, app: &mut Mindfrei, ui: &mut Ui) {
        grid(ui, "dlg_font", |ui| {
            ui.label(tr("Schriftart:"));
            let shown = self.font.clone().unwrap_or_else(|| self.map_font.clone());
            if let Some(f) = ribbon::font_picker(ui, "dlg_font_family", &shown, self.font.is_none(), true, true) {
                self.font = f;
            }
            ui.end_row();
            ui.label(tr("Schriftschnitt:"));
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.always_bold, |ui| ui.sys_checkbox(&mut self.bold, tr("Fett")))
                    .response
                    .tip(if self.always_bold { tr("Zentrales Thema und Hauptthemen sind immer fett") } else { tr("Fett") });
                ui.sys_checkbox(&mut self.italic, tr("Kursiv"));
            });
            ui.end_row();
            ui.label(tr("Schriftgrad:"));
            ui.horizontal(|ui| {
                // Zahlenfeld statt des Größenfelds im Menüband: übernimmt auch beim Klick auf OK
                let range = crate::model::FONT_PT_MIN..=crate::model::FONT_PT_MAX;
                ui.add(syslook::number_field(&mut self.size).range(range).speed(0.25).custom_formatter(|v, _| crate::i18n::number(v, 1)).suffix(" pt"));
                ui.spacing_mut().combo_width = 0.0;
                syslook::combo("dlg_font_size").width(0.0).selected_text("").show_ui(ui, |ui| {
                    for s in crate::model::FONT_SIZES {
                        ui.selectable_value(&mut self.size, s, format!("{s}"));
                    }
                });
            });
            ui.end_row();
            ui.label(tr("Schriftfarbe:"));
            color_choice(app, ui, &mut self.color, Slot::Text, false);
            ui.end_row();
        });
        heading(ui, "Effekte");
        ui.horizontal(|ui| {
            ui.sys_checkbox(&mut self.underline, tr("Unterstrichen"));
            ui.sys_checkbox(&mut self.strike, tr("Durchgestrichen"));
        });
        // höchstens eins von beiden, wie in Word; in Tabellenzellen gibt es sie nicht
        ui.add_enabled_ui(self.can_script, |ui| {
            ui.horizontal(|ui| {
                for (mode, label) in [("super", "Hochgestellt"), ("sub", "Tiefgestellt")] {
                    let mut on = self.script == mode;
                    if ui.sys_checkbox(&mut on, tr(label)).changed() {
                        self.script = if on { mode } else { "normal" };
                    }
                }
            })
            .response
            .tip(tr("Ziffern und + − = ( ) hoch- oder tiefstellen"));
        });
        heading(ui, "Vorschau");
        self.preview(ui);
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
        p.galley(r.center() - g.size() / 2.0, g, color);
    }

    fn paragraph_ui(&mut self, ui: &mut Ui) {
        grid(ui, "dlg_par", |ui| {
            ui.label(tr("Ausrichtung:"));
            choice(ui, "dlg_align", &mut self.align, &[("Automatisch", None), ("Linksbündig", some("left")), ("Zentriert", some("center")), ("Rechtsbündig", some("right"))]);
            ui.end_row();
            ui.label(tr("Zeilenabstand:"));
            ui.horizontal(|ui| {
                ui.add(syslook::number_field(&mut self.spacing).range(0.8..=3.0).speed(0.01).max_decimals(2));
                for v in mindfrei_core::look::LINE_SPACINGS {
                    if ui.selectable_label((self.spacing - v).abs() < 0.01, crate::i18n::number(f64::from(v), 2)).clicked() {
                        self.spacing = v;
                    }
                }
            });
            ui.end_row();
        });
        heading(ui, "Größe");
        self.size_rows(ui);
    }

    fn size_rows(&mut self, ui: &mut Ui) {
        grid(ui, "dlg_size", |ui| {
            optional(ui, "Textbreite", &mut self.width, 160.0, 20.0..=2000.0, "px");
            optional(ui, "Mindesthöhe", &mut self.height, 40.0, 8.0..=2000.0, "px");
            optional(ui, "Innenrand", &mut self.padding, 10.0, 0.0..=80.0, "px");
        });
    }

    fn topic_ui(&mut self, app: &mut Mindfrei, ui: &mut Ui) {
        let h = (ui.ctx().content_rect().height() - 220.0).max(200.0);
        egui::ScrollArea::vertical().max_height(h).show(ui, |ui| {
            heading(ui, "Form und Füllung");
            grid(ui, "dlg_fill", |ui| {
                ui.label(tr("Form:"));
                let mut items = vec![("Wie das Design", None)];
                items.extend(SHAPES.map(|(l, v)| (l, some(v))));
                choice(ui, "dlg_shape", &mut self.shape, &items);
                ui.end_row();
                ui.label(tr("Füllung:"));
                color_choice(app, ui, &mut self.fill, Slot::Fill, true);
                ui.end_row();
                ui.label(tr("Verlauf:"));
                choice(ui, "dlg_grad", &mut self.gradient, &[("Ohne", None), ("Senkrecht", some("vertical")), ("Waagrecht", some("horizontal")), ("Kreis", some("radial"))]);
                ui.end_row();
                if self.gradient.as_deref().is_some_and(|g| g != "none") {
                    ui.label(tr("Zweite Farbe:"));
                    color_choice(app, ui, &mut self.gradient_to, Slot::Gradient, false);
                    ui.end_row();
                }
                ui.label(tr("Muster:"));
                choice(ui, "dlg_pattern", &mut self.pattern, &[("Ohne", None), ("Streifen", some("stripes")), ("Punkte", some("dots")), ("Gitter", some("grid"))]);
                ui.end_row();
                ui.label("");
                ui.sys_checkbox(&mut self.shadow, tr("Schatten"));
                ui.end_row();
            });
            heading(ui, "Rahmen");
            grid(ui, "dlg_border", |ui| {
                ui.label(tr("Farbe:"));
                color_choice(app, ui, &mut self.border.color, Slot::Border, false);
                ui.end_row();
                line_rows(ui, "dlg_border", &mut self.border);
            });
            if self.has_line {
                heading(ui, "Astlinie");
                grid(ui, "dlg_line", |ui| {
                    line_rows(ui, "dlg_line", &mut self.line);
                    ui.label("");
                    ui.sys_checkbox(&mut self.line.arrow, tr("Pfeil am Ende"));
                    ui.end_row();
                });
            }
            heading(ui, "Größe");
            self.size_rows(ui);
        });
    }
}

fn line_rows(ui: &mut Ui, id: &str, l: &mut Line) {
    optional(ui, "Stärke", &mut l.width, 1.0, 0.0..=20.0, "pt");
    ui.label(tr("Strichart:"));
    choice(ui, id, &mut l.dash, &[("Wie das Design", None), ("Durchgezogen", some("solid")), ("Gestrichelt", some("dashed")), ("Gepunktet", some("dotted"))]);
    ui.end_row();
}

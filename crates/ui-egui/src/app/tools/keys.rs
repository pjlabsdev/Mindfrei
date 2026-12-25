//! Eigene Tastenkürzel aufnehmen und anzeigen.

use super::*;

/// Aufnahme eines eigenen Tastenkürzels
#[derive(Default)]
pub struct KeyRec {
    /// wartet auf die nächste Taste
    pub recording: bool,
    /// aufgenommene Tasten, z. B. „Cmd+Shift+K“
    pub combo: String,
    /// gewählter Befehl (Index in der Befehlsliste)
    pub cmd: Option<usize>,
    /// Suchtext für die Befehlsliste
    pub filter: String,
}

/// „Cmd+Shift+K“ → Umschalttasten und Taste. `Cmd` ist ⌘ auf dem Mac, sonst Strg.
pub fn parse_combo(s: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE;
    let mut key = None;
    for part in s.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part {
            "Cmd" => m |= Modifiers::COMMAND,
            "Shift" => m |= Modifiers::SHIFT,
            "Alt" => m |= Modifiers::ALT,
            "Ctrl" => m |= Modifiers::CTRL,
            k => key = Some(Key::from_name(k)?),
        }
    }
    key.map(|k| (m, k))
}

/// Tasten als Text für [`parse_combo`].
pub fn combo_text(m: Modifiers, k: Key) -> String {
    let mut out = String::new();
    if m.command {
        out.push_str("Cmd+");
    } else if m.ctrl {
        out.push_str("Ctrl+");
    }
    if m.alt {
        out.push_str("Alt+");
    }
    if m.shift {
        out.push_str("Shift+");
    }
    out.push_str(k.name());
    out
}

impl Mindfrei {
    /// Eigene Tastenkürzel ansehen, aufnehmen und entfernen (Fenster „Tastenkürzel“ und Einstellungen).
    pub(in crate::app) fn custom_keys_ui(&mut self, ui: &mut egui::Ui) {
        let names = |id: &str| super::super::chrome::COMMANDS.iter().find(|c| c.1 == id).map_or(id.to_string(), |c| super::super::chrome::command_name(c.0));
        let mut remove = None;
        for (i, (combo, id)) in self.custom_keys.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(combo).strong());
                ui.label(names(id));
                if ui.small_button("✕").tip_icon(crate::i18n::tr("Entfernen")).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.custom_keys.remove(i);
        }
        if self.key_rec.recording {
            // Esc bricht nur die Aufnahme ab
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
                self.key_rec.recording = false;
            }
            // nächste Taste mit Umschalttasten übernehmen
            let got = ui.ctx().input_mut(|i| {
                let mut got = None;
                i.events.retain(|e| match e {
                    &egui::Event::Key { key, pressed: true, modifiers, .. } if got.is_none() && !matches!(key, Key::Escape) => {
                        got = Some(combo_text(modifiers, key));
                        false
                    }
                    _ => true,
                });
                got
            });
            if let Some(c) = got {
                self.key_rec.combo = c;
                self.key_rec.recording = false;
            }
        }
        ui.horizontal_wrapped(|ui| {
            let label = if self.key_rec.recording {
                crate::i18n::tr("Taste drücken …").to_string()
            } else if self.key_rec.combo.is_empty() {
                crate::i18n::tr("Tasten aufnehmen").to_string()
            } else {
                self.key_rec.combo.clone()
            };
            if ui.button(label).clicked() {
                self.key_rec.recording = !self.key_rec.recording;
            }
            ui.add(egui::TextEdit::singleline(&mut self.key_rec.filter).hint_text(crate::i18n::tr("Befehl suchen …")).desired_width(160.0));
            let sel = self.key_rec.cmd.and_then(|i| super::super::chrome::COMMANDS.get(i)).map_or(crate::i18n::tr("Befehl wählen").to_string(), |c| super::super::chrome::command_name(c.0));
            let f = self.key_rec.filter.to_lowercase();
            crate::app::syslook::combo("custom_key_cmd").selected_text(sel).width(220.0).show_ui(ui, |ui| {
                for (i, (label, _)) in super::super::chrome::COMMANDS.iter().enumerate() {
                    let t = super::super::chrome::command_name(label);
                    if f.is_empty() || t.to_lowercase().contains(&f) {
                        ui.selectable_value(&mut self.key_rec.cmd, Some(i), t);
                    }
                }
            }).response.accessible_name(crate::i18n::tr("Befehl"));
            let ok = gate(parse_combo(&self.key_rec.combo).is_some(), "Zuerst auf „Tasten aufnehmen“ klicken und die Tasten drücken").and(self.key_rec.cmd.is_some(), "Zuerst einen Befehl wählen");
            if ui.button_if(ok, "Hinzufügen").clicked() {
                if let Some(c) = self.key_rec.cmd.and_then(|i| super::super::chrome::COMMANDS.get(i)) {
                    let combo = std::mem::take(&mut self.key_rec.combo);
                    self.custom_keys.retain(|k| k.0 != combo);
                    self.custom_keys.push((combo, c.1.to_string()));
                    self.key_rec.cmd = None;
                }
            }
        });
    }
}

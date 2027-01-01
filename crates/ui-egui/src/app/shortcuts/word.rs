//! Weitere Tastenkürzel aus Word: Datei-Kürzel mit F2 und F12, Groß-/Kleinschreibung und die Tasten der
//! Gliederungsansicht; dazu Wiederholen (F4) und die Auswahl mit Umschalt+Pfeil. Die Kürzel vergleichen
//! alle Zusatztasten genau.

use super::*;

/// Zusatztasten der Gliederung: Alt+Umschalt, in Word für Mac ⌃⇧ (dort schreibt ⌥⇧ Sonderzeichen).
pub(in crate::app) const OUTLINE: Modifiers = if cfg!(target_os = "macos") { Modifiers { ctrl: true, shift: true, ..Modifiers::NONE } } else { Modifiers { alt: true, shift: true, ..Modifiers::NONE } };

const DIGITS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];

/// Taste mit genau diesen Zusatztasten verbrauchen.
fn exact(ctx: &egui::Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| exact::take(i, m, k))
}

/// Ziffer der Reihe oben, auch wenn Umschalt daraus ein Zeichen macht („!“ statt 1).
fn digit(ctx: &egui::Context, m: Modifiers, of: &[usize]) -> Option<usize> {
    ctx.input_mut(|i| {
        let mut hit = None;
        i.events.retain(|e| match e {
            egui::Event::Key { key, physical_key, pressed: true, modifiers, .. } if modifiers.matches_exact(m) => {
                let at = DIGITS.iter().position(|d| d == key || Some(*d) == *physical_key).filter(|at| of.contains(&(at + 1)));
                hit = hit.or(at);
                at.is_none()
            }
            _ => true,
        });
        if hit.is_some() {
            // Strg+Alt ist unter Windows zugleich AltGr und schriebe hier „²“
            i.events.retain(|e| !matches!(e, egui::Event::Text(_)));
        }
        hit.map(|at| at + 1)
    })
}

/// Schrift um einen Punkt: Strg+9 größer, Strg+8 kleiner. So heißt es in Word, wo „]“ und „[“ wie auf
/// deutschen Tastaturen nur mit AltGr zu erreichen sind.
pub(in crate::app) fn one_point(ctx: &egui::Context) -> Option<&'static str> {
    digit(ctx, Modifiers::COMMAND, &[8, 9]).map(|n| if n == 9 { "font.biggerPt" } else { "font.smallerPt" })
}

/// Nächste Schreibweise wie mit Umschalt+F3 in Word: klein, Anfang groß, GROSS, wieder klein.
pub(in crate::app) fn next_case(text: &str) -> &'static str {
    // „ß“ bleibt in GROSSBUCHSTABEN stehen und sagt nichts über die Schreibweise
    let mut letters = text.chars().filter(|&c| c.is_uppercase() || c.is_alphabetic() && crate::engine::capital(c) != c);
    let upper = |c: char| c.is_uppercase();
    match letters.next() {
        Some(first) if !upper(first) => "title",
        Some(_) if letters.clone().next().is_some() && letters.all(upper) => "lower",
        _ => "upper",
    }
}

impl Mindfrei {
    /// Kürzel für Datei und Druck. Vor F12 allein prüfen, denn egui übersieht beim Vergleich die Umschalttaste.
    pub(super) fn word_file_keys(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        if exact(ctx, cmd | Modifiers::SHIFT, Key::F12) || exact(ctx, cmd, Key::F2) {
            self.run("file.print");
        }
        if exact(ctx, Modifiers::SHIFT, Key::F12) || exact(ctx, Modifiers::ALT | Modifiers::SHIFT, Key::F2) {
            self.hold_writing(ctx);
            self.save(false);
        }
        if exact(ctx, cmd, Key::F12) || exact(ctx, cmd | Modifiers::ALT, Key::F2) {
            self.request(Pending::Open);
        }
        if exact(ctx, Modifiers::ALT, Key::F8) {
            self.run("macro.manage");
        }
        for (m, id) in [(cmd, "window.next"), (cmd | Modifiers::SHIFT, "window.prev")] {
            if exact(ctx, m, Key::F6) {
                self.run(id);
            }
        }
        // auf dem Mac gehört ⌘W dem Menü der App; sonst schließt es wie in Word die Mindmap, nicht das Programm
        #[cfg(not(any(target_os = "macos", target_arch = "wasm32")))]
        if exact(ctx, cmd, Key::W) || exact(ctx, cmd, Key::F4) {
            self.close_map(ctx);
        }
    }

    /// Formatvorlagen und Zeilenabstand: Strg+Umschalt+N, Strg+Alt+1 und 2, Strg+1, 2 und 5.
    fn word_format_keys(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        if exact(ctx, cmd | Modifiers::SHIFT, Key::N) && self.allowed("format.style.standard") {
            self.exec_sel("format.style", json!({"style": "standard"}));
        }
        if let Some(n) = digit(ctx, cmd | Modifiers::ALT, &[1, 2]) {
            let style = if n == 1 { "title" } else { "heading" };
            if self.allowed(&format!("format.style.{style}")) {
                self.exec_sel("format.style", json!({"style": style}));
            }
        }
        if let Some(id) = one_point(ctx) {
            self.run(id);
        }
        if let Some(n) = digit(ctx, cmd, &[1, 2, 5]) {
            let (value, id) = match n {
                1 => (1.0, "format.lineSpacing.1.0"),
                2 => (2.0, "format.lineSpacing.2.0"),
                _ => (1.5, "format.lineSpacing.1.5"),
            };
            if self.allowed(id) {
                self.exec_sel("node.lineSpacing", json!({"value": value}));
            }
        }
    }

    /// Wiederholen wie in Word: F4 den letzten Schritt, Umschalt+F4 die letzte Suche.
    fn word_repeat_keys(&mut self, ctx: &egui::Context) {
        if exact(ctx, Modifiers::SHIFT, Key::F4) {
            self.find_again();
        }
        if exact(ctx, Modifiers::NONE, Key::F4) {
            self.run("edit.repeat");
        }
    }

    /// Kürzel für die gewählten Punkte; nur aufrufen, wenn nicht geschrieben wird.
    pub(super) fn word_topic_keys(&mut self, ctx: &egui::Context) {
        self.word_format_keys(ctx);
        self.word_repeat_keys(ctx);
        for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
            // mit Strg dazu wächst sie in Word um einen Absatz, und das ist hier ein Punkt
            if exact(ctx, Modifiers::SHIFT, k) || exact(ctx, Modifiers::SHIFT | Modifiers::COMMAND, k) {
                self.extend_selection(k);
            }
        }
        // Anfang und Ende der Map wie Anfang und Ende des Dokuments
        if exact(ctx, Modifiers::COMMAND, Key::Home) {
            self.go_to_edge(false);
        }
        if exact(ctx, Modifiers::COMMAND, Key::End) {
            self.go_to_edge(true);
        }
        if exact(ctx, Modifiers::SHIFT, Key::F3) {
            let mode = next_case(&self.s.map.nodes[self.s.sel].text);
            self.run(&format!("node.case.{mode}"));
        }
        for (k, id) in [
            (Key::ArrowLeft, "node.outdent"),
            (Key::ArrowRight, "node.indent"),
            (Key::ArrowUp, "node.up"),
            (Key::ArrowDown, "node.down"),
        ] {
            if exact(ctx, OUTLINE, k) {
                self.run(id);
            }
        }
        if exact(ctx, OUTLINE, Key::A) {
            let folded = self.s.map.nodes.iter().any(|n| n.alive && n.folded);
            self.run(if folded { "view.expandAll" } else { "view.collapseAll" });
        }
        if let Some(level) = digit(ctx, OUTLINE, &[1, 2, 3, 4, 5, 6, 7, 8, 9]) {
            if self.allowed("view.level.") {
                self.fold_by("view.showLevel", json!({"level": level}));
            }
        }
    }

    /// Den letzten Schritt an den ausgewählten Punkten noch einmal ausführen (F4 in Word).
    pub(in crate::app) fn repeat_step(&mut self) {
        self.commit_edit();
        let ids = self.targets_in_order();
        let before = self.s.revision();
        let mut p = json!({"ids": ids});
        // in einer Tabelle gilt er den Zellen, in denen man jetzt steht
        if let Some((_, a)) = self.cell_range() {
            p["cells"] = json!({"row": a.0, "col": a.1, "rows": a.2 - a.0 + 1, "cols": a.3 - a.1 + 1});
        }
        let Some(v) = self.exec("edit.repeat", p) else { return };
        if self.s.revision() == before {
            return self.no_change(gates::name_of("edit.repeat"), "Der letzte Schritt gilt hier schon");
        }
        self.center_on = Some(self.s.sel);
        let what = crate::i18n::tr_dyn(v["repeated"].as_str().unwrap_or_default()).to_string();
        self.status = crate::i18n::trf("Wiederholt: {}", &[&what]);
    }

    /// Umschalt+Pfeil wie in Word: Der Ausgangspunkt bleibt, die Auswahl wächst in Richtung des
    /// Pfeils. Zurück nimmt sie den letzten Punkt wieder heraus.
    fn extend_selection(&mut self, key: Key) {
        if self.no_topic() {
            return self.navigate(key);
        }
        let start = self.s.sel;
        // inzwischen anders ausgewählt: von hier aus neu beginnen
        if self.multi.len() != self.extended.len() || !self.extended.iter().all(|i| self.multi.contains(i)) {
            self.extended.clear();
        }
        let mut way = std::mem::take(&mut self.extended);
        let kept = self.multi.clone();
        let from = way.last().copied().unwrap_or(start);
        self.s.sel = from;
        self.navigate(key);
        let to = std::mem::replace(&mut self.s.sel, start);
        self.multi = kept;
        let back = way.iter().rev().nth(1).copied().unwrap_or(start);
        if to != from && to == back {
            way.pop();
            self.multi.remove(&from);
        } else if to != from && to != start && !way.contains(&to) {
            way.push(to);
            self.multi.insert(to);
        }
        self.extended = way;
        self.say_selected();
    }
}

#[cfg(test)]
mod tests;

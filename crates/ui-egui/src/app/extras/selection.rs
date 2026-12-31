//! Auswahl, Format übertragen, Links, Kontextmenüs und Übersichtskarte.

use super::*;

const OWN_FORMAT: &str = "Von diesem Punkt stammt das Format. Einen anderen Punkt nehmen.";

/// Quelle eines kopierten Formats; sie darf auf einer anderen Seite liegen als das Ziel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::app) struct FormatOf {
    pub(in crate::app) page: usize,
    pub(in crate::app) id: NodeId,
    /// Ausrichtung ohne eigene Angabe, solange der Punkt zu sehen war
    align: &'static str,
}

impl Mindfrei {
    /// Ausgewählter Punkt plus Mehrfachauswahl, diese immer in derselben Reihenfolge.
    pub(in crate::app) fn targets(&self) -> Vec<NodeId> {
        let mut v = vec![self.s.sel];
        for &m in &self.multi {
            if m != self.s.sel && m < self.s.map.nodes.len() && self.s.map.nodes[m].alive {
                v.push(m);
            }
        }
        v[1..].sort_unstable();
        v
    }

    /// Befehl auf alle markierten Punkte anwenden (ein Schritt im Verlauf).
    pub(in crate::app) fn exec_sel(&mut self, id: &str, params: serde_json::Value) {
        self.try_sel(id, params);
    }

    /// Wie `exec_sel`; Ergebnis: ob er bei mindestens einem Punkt ging.
    pub(in crate::app) fn try_sel(&mut self, id: &str, params: serde_json::Value) -> bool {
        self.commit_edit();
        self.img_live = None;
        if self.table_redirect(id, &params) {
            return true;
        }
        let ids = self.meant(id);
        let ok = self.exec_for(&ids, id, params);
        if ok && id == "node.delete" {
            self.multi.clear();
        }
        ok
    }

    /// Wie `exec_sel`; bleibt dabei alles, wie es ist, sagt ein Hinweis, warum. `name`: Befehl, der
    /// in den Hinweis soll.
    pub(in crate::app) fn exec_sel_or(&mut self, name: &str, id: &str, params: serde_json::Value, why: &str) {
        let before = self.s.revision();
        if self.try_sel(id, params) && self.s.revision() == before {
            self.no_change(gates::name_of(name), why);
        }
    }

    /// Befehl auf bestimmte Punkte anwenden (ein Schritt im Verlauf); Ergebnis: ob er bei
    /// mindestens einem ging.
    pub(in crate::app) fn exec_for(&mut self, ids: &[NodeId], id: &str, params: serde_json::Value) -> bool {
        if let [one] = ids {
            let mut p = params;
            if let Some(o) = p.as_object_mut() {
                o.entry("id").or_insert(json!(one));
            }
            return self.exec(id, p).is_some();
        }
        self.flush_cell();
        self.flush_date();
        let before = self.s.revision();
        let r = self.s.execute_each(ids, id, params);
        self.sync_cell();
        self.s.fix_selection();
        self.sanitize_ids();
        self.run_search();
        match r {
            Ok((n, left)) => {
                // stand der gewählte Wert schon überall, ist auch nichts geändert
                if self.s.quiet || self.s.revision() != before {
                    self.status = if n == 1 { "1 Punkt geändert".into() } else { format!("{n} Punkte geändert") };
                }
                if let Some(e) = left {
                    let (what, why) = notice::split_error(&e);
                    self.left_out(what.unwrap_or(id), ids.len() - n, ids.len(), why);
                }
                true
            }
            Err(e) => {
                self.failed(&e);
                false
            }
        }
    }

    /// Klick mit Strg/Cmd (umschalten) oder Umschalt (Bereich unter Geschwistern).
    pub(in crate::app) fn select_click(&mut self, id: NodeId, cmd: bool, shift: bool) {
        // nach einem Klick ins Leere ist nichts ausgewählt, wozu der Punkt käme
        if self.deselected.take() == Some(self.s.sel) && self.multi.is_empty() {
            self.s.sel = id;
            return;
        }
        if cmd {
            if id == self.s.sel {
                if let Some(&other) = self.multi.iter().next() {
                    self.multi.remove(&other);
                    self.s.sel = other;
                }
            } else if !self.multi.remove(&id) {
                self.multi.insert(self.s.sel);
                self.s.sel = id;
            }
            return;
        }
        if shift {
            let a = self.s.sel;
            if let (Some(pa), Some(pb)) = (self.s.map.nodes[a].parent, self.s.map.nodes[id].parent) {
                if pa == pb {
                    let ch = &self.s.map.nodes[pa].children;
                    let (i, j) = (ch.iter().position(|&c| c == a), ch.iter().position(|&c| c == id));
                    if let (Some(i), Some(j)) = (i, j) {
                        for &c in &ch[i.min(j)..=i.max(j)] {
                            self.multi.insert(c);
                        }
                        self.multi.remove(&id);
                        self.s.sel = id;
                        return;
                    }
                }
            }
            self.multi.insert(self.s.sel);
            self.s.sel = id;
            return;
        }
        self.multi.clear();
        self.s.sel = id;
    }

    /// Ausrichtung eines Punkts ohne eigene Angabe, wie sie gezeichnet wird (siehe `draw::node_inner`).
    pub(super) fn auto_align(&self, id: NodeId) -> &'static str {
        use crate::layout::Dir;
        let centered = match self.last_layout.as_ref().and_then(|l| l.get(id)) {
            Some(p) => p.depth <= 1 || matches!(p.dir, Dir::Free | Dir::Down | Dir::Up | Dir::Spine),
            None => self.s.map.depth(id) <= 1,
        };
        if centered { "center" } else { "left" }
    }

    /// Das Format von `id` auf der offenen Seite aufnehmen.
    pub(in crate::app) fn format_of(&self, id: NodeId) -> FormatOf {
        FormatOf { page: self.s.map.page_index, id, align: self.auto_align(id) }
    }

    /// Angaben für `format.copyFrom`: Aussehen von `from` auf `id` übertragen.
    fn format_from(&self, from: FormatOf, id: NodeId) -> serde_json::Value {
        // automatische Astfarben so, wie sie gerade zu sehen sind
        let colors = |t: &crate::theme::Theme| t.branches.iter().map(|&c| crate::theme::to_hex(c)).collect::<Vec<String>>();
        let (here, palette) = (self.s.map.page_index, colors(self.theme()));
        if from.page == here {
            return json!({"id": id, "from": from.id, "palette": palette, "fromAuto": self.auto_align(from.id), "toAuto": self.auto_align(id)});
        }
        let there = self.s.map.page(from.page).map(|m| colors(self.theme_of(m)));
        json!({"id": id, "from": from.id, "page": from.page, "palette": palette, "fromPalette": there, "fromAuto": from.align, "toAuto": self.auto_align(id)})
    }

    fn is_source(&self, from: FormatOf, id: NodeId) -> bool {
        (from.page, from.id) == (self.s.map.page_index, id)
    }

    /// „Format einfügen“: das kopierte Aussehen auf alle ausgewählten Punkte, ein Schritt im Verlauf.
    pub(in crate::app) fn paste_format(&mut self, from: FormatOf) {
        let ids: Vec<NodeId> = self.targets().into_iter().filter(|&i| !self.is_source(from, i)).collect();
        if ids.is_empty() {
            return self.no_change(gates::name_of("format.paste"), OWN_FORMAT);
        }
        let steps = ids.into_iter().map(|i| ("format.copyFrom", self.format_from(from, i))).collect();
        self.run_steps("format.paste", steps);
    }

    /// Klick bei aktivem Pinsel oder „Link zu Punkt“.
    pub(in crate::app) fn pick_click(&mut self, id: NodeId) -> bool {
        if let Some(from) = self.painter_from {
            if !self.painter_sticky {
                self.painter_from = None;
            }
            if self.is_source(from, id) {
                self.no_change(gates::name_of("format.painter"), OWN_FORMAT);
            } else {
                self.exec("format.copyFrom", self.format_from(from, id));
            }
            return true;
        }
        if let Some((page, src)) = self.link_pick.take() {
            let here = self.s.map.page_index;
            if page != here {
                // zurück zum Punkt mit dem Link, dann steht er vor Augen
                if self.go_to_page(page, src) && self.exec("node.linkTo", json!({"id": src, "target": id, "page": here})).is_some() {
                    self.status = crate::i18n::tr("Link zum Punkt gesetzt – ein Klick auf das Link-Zeichen springt hin").into();
                }
                return true;
            }
            if src == id {
                self.refuse(gates::name_of("node.linkPick"), "Ein Punkt kann nicht auf sich selbst zeigen. Einen anderen Punkt anklicken.");
            } else if self.exec("node.linkTo", json!({"id": src, "target": id})).is_some() {
                self.status = crate::i18n::tr("Link zum Punkt gesetzt – ein Klick auf das Link-Zeichen springt hin").into();
            }
            self.s.sel = src;
            return true;
        }
        false
    }

    /// Link eines Punkts öffnen: Punkte der Map anspringen, Adressen im Browser, Dateien im System.
    pub(in crate::app) fn follow_link(&mut self, ctx: &egui::Context, id: NodeId) {
        use mindfrei_core::links::{resolve, LinkTarget};
        const OPEN: Option<&str> = Some("Link öffnen");
        let Some(l) = self.s.map.nodes.get(id).and_then(|n| n.link.clone()) else { return self.refuse(OPEN, gates::NO_LINK) };
        let base = self.s.folder();
        match resolve(&l, base.as_deref()) {
            Some(LinkTarget::Topic(uid)) => {
                if !self.jump_to_uid(&uid) {
                    self.refuse(OPEN, "Der verlinkte Punkt ist nicht mehr in der Map");
                }
            }
            Some(LinkTarget::Url(u)) if mindfrei_core::links::is_command_url(&u) => self.risky = Some(risky::RiskyLink::Url(u)),
            Some(LinkTarget::Url(u)) => {
                self.status = crate::i18n::trf("Link geöffnet: {}", &[&u]);
                ctx.open_url(egui::OpenUrl::new_tab(u));
            }
            Some(LinkTarget::File(p)) if p.exists() => {
                #[cfg(not(target_arch = "wasm32"))]
                self.open_with_care(p);
            }
            Some(LinkTarget::File(p)) => self.refuse(OPEN, &crate::i18n::trf("Datei nicht gefunden: {}", &[&p.display()])),
            None => self.refuse(OPEN, gates::NO_LINK),
        }
    }

    /// Übersichtskarte unten rechts; Klicken/Ziehen verschiebt die Ansicht.
    pub(in crate::app) fn minimap(&mut self, ui: &mut Ui, area: Rect, layout: &Layout, theme: &Theme) {
        let k = Tok::of(theme);
        let b = layout.bounds;
        let mm = Rect::from_min_size(area.right_bottom() - vec2(226.0, 166.0), vec2(210.0, 150.0));
        let s = ((mm.width() - 12.0) / b.w.max(1.0)).min((mm.height() - 12.0) / b.h.max(1.0));
        let off = mm.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * s;
        let p = ui.painter();
        p.rect_filled(mm, 8.0, k.card.gamma_multiply(0.94));
        p.rect_stroke(mm, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
        for pl in &layout.placed {
            // Esc beim neuen Thema nimmt es in diesem Bild zurück, die Anordnung kennt es noch
            if !self.s.map.nodes.get(pl.id).is_some_and(|n| n.alive) {
                continue;
            }
            let r = Rect::from_min_size(off + vec2(pl.rect.x, pl.rect.y) * s, vec2(pl.rect.w, pl.rect.h) * s);
            let col = if pl.depth == 0 { theme.root_fill } else { draw::branch_color(&self.s.map, theme, pl.id) };
            p.rect_filled(r.expand(0.5), 1.0, col.gamma_multiply(if pl.depth >= 2 { 0.55 } else { 1.0 }));
        }
        // sichtbarer Ausschnitt
        let z = self.zoom;
        let origin = area.center() + self.pan;
        let w0 = (area.min - origin) / z;
        let w1 = (area.max - origin) / z;
        let vr = Rect::from_min_max(off + w0 * s, off + w1 * s).intersect(mm);
        p.rect_stroke(vr, 2.0, Stroke::new(1.5, k.accent), StrokeKind::Outside);
        let resp = ui.interact(mm, ui.scope_id().with("pj_minimap"), Sense::CLICK | Sense::DRAG).means(|| crate::i18n::tr("Übersichtskarte").into());
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
            let world = (pos - off) / s;
            self.pan = -world * z;
        }
    }
}

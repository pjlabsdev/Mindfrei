//! Mehrfachauswahl, Format übertragen, Kontextmenü, Übersichtskarte, Drag & Drop,
//! Absturzsicherung und die zusätzlichen Felder der Seitenleiste.

use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

/// Ordner für Wiederherstellungsdateien (wie die Craft-Apps: plattformüblicher Datenordner).
pub fn data_dir() -> Option<PathBuf> {
    data_dir_named("Mindfrei")
}

fn data_dir_named(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support").join(name))
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|h| PathBuf::from(h).join(name))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|d| d.join(name))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        None
    }
}

/// Bis 0.4.0 hieß die App PJmind: Einstellungen und Wiederherstellung einmalig in den neuen Ordner umziehen.
/// Vor dem Start von eframe aufrufen, damit es die Einstellungen schon am neuen Ort findet.
pub fn migrate_from_pjmind() {
    #[allow(unused_mut)]
    let mut pairs = vec![(data_dir_named("PJmind"), data_dir())];
    #[cfg(not(target_arch = "wasm32"))]
    pairs.push((eframe::storage_dir("PJmind"), eframe::storage_dir("Mindfrei")));
    for (old, new) in pairs {
        if let (Some(old), Some(new)) = (old, new) {
            if old != new && old.is_dir() && !new.exists() {
                if let Some(parent) = new.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::rename(&old, &new);
            }
        }
    }
}

/// Sicherung dieser Instanz: eigene Dateien je Prozess, damit zwei offene Fenster sich nicht überschreiben.
fn recovery_paths() -> Option<(PathBuf, PathBuf)> {
    let d = data_dir()?.join("Wiederherstellung");
    let pid = std::process::id();
    Some((d.join(format!("sitzung-{pid}.mm")), d.join(format!("sitzung-{pid}.txt"))))
}

/// Läuft der Prozess noch? (nach einem Absturz ist er weg, auch wenn das Lebenszeichen frisch ist)
fn process_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(windows)]
    {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        false
    }
}

fn lock_path(mm: &std::path::Path) -> PathBuf {
    mm.with_extension("lebt")
}

/// Sicherungen, deren Instanz nicht mehr läuft (Lebenszeichen älter als 2 Minuten), neueste zuerst.
fn orphaned_backups() -> Vec<PathBuf> {
    let Some(d) = data_dir().map(|d| d.join("Wiederherstellung")) else { return Vec::new() };
    let Ok(rd) = std::fs::read_dir(&d) else { return Vec::new() };
    let now = std::time::SystemTime::now();
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "mm"))
        .filter(|p| {
            // eigene Sicherung nie anbieten; fremde nur, wenn deren Prozess nicht mehr läuft
            let pid = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.strip_prefix("sitzung-")).and_then(|s| s.parse::<u32>().ok());
            if pid == Some(std::process::id()) {
                return false;
            }
            let fresh = std::fs::metadata(lock_path(p))
                .and_then(|m| m.modified())
                .is_ok_and(|t| now.duration_since(t).map(|d| d.as_secs() < 120).unwrap_or(true));
            match pid {
                Some(pid) if pid > 0 => !process_alive(pid),
                _ => !fresh,
            }
        })
        .filter_map(|p| Some((std::fs::metadata(&p).and_then(|m| m.modified()).ok()?, p)))
        .collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    v.into_iter().map(|(_, p)| p).collect()
}

const IMAGE_EXT: [&str; 7] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif"];
const MAP_EXT: [&str; 11] = ["mm", "emmx", "xmind", "mmap", "itmz", "smmx", "mindnode", "mup", "opml", "md", "txt"];

impl Mindfrei {
    /// Ausgewählter Punkt plus Mehrfachauswahl.
    pub(super) fn targets(&self) -> Vec<NodeId> {
        let mut v = vec![self.s.sel];
        for &m in &self.multi {
            if m != self.s.sel && m < self.s.map.nodes.len() && self.s.map.nodes[m].alive {
                v.push(m);
            }
        }
        v
    }

    /// Befehl auf alle markierten Punkte anwenden (ein Schritt im Verlauf).
    pub(super) fn exec_sel(&mut self, id: &str, params: serde_json::Value) {
        self.commit_edit();
        if self.multi.is_empty() {
            let mut p = params;
            if let Some(o) = p.as_object_mut() {
                o.entry("id").or_insert(json!(self.s.sel));
            }
            self.exec(id, p);
            return;
        }
        let mut ids = self.targets();
        if id == "node.delete" {
            // nur die obersten löschen – Unterpunkte gehen mit
            let all = ids.clone();
            ids.retain(|&i| !all.iter().any(|&a| a != i && self.s.map.is_ancestor(a, i)));
        }
        match self.s.execute_many(&ids, id, params) {
            Ok(n) => {
                self.status = format!("{n} Punkte geändert");
                if id == "node.delete" {
                    self.multi.clear();
                    self.s.fix_selection();
                }
                self.run_search();
            }
            Err(e) => self.status = e,
        }
    }

    /// Klick mit Strg/Cmd (umschalten) oder Umschalt (Bereich unter Geschwistern).
    pub(super) fn select_click(&mut self, id: NodeId, cmd: bool, shift: bool) {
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
    fn auto_align(&self, id: NodeId) -> &'static str {
        use crate::layout::Dir;
        let centered = match self.last_layout.as_ref().and_then(|l| l.get(id)) {
            Some(p) => p.depth <= 1 || matches!(p.dir, Dir::Free | Dir::Down | Dir::Up | Dir::Spine),
            None => self.s.map.depth(id) <= 1,
        };
        if centered { "center" } else { "left" }
    }

    /// Aussehen von `from` auf `id` übertragen (Pinsel, „Format einfügen“).
    pub(super) fn apply_format(&mut self, from: NodeId, id: NodeId) {
        if from == id {
            return;
        }
        // automatische Astfarben so, wie sie gerade zu sehen sind
        let palette: Vec<String> = self.theme().branches.iter().map(|&c| crate::theme::to_hex(c)).collect();
        let (fa, ta) = (self.auto_align(from), self.auto_align(id));
        self.exec("format.copyFrom", json!({"id": id, "from": from, "palette": palette, "fromAuto": fa, "toAuto": ta}));
    }

    /// Klick bei aktivem Pinsel oder „Link zu Punkt“.
    pub(super) fn pick_click(&mut self, id: NodeId) -> bool {
        if let Some(from) = self.painter_from {
            if !self.painter_sticky {
                self.painter_from = None;
            }
            self.apply_format(from, id);
            return true;
        }
        if let Some(src) = self.link_pick.take() {
            if src != id {
                self.exec("node.linkTo", json!({"id": src, "target": id}));
                self.status = "Link zum Punkt gesetzt – ⌘/Strg-Klick springt hin".into();
            }
            self.s.sel = src;
            return true;
        }
        false
    }

    /// ⌘/Strg-Klick auf einen Punkt mit Link: interne Links springen, sonst öffnen.
    pub(super) fn follow_link(&mut self, ctx: &egui::Context, id: NodeId) {
        let Some(l) = self.s.map.nodes[id].link.clone() else { return };
        if let Some(uid) = l.strip_prefix('#') {
            if let Some(t) = self.s.map.nodes.iter().position(|n| n.alive && n.uid == uid) {
                self.reveal(t);
                self.s.sel = t;
                self.center_on = Some(t);
                return;
            }
        }
        let url = if l.contains("://") || l.starts_with("mailto:") { l } else { format!("file://{l}") };
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }

    pub(super) fn context_menu_node(&mut self, ui: &mut Ui) {
        let k = Tok::of(self.theme());
        let one = self.multi.is_empty();
        if ui.button(crate::i18n::tr("Unterpunkt einfügen")).clicked() {
            self.add_child();
            ui.close();
        }
        if ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Nachbarpunkt einfügen"))).clicked() {
            self.add_sibling();
            ui.close();
        }
        if ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Text bearbeiten"))).clicked() {
            self.start_edit(self.s.sel, false, None);
            ui.close();
        }
        ui.separator();
        for (label, id) in [("Ausschneiden", "edit.cut"), ("Kopieren", "edit.copy"), ("Einfügen", "edit.paste"), ("Duplizieren", "edit.duplicate")] {
            if ui.add_enabled(one || id == "edit.paste", egui::Button::new(crate::i18n::tr(label))).clicked() {
                self.run(id);
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button(crate::i18n::trc("Register", "Einfügen"), |ui| {
            for (label, id) in [
                ("Notiz", "node.note"),
                ("Link", "node.link"),
                ("Link zu Punkt …", "node.linkPick"),
                ("Bild …", "node.imagePick"),
                ("Kommentar", "node.commentEdit"),
                ("Callout", "node.callout"),
                ("Aufgabe", "node.taskEdit"),
                ("Tags", "node.tagsEdit"),
                ("Beziehung", "arrow.start"),
                ("Umrandung", "node.boundary"),
                ("Zusammenfassung", "node.summary"),
            ] {
                if ui.button(crate::i18n::tr(label)).clicked() {
                    self.run(id);
                    ui.close();
                }
            }
        });
        ui.menu_button(crate::i18n::tr("Symbol"), |ui| {
            for g in mindfrei_core::model::ICON_GROUPS {
                ui.menu_button(crate::i18n::tr(g.title), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(9.0 * 23.0);
                        for (name, _) in g.icons {
                            let (r, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                            ribbon::paint_fill(ui, r, 4.0, &resp, &k, false, true);
                            draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, r.center(), 15.0);
                            if resp.on_hover_text(ribbon::icon_label(name)).clicked() {
                                self.exec_sel("node.icon", json!({"icon": name}));
                            }
                        }
                    });
                });
            }
        });
        ui.menu_button(crate::i18n::tr("Markierung"), |ui| {
            for (name, col) in MARKERS {
                if ui.button(crate::i18n::tr(name)).clicked() {
                    self.exec_sel("format.marker", json!({"color": col}));
                    ui.close();
                }
            }
        });
        if ui.button(crate::i18n::tr("Format übertragen")).clicked() {
            self.painter_from = Some(self.s.sel);
            self.painter_sticky = false;
            ui.close();
        }
        if self.s.map.nodes[self.s.sel].offset.is_some() && ui.button(crate::i18n::tr("Lage zurücksetzen")).clicked() {
            self.exec("node.resetPosition", serde_json::json!({}));
            ui.close();
        }
        if self.s.map.nodes[self.s.sel].bend.is_some() && ui.button(crate::i18n::tr("Linienform zurücksetzen")).clicked() {
            self.exec("line.reset", serde_json::json!({}));
            ui.close();
        }
        ui.separator();
        if ui.add_enabled(one, egui::Button::new(crate::i18n::tr("Fokus auf diesen Teilbaum"))).clicked() {
            self.view_root = Some(self.s.sel);
            self.fit_next = true;
            ui.close();
        }
        if ui.add_enabled(one && self.s.sel != self.s.map.root, egui::Button::new(crate::i18n::tr("Als freies Thema lösen"))).clicked() {
            self.run("node.detach");
            ui.close();
        }
        ui.separator();
        let n = self.targets().len();
        let label = if n > 1 { crate::i18n::trf("{} Punkte löschen", &[&n]) } else { crate::i18n::tr("Löschen").into() };
        if ui.add_enabled(self.s.sel != self.s.map.root || n > 1, egui::Button::new(RichText::new(label).color(Color32::from_rgb(0xC4, 0x2B, 0x1C)))).clicked() {
            self.delete_selected();
            ui.close();
        }
    }

    pub(super) fn context_menu_canvas(&mut self, ui: &mut Ui, world: (f32, f32)) {
        if ui.button(crate::i18n::tr("Freies Thema hier")).clicked() {
            let rp = self.last_layout.as_ref().and_then(|l| l.get(self.s.map.root)).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
            if let Some(v) = self.exec("node.addFloating", json!({"x": world.0 - rp.0, "y": world.1 - rp.1})) {
                let id = v["id"].as_u64().unwrap_or(0) as usize;
                self.start_edit(id, true, None);
            }
            ui.close();
        }
        if ui.button(crate::i18n::tr("Einfügen")).clicked() {
            self.run("edit.paste");
            ui.close();
        }
        ui.separator();
        for (label, id) in [("Einpassen", "view.fit"), ("Alles einklappen", "view.collapseAll"), ("Alles ausklappen", "view.expandAll"), ("Übersichtskarte ein/aus", "view.minimap"), ("Zen-Modus", "view.zen")] {
            if ui.button(crate::i18n::tr(label)).clicked() {
                self.run(id);
                ui.close();
            }
        }
        ui.separator();
        ui.menu_button(crate::i18n::tr("Anordnung"), |ui| {
            for k in LayoutKind::ALL {
                if ui.radio(self.s.map.style.layout == k, crate::i18n::tr(k.label())).clicked() {
                    self.set_layout(k);
                    ui.close();
                }
            }
        });
        ui.menu_button(crate::i18n::tr("Design"), |ui| {
            for d in crate::theme::designs() {
                if ui.button(crate::i18n::tr(d.name)).clicked() {
                    self.exec("style.design", json!({"name": d.name}));
                    ui.close();
                }
            }
        });
    }

    /// Übersichtskarte unten rechts; Klicken/Ziehen verschiebt die Ansicht.
    pub(super) fn minimap(&mut self, ui: &mut Ui, area: Rect, layout: &Layout, theme: &Theme) {
        let k = Tok::of(theme);
        let b = layout.bounds;
        let mm = Rect::from_min_size(area.right_bottom() - vec2(226.0, 166.0), vec2(210.0, 150.0));
        let s = ((mm.width() - 12.0) / b.w.max(1.0)).min((mm.height() - 12.0) / b.h.max(1.0));
        let off = mm.center() - vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * s;
        let p = ui.painter();
        p.rect_filled(mm, 8.0, k.card.gamma_multiply(0.94));
        p.rect_stroke(mm, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
        for pl in &layout.placed {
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
        let resp = ui.interact(mm, ui.scope_id().with("pj_minimap"), Sense::click_and_drag());
        if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
            let world = (pos - off) / s;
            self.pan = -world * z;
        }
    }

    /// Dateien aus dem Finder/Explorer: Bilder auf Punkte, Mindmaps öffnen, sonst als Anhang.
    pub(super) fn handle_drops(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if files.is_empty() {
            return;
        }
        let pos = ctx.input(|i| i.pointer.hover_pos());
        let target = pos.and_then(|p| {
            let l = self.last_layout.as_ref()?;
            let area = self.canvas_rect?;
            let origin = area.center() + self.pan;
            let w = (p - origin) / self.zoom;
            l.hit(w.x, w.y)
        });
        for f in files {
            let path = f.path().to_path_buf();
            if path.as_os_str().is_empty() {
                continue;
            }
            let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let p = path.to_string_lossy().to_string();
            if IMAGE_EXT.contains(&ext.as_str()) {
                let id = target.unwrap_or(self.s.sel);
                self.exec("node.image", json!({"id": id, "file": p}));
                self.s.sel = id;
            } else if target.is_none() && MAP_EXT.contains(&ext.as_str()) {
                self.request(Pending::OpenPath(p));
            } else {
                let id = target.unwrap_or(self.s.sel);
                // Anhang: Link auf die Datei, Text bleibt
                self.exec("node.set", json!({"id": id, "link": p}));
                self.exec("node.icon", json!({"id": id, "icon": "attach"}));
                self.s.sel = id;
            }
        }
    }

    /// Minütliche Sicherungskopie; beim Speichern bzw. Beenden ohne Änderungen wird sie gelöscht.
    pub(super) fn backup_tick(&mut self, ctx: &egui::Context) {
        let Some((mm, meta)) = recovery_paths() else { return };
        let now = ctx.input(|i| i.time);
        // auch ohne Mausbewegung rechtzeitig sichern (egui zeichnet im Leerlauf nicht neu)
        if self.s.dirty {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((self.backup_secs as f64 - (now - self.last_backup)).clamp(1.0, 900.0)));
        }
        // Lebenszeichen, solange eine Sicherung existiert
        if self.backup_written && now - self.last_heartbeat > 30.0 {
            self.last_heartbeat = now;
            let _ = std::fs::write(lock_path(&mm), std::process::id().to_string());
        }
        if !self.s.dirty {
            if self.backup_written {
                let _ = std::fs::remove_file(&mm);
                let _ = std::fs::remove_file(&meta);
                let _ = std::fs::remove_file(lock_path(&mm));
                self.backup_written = false;
            }
            return;
        }
        if now - self.last_backup < self.backup_secs as f64 {
            return;
        }
        self.last_backup = now;
        if let Some(dir) = mm.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = mm.with_extension("tmp");
        if self.s.file_bytes().is_ok_and(|b| std::fs::write(&tmp, b).is_ok()) && std::fs::rename(&tmp, &mm).is_ok() {
            let orig = self.s.path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let _ = std::fs::write(&meta, orig);
            self.backup_written = true;
        }
    }

    /// Vor dem Neustart nach einem Update: Änderungen ohne Rückfrage sichern. Hat die Mindmap
    /// eine Datei, wird sie dort gespeichert; sonst landet sie als Sicherung ohne Lebenszeichen
    /// im Wiederherstellungsordner, und die neue Version bietet sie beim Start an.
    pub(super) fn keep_changes_for_restart(&mut self) -> bool {
        if !self.commit_document_edits() {
            return false;
        }
        if !self.s.dirty {
            return true;
        }
        // Eine wiederhergestellte Map darf vor dem ausdrücklichen Speichern
        // auch bei einem Update die ursprüngliche Datei nicht überschreiben.
        if self.s.path.is_some() && self.recovery_file.is_none() {
            return self.save(false);
        }
        let mm = if let Some(backup) = self.recovery_file.clone() {
            // Die bereits wiederhergestellte Sicherung aktualisieren; ihre Begleitdatei
            // verweist weiter auf das noch unberührte Original.
            backup
        } else {
            let Some(d) = data_dir().map(|d| d.join("Wiederherstellung")) else { return false };
            if std::fs::create_dir_all(&d).is_err() {
                return false;
            }
            // eigener Name je Prozess (zwei Fenster können gleichzeitig neu starten); ohne „sitzung-<pid>“
            // gilt sie nicht als Sicherung einer laufenden Instanz, sondern wird beim Start angeboten
            let backup = d.join(format!("nach-update-{}.mm", std::process::id()));
            if std::fs::write(backup.with_extension("txt"), "").is_err() {
                return false;
            }
            backup
        };
        // Eine Kopie schreiben (mit demselben Kennwortschutz), ohne Pfad oder Änderungsstatus
        // des geöffneten Dokuments zu verändern, falls der Neustart anschließend scheitert.
        let mut copy = Session::new(self.s.map.clone());
        copy.password = self.s.password.clone();
        if copy.save_to(mm.clone()).is_err() {
            return false;
        }
        let _ = std::fs::remove_file(lock_path(&mm));
        // die eigene minütliche Sicherung wäre doppelt
        if self.backup_written {
            if let Some((own, _)) = recovery_paths() {
                Self::remove_backup(&own);
            }
            self.backup_written = false;
        }
        true
    }

    /// Beim Start: gibt es eine Sicherung aus einer abgebrochenen Sitzung?
    pub(super) fn check_recovery(&mut self) {
        // auch die Datei älterer Versionen berücksichtigen
        if let Some(d) = data_dir().map(|d| d.join("Wiederherstellung")) {
            let old = d.join("letzte-sitzung.mm");
            if old.exists() {
                let _ = std::fs::rename(&old, d.join("sitzung-0.mm"));
                let _ = std::fs::rename(d.join("letzte-sitzung.txt"), d.join("sitzung-0.txt"));
            }
        }
        if let Some(mm) = orphaned_backups().into_iter().next() {
            let orig = std::fs::read_to_string(mm.with_extension("txt")).unwrap_or_default();
            self.recovery = Some(orig);
            self.recovery_file = Some(mm);
        }
    }

    pub(super) fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(orig) = self.recovery.clone() else { return };
        use super::dialog::{Dialog, Role};
        let error = self.dialog_error.clone();
        let r = Dialog::new(crate::i18n::tr("Dokumentwiederherstellung"))
            .width(380.0)
            .button("Wiederherstellen", Role::Default)
            .button("Verwerfen", Role::Plain)
            .button("Später", Role::Cancel)
            .show(ctx, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Mindfrei wurde zuletzt mit ungespeicherten Änderungen beendet.")).strong());
                if !orig.is_empty() {
                    super::dialog::hint(ui, &crate::i18n::trf("Datei: {}", &[&orig]));
                }
                super::dialog::hint(ui, crate::i18n::tr("Mit „Später“ bleibt die Sicherung bis zum nächsten Start erhalten."));
                if let Some(e) = &error {
                    ui.add_space(4.0);
                    let red = if ui.visuals().dark_mode { Color32::from_rgb(255, 153, 153) } else { Color32::from_rgb(164, 38, 44) };
                    ui.add(egui::Label::new(RichText::new(e).color(red)).wrap());
                }
            });
        let choice = if r.cancel {
            Some(Decision::Cancel)
        } else if r.is("Wiederherstellen") {
            Some(Decision::Accept)
        } else if r.is("Verwerfen") {
            Some(Decision::Discard)
        } else {
            None
        };
        if let Some(c) = choice {
            self.resolve_recovery(c);
        }
    }

    /// Wiederherstellen lässt die Sicherung liegen, bis die Map ausdrücklich gespeichert ist
    /// (bis dahin kein AutoSpeichern aufs Original). Scheitert das Lesen, bleibt die Rückfrage
    /// mit der Fehlermeldung offen und die Sicherung erhalten.
    pub(super) fn resolve_recovery(&mut self, choice: Decision) {
        let Some(orig) = self.recovery.clone() else { return };
        let Some(mm) = self.recovery_file.clone() else {
            self.recovery = None;
            return;
        };
        match choice {
            Decision::Accept => {
                let bytes = match std::fs::read(&mm) {
                    Ok(b) => b,
                    Err(e) => {
                        self.dialog_error = Some(crate::i18n::trf("Wiederherstellung fehlgeschlagen: {}", &[&e.to_string()]));
                        return;
                    }
                };
                match Session::from_bytes(&bytes, None) {
                    Ok(s) => self.restored(s, &orig),
                    // Sicherung einer geschützten Datei: nach dem Kennwort fragen (Inhalt bleibt im Speicher)
                    Err(e) if e == crate::crypt::NEEDS_PASSWORD => self.password_dlg = Some(super::protect::PasswordDlg::new(super::protect::PwKind::Recover { bytes, orig: orig.clone() })),
                    Err(e) => {
                        self.dialog_error = Some(crate::i18n::trf("Wiederherstellung fehlgeschlagen: {}", &[&e]));
                        return;
                    }
                }
            }
            Decision::Discard => {
                Self::remove_backup(&mm);
                self.recovery_file = None;
            }
            // Sicherung behalten und beim nächsten Start wieder fragen
            Decision::Cancel => self.recovery_file = None,
        }
        self.recovery = None;
        self.dialog_error = None;
    }

    fn remove_backup(mm: &std::path::Path) {
        let _ = std::fs::remove_file(mm);
        let _ = std::fs::remove_file(mm.with_extension("txt"));
        let _ = std::fs::remove_file(lock_path(mm));
    }

    /// Nur nach erfolgreichem Speichern oder bestätigtem Dokumentwechsel aufrufen:
    /// eine wiederhergestellte Sicherung und die eigene Sitzungssicherung sind dann überholt.
    pub(super) fn clear_saved_backups(&mut self) {
        if self.recovery.is_none() {
            if let Some(mm) = self.recovery_file.take() {
                if self.s.path.as_ref() != Some(&mm) {
                    Self::remove_backup(&mm);
                }
            }
        }
        if self.backup_written {
            if let Some((mm, _)) = recovery_paths() {
                if self.s.path.as_ref() != Some(&mm) {
                    Self::remove_backup(&mm);
                }
            }
            self.backup_written = false;
        }
    }

    pub(super) fn restored(&mut self, s: Session, orig: &str) {
        self.s = s;
        self.s.path = if orig.is_empty() { None } else { Some(PathBuf::from(orig)) };
        self.s.dirty = true;
        self.after_document_change();
        self.status = "Wiederhergestellt – bitte speichern".into();
    }

    /// Schrift, Bild, Callout, Kommentare, interner Link – in der Seitenleiste.
    pub(super) fn inspector_more(&mut self, ui: &mut Ui, id: NodeId) {
        let head = |ui: &mut Ui, t: &str| {
            ui.add_space(8.0);
            ui.separator();
            ui.label(RichText::new(crate::i18n::tr(t)).strong());
        };
        let n = self.s.map.nodes[id].clone();

        head(ui, "Schrift");
        ui.horizontal(|ui| {
            // Größe in Punkt; ändert sich nur durch Eingabe (kein Einrasten beim bloßen Anzeigen)
            let depth = self.s.map.depth(id);
            let pt0 = crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0);
            let mut pt = (pt0 * 2.0).round() / 2.0;
            let r = ui.add(egui::DragValue::new(&mut pt).range(6.0..=96.0).speed(0.5).max_decimals(1).suffix(" pt"));
            if (r.drag_stopped() || (r.changed() && !r.dragged())) && (pt - pt0).abs() > 0.01 {
                self.exec_sel("node.font", json!({"size": pt}));
            }
            let mut it = n.italic;
            if ui.toggle_value(&mut it, RichText::new(crate::i18n::tr("K")).italics()).on_hover_text(crate::i18n::tr("Kursiv")).changed() {
                self.exec_sel("node.font", json!({"italic": it}));
            }
        });
        ui.horizontal_wrapped(|ui| {
            for c in ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2", "#ffffff"] {
                let col = parse_hex(c).unwrap_or(Color32::GRAY);
                if swatch(ui, col, n.text_color.as_deref() == Some(c), c).clicked() {
                    self.exec_sel("node.font", json!({"color": c}));
                }
            }
            if ui.small_button(crate::i18n::tr("Standard")).clicked() {
                self.exec_sel("node.font", json!({"color": null, "scale": null, "italic": false}));
            }
        });

        head(ui, "Bild");
        ui.horizontal(|ui| {
            if let Some(img) = &n.image {
                ui.small(std::path::Path::new(img).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
                if ui.small_button(crate::i18n::tr("Entfernen")).clicked() {
                    self.exec("node.image", json!({"id": id, "file": null}));
                }
            }
            if ui.small_button(crate::i18n::tr("Bild wählen …")).clicked() {
                self.run("node.imagePick");
            }
        });
        ui.small(crate::i18n::tr("Tipp: Bilddatei einfach auf einen Punkt ziehen."));

        head(ui, "Callout");
        let mut co = n.callout.clone().unwrap_or_default();
        let r = ui.add(egui::TextEdit::multiline(&mut co).desired_rows(1).hint_text(crate::i18n::tr("Sprechblase am Punkt")).desired_width(f32::INFINITY));
        if r.gained_focus() {
            self.s.checkpoint("Callout");
        }
        if r.changed() {
            self.s.map.nodes[id].callout = if co.trim().is_empty() { None } else { Some(co) };
            self.s.dirty = true;
        }

        head(ui, "Kommentare");
        for (i, (a, d, t)) in n.comments().into_iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{a} · {d}")).small().strong());
                if ui.small_button(crate::i18n::tr("×")).on_hover_text(crate::i18n::tr("Kommentar löschen")).clicked() {
                    self.exec("node.commentRemove", json!({"id": id, "index": i}));
                }
            });
            ui.label(t);
        }
        let r = ui.add(egui::TextEdit::multiline(&mut self.comment_draft).desired_rows(1).hint_text(crate::i18n::tr("Kommentar schreiben …")).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.focus_comment) {
            r.request_focus();
        }
        ui.horizontal(|ui| {
            ui.small(crate::i18n::tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut self.author).desired_width(110.0));
            if ui.button(crate::i18n::tr("Hinzufügen")).clicked() && !self.comment_draft.trim().is_empty() {
                let text = std::mem::take(&mut self.comment_draft);
                let author = if self.author.trim().is_empty() { crate::i18n::tr("Ich").to_string() } else { self.author.clone() };
                self.exec("node.comment", json!({"id": id, "text": text, "author": author}));
            }
        });

        head(ui, "Link zu Punkt");
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr(if self.link_pick.is_some() { "Ziel anklicken …" } else { "Ziel in der Map wählen" })).clicked() {
                self.run("node.linkPick");
            }
            if let Some(l) = n.link.as_deref().filter(|l| l.starts_with('#')) {
                let name = self.s.map.nodes.iter().find(|x| x.alive && x.uid == l[1..]).map(|x| x.text.lines().next().unwrap_or("").to_string());
                ui.small(format!("→ {}", name.unwrap_or_else(|| crate::i18n::tr("(fehlt)").into())));
            }
        });
    }
}

impl Mindfrei {
    /// Kleine Formatleiste über dem ausgewählten Punkt (Muster: Minileiste aus WordCraft).
    pub(super) fn mini_bar(&mut self, ctx: &egui::Context, node: Rect, area: Rect) {
        let k = super::ribbon::Tok::of(self.theme());
        let id = self.s.sel;
        let n = self.s.map.nodes[id].clone();
        let depth = self.s.map.depth(id);
        let w = 286.0;
        let mut pos = pos2(node.center().x - w / 2.0, node.top() - 38.0);
        if pos.y < area.top() + 4.0 {
            pos.y = node.bottom() + 8.0;
        }
        pos.x = pos.x.clamp(area.left() + 4.0, (area.right() - w - 4.0).max(area.left() + 4.0));
        let mut run: Option<&'static str> = None;
        let mut marker: Option<Option<&'static str>> = None;
        egui::Area::new(egui::Id::unique("pj_minibar")).order(egui::Order::Foreground).fixed_pos(pos).interactable(true).show(ctx, |ui| {
            egui::Frame::NONE
                .fill(k.menu_bg)
                .stroke(Stroke::new(1.0, k.border))
                .corner_radius(6.0)
                .shadow(egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(40) })
                .inner_margin(egui::Margin::symmetric(4, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        use super::icons::Icon;
                        let b = |ui: &mut Ui, icon: Icon, tip: &str, on: bool, enabled: bool| super::ribbon::small(ui, &k, icon, "", tip, on, enabled);
                        if b(ui, Icon::Child, "Unterpunkt (Tab)", false, true).clicked() {
                            run = Some("node.child");
                        }
                        if b(ui, Icon::Sibling, "Nachbarpunkt (Enter)", false, depth >= 1).clicked() {
                            run = Some("node.sibling");
                        }
                        ui.separator();
                        if b(ui, Icon::Bold, "Fett", n.bold, depth >= 2).clicked() {
                            run = Some("node.bold");
                        }
                        if b(ui, Icon::Italic, "Kursiv", n.italic, true).clicked() {
                            run = Some("node.italic");
                        }
                        if b(ui, Icon::FontBigger, "Schrift größer", false, true).clicked() {
                            run = Some("font.bigger");
                        }
                        if b(ui, Icon::FontSmaller, "Schrift kleiner", false, true).clicked() {
                            run = Some("font.smaller");
                        }
                        ui.separator();
                        for (name, c) in super::ribbon::MARKERS.iter().skip(1).take(3) {
                            let col = c.and_then(crate::theme::parse_hex).unwrap_or(Color32::GRAY);
                            if super::swatch(ui, col, n.background.as_deref() == *c, name).clicked() {
                                marker = Some(*c);
                            }
                        }
                        ui.separator();
                        if b(ui, Icon::Note, "Notiz", !n.note.is_empty(), true).clicked() {
                            run = Some("node.note");
                        }
                        if b(ui, Icon::Link, "Link", n.link.is_some(), true).clicked() {
                            run = Some("node.link");
                        }
                    });
                });
        });
        if let Some(c) = marker {
            let now = self.s.map.nodes[id].background.as_deref() == c;
            self.exec_sel("format.marker", serde_json::json!({"color": if now { None } else { c }}));
        }
        if let Some(r) = run {
            self.run(r);
        }
    }
}

// ---------- Absturzprotokoll ----------

const CRASH_FILE: &str = "Absturzbericht.txt";
const CRASH_SEEN: &str = "Absturzbericht (gelesen).txt";

/// Schreibt bei einem Absturz einen Bericht (Meldung, Stelle, Aufrufstapel, Version, System)
/// in den Datenordner; beim nächsten Start zeigt Mindfrei ihn an.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_crash_log() {
    let Some(dir) = data_dir() else { return };
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let text = format!(
            "Mindfrei {} ({} {})\n{when}\nThread: {}\nStelle: {at}\nMeldung: {msg}\n\n{}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::thread::current().name().unwrap_or("?"),
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(CRASH_FILE), text);
        prev(info);
    }));
}

/// Bericht vom letzten Absturz, falls noch nicht gezeigt; danach gilt er als gelesen.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn take_crash_report() -> Option<(PathBuf, String)> {
    let dir = data_dir()?;
    let text = std::fs::read_to_string(dir.join(CRASH_FILE)).ok()?;
    let seen = dir.join(CRASH_SEEN);
    std::fs::rename(dir.join(CRASH_FILE), &seen).ok()?;
    Some((seen, text))
}

impl Mindfrei {
    /// Hinweis nach einem Absturz beim letzten Mal.
    pub(super) fn crash_window(&mut self, ctx: &egui::Context) {
        use super::dialog::{Dialog, Role};
        let tr = crate::i18n::tr;
        let Some((path, text)) = self.crash_report.clone() else { return };
        let r = Dialog::new(tr("Mindfrei wurde unerwartet beendet"))
            .width(460.0)
            .button("OK", Role::Default)
            .button("Bericht kopieren", Role::Aside)
            .show(ctx, |ui| {
                ui.label(tr("Beim letzten Mal ist Mindfrei abgestürzt. Ungespeicherte Änderungen bietet Mindfrei, wenn vorhanden, zur Wiederherstellung an."));
                ui.add_space(6.0);
                super::dialog::hint(ui, &crate::i18n::trf("Der Bericht liegt in {} und hilft, den Fehler zu finden.", &[&path.display()]));
                ui.add_space(4.0);
                let first: String = text.lines().take(5).collect::<Vec<_>>().join("\n");
                ui.label(egui::RichText::new(first).monospace().small());
            });
        if r.is("Bericht kopieren") {
            ui_copy(ctx, &text);
        } else if r.cancel || r.is("OK") {
            self.crash_report = None;
        }
    }
}

fn ui_copy(ctx: &egui::Context, text: &str) {
    ctx.copy_text(text.to_string());
}

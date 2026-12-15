//! Die PJmind-Oberfläche.

use crate::layout::{self, Dir, Layout, LayoutKind, Placed};
use crate::model::{Map, NodeId, Side};
use crate::theme::{self, parse_hex, to_hex, Theme};
use crate::{export, mm};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Modifiers, Pos2, Rect, Sense,
    Stroke, StrokeKind, Vec2,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const WRAP: [f32; 3] = [260.0, 230.0, 300.0];
const MAX_UNDO: usize = 200;

#[cfg(target_os = "macos")]
const CMD: &str = "Cmd+";
#[cfg(not(target_os = "macos"))]
const CMD: &str = "Strg+";

/// Ersetzt ⌘/⇧ in Beschriftungen durch Text, den jede Schrift darstellen kann.
fn keys(s: &str) -> String {
    s.replace("⇧⌘", &format!("{CMD}Umschalt+")).replace('⌘', CMD).replace('↑', "Pfeil hoch").replace('↓', "Pfeil runter")
}

pub fn font_size(depth: usize) -> f32 {
    match depth {
        0 => 22.0,
        1 => 16.0,
        _ => 14.0,
    }
}

fn padding(depth: usize) -> Vec2 {
    match depth {
        0 => vec2(24.0, 13.0),
        1 => vec2(16.0, 9.0),
        _ => vec2(6.0, 4.0),
    }
}

fn family(bold: bool) -> FontFamily {
    if bold {
        FontFamily::Name("bold".into())
    } else {
        FontFamily::Proportional
    }
}

/// Anschlusspunkte einer Kante (Weltkoordinaten).
pub fn edge_points(parent: &Placed, child: &Placed) -> ((f32, f32), (f32, f32)) {
    let pr = parent.rect;
    let cr = child.rect;
    let py = |p: &Placed| if p.depth >= 2 { p.rect.bottom() } else { p.rect.center().1 };
    match child.dir {
        Dir::Right => ((pr.right(), py(parent)), (cr.x, py(child))),
        Dir::Left => ((pr.x, py(parent)), (cr.right(), py(child))),
        Dir::Down => ((pr.center().0, pr.bottom()), (cr.center().0, cr.y)),
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Settings {
    theme: usize,
    layout: Option<LayoutKind>,
    recent: Vec<String>,
    last_file: Option<String>,
}

struct Edit {
    id: NodeId,
    text: String,
    focus: bool,
    created: bool,
}

#[derive(PartialEq)]
enum Pending {
    None,
    New,
    Open,
    OpenPath(String),
    Close,
}

pub struct PjMind {
    map: Map,
    path: Option<PathBuf>,
    dirty: bool,
    selected: NodeId,
    edit: Option<Edit>,
    undo: Vec<Map>,
    redo: Vec<Map>,
    pan: Vec2,
    zoom: f32,
    fit_next: bool,
    center_on: Option<NodeId>,
    layout_kind: LayoutKind,
    themes: Vec<Theme>,
    theme: usize,
    search: String,
    hits: Vec<NodeId>,
    hit_pos: usize,
    focus_search: bool,
    drag_node: Option<NodeId>,
    drag_pos: Option<Pos2>,
    show_panel: bool,
    status: String,
    recent: Vec<String>,
    pending: Pending,
    confirm: bool,
    allow_close: bool,
    panel_snapshot: bool,
    last_layout: Option<Layout>,
    lines_cache: std::collections::HashMap<(String, u32, bool, u32), Vec<String>>,
}

impl PjMind {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        let settings: Settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        let themes = theme::themes();
        let mut app = Self {
            map: welcome_map(),
            path: None,
            dirty: false,
            selected: 0,
            edit: None,
            undo: Vec::new(),
            redo: Vec::new(),
            pan: Vec2::ZERO,
            zoom: 1.0,
            fit_next: true,
            center_on: None,
            layout_kind: settings.layout.unwrap_or(LayoutKind::Mindmap),
            theme: settings.theme.min(themes.len() - 1),
            themes,
            search: String::new(),
            hits: Vec::new(),
            hit_pos: 0,
            focus_search: false,
            drag_node: None,
            drag_pos: None,
            show_panel: true,
            status: "Willkommen bei PJmind".into(),
            recent: settings.recent,
            pending: Pending::None,
            confirm: false,
            allow_close: false,
            panel_snapshot: false,
            last_layout: None,
            lines_cache: Default::default(),
        };
        let arg = std::env::args().nth(1).filter(|a| a.ends_with(".mm"));
        if let Some(p) = arg.or(settings.last_file) {
            app.load(PathBuf::from(p));
        }
        app.apply_style(&cc.egui_ctx);
        app
    }

    fn theme(&self) -> &Theme {
        &self.themes[self.theme]
    }

    fn apply_style(&self, ctx: &egui::Context) {
        let t = self.theme().clone();
        let mut v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = t.panel;
        v.window_fill = t.panel;
        v.extreme_bg_color = if t.dark { Color32::from_gray(20) } else { Color32::WHITE };
        v.selection.bg_fill = t.select.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, t.select);
        v.hyperlink_color = t.link;
        v.widgets.hovered.corner_radius = CornerRadius::same(6);
        v.widgets.inactive.corner_radius = CornerRadius::same(6);
        v.widgets.active.corner_radius = CornerRadius::same(6);
        ctx.set_visuals(v);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 5.0);
        });
    }

    // ---------- Dateien ----------

    fn title(&self) -> String {
        let name = self
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Unbenannt".into());
        format!("{}{} – PJmind", if self.dirty { "● " } else { "" }, name)
    }

    fn load(&mut self, path: PathBuf) {
        match std::fs::read_to_string(&path) {
            Ok(text) => match mm::parse(&text) {
                Ok(map) => {
                    self.map = map;
                    self.selected = self.map.root;
                    self.undo.clear();
                    self.redo.clear();
                    self.dirty = false;
                    self.fit_next = true;
                    self.edit = None;
                    self.status = format!("Geöffnet: {} ({} Knoten)", path.display(), self.map.count());
                    let s = path.to_string_lossy().to_string();
                    self.recent.retain(|r| r != &s);
                    self.recent.insert(0, s);
                    self.recent.truncate(8);
                    self.path = Some(path);
                    self.run_search();
                }
                Err(e) => self.status = format!("Konnte die Datei nicht lesen: {e}"),
            },
            Err(e) => self.status = format!("Konnte die Datei nicht öffnen: {e}"),
        }
    }

    fn save(&mut self, as_new: bool) -> bool {
        self.commit_edit();
        let path = if as_new || self.path.is_none() {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut d = rfd::FileDialog::new().add_filter("Mindmap (Freeplane/FreeMind)", &["mm"]);
                d = d.set_file_name(format!("{}.mm", sanitize(&self.map.nodes[self.map.root].text)));
                d.save_file()
            }
            #[cfg(target_arch = "wasm32")]
            {
                None
            }
        } else {
            self.path.clone()
        };
        let Some(mut path) = path else { return false };
        if path.extension().is_none() {
            path.set_extension("mm");
        }
        self.map.compact();
        self.selected = self.selected.min(self.map.nodes.len() - 1);
        match std::fs::write(&path, mm::write(&self.map)) {
            Ok(()) => {
                self.dirty = false;
                self.status = format!("Gespeichert: {}", path.display());
                let s = path.to_string_lossy().to_string();
                self.recent.retain(|r| r != &s);
                self.recent.insert(0, s);
                self.recent.truncate(8);
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.status = format!("Speichern fehlgeschlagen: {e}");
                false
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn export(&mut self, kind: &str) {
        self.commit_edit();
        let base = sanitize(&self.map.nodes[self.map.root].text);
        let (ext, content) = match kind {
            "md" => ("md", export::markdown(&self.map)),
            "opml" => ("opml", export::opml(&self.map)),
            _ => {
                let Some(svg) = self.svg_string() else { return };
                ("svg", svg)
            }
        };
        if let Some(p) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(format!("{base}.{ext}")).save_file() {
            match std::fs::write(&p, content) {
                Ok(()) => self.status = format!("Exportiert: {}", p.display()),
                Err(e) => self.status = format!("Export fehlgeschlagen: {e}"),
            }
        }
    }

    fn svg_string(&mut self) -> Option<String> {
        let layout = self.last_layout.as_ref()?;
        let theme = self.theme().clone();
        let map = &self.map;
        let branch = |id: NodeId| branch_color(map, &theme, id);
        let cache = &self.lines_cache;
        let lines = |id: NodeId| {
            let n = &map.nodes[id];
            let d = map.depth(id);
            let key = (n.text.clone(), font_size(d) as u32, d <= 1 || n.bold, WRAP[d.min(2)] as u32);
            cache.get(&key).cloned().unwrap_or_else(|| vec![n.text.clone()])
        };
        Some(export::svg(map, layout, &theme, &branch, &lines, &font_size))
    }

    // ---------- Bearbeiten ----------

    fn checkpoint(&mut self) {
        self.undo.push(self.map.clone());
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    fn undo(&mut self) {
        self.commit_edit();
        if let Some(m) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.map, m));
            self.fix_selection();
            self.dirty = true;
            self.status = "Rückgängig".into();
        }
    }

    fn redo(&mut self) {
        self.commit_edit();
        if let Some(m) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.map, m));
            self.fix_selection();
            self.dirty = true;
            self.status = "Wiederholt".into();
        }
    }

    fn fix_selection(&mut self) {
        if self.selected >= self.map.nodes.len() || !self.map.nodes[self.selected].alive {
            self.selected = self.map.root;
        }
        self.run_search();
    }

    fn start_edit(&mut self, id: NodeId, created: bool, initial: Option<String>) {
        self.commit_edit();
        let text = initial.unwrap_or_else(|| self.map.nodes[id].text.clone());
        self.selected = id;
        self.edit = Some(Edit { id, text, focus: true, created });
        self.center_on = Some(id);
    }

    fn commit_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            let new = e.text.trim_end().to_string();
            if new != self.map.nodes[e.id].text {
                if !e.created {
                    self.checkpoint();
                }
                self.map.nodes[e.id].text = new;
                self.dirty = true;
                self.run_search();
            }
        }
    }

    fn cancel_edit(&mut self) {
        if let Some(e) = self.edit.take() {
            if e.created && self.map.nodes[e.id].text.is_empty() {
                // neu angelegt und nichts eingegeben: wieder weg
                if let Some(next) = self.map.remove(e.id) {
                    self.selected = next;
                }
                self.undo.pop();
            }
        }
    }

    fn add_child(&mut self) {
        self.commit_edit();
        self.checkpoint();
        let id = self.map.add_child(self.selected, "");
        self.start_edit(id, true, None);
    }

    fn add_sibling(&mut self) {
        self.commit_edit();
        if self.selected == self.map.root {
            return self.add_child();
        }
        self.checkpoint();
        if let Some(id) = self.map.add_sibling(self.selected, "") {
            self.start_edit(id, true, None);
        }
    }

    fn delete_selected(&mut self) {
        self.commit_edit();
        if self.selected == self.map.root {
            self.status = "Das zentrale Thema kann nicht gelöscht werden.".into();
            return;
        }
        self.checkpoint();
        if let Some(next) = self.map.remove(self.selected) {
            self.selected = next;
        }
        self.run_search();
    }

    fn toggle_fold(&mut self, id: NodeId) {
        if self.map.nodes[id].children.is_empty() || id == self.map.root {
            return;
        }
        self.checkpoint();
        let n = &mut self.map.nodes[id];
        n.folded = !n.folded;
    }

    fn set_fold_all(&mut self, folded: bool) {
        self.checkpoint();
        let root = self.map.root;
        for id in self.map.preorder() {
            if id != root && !self.map.nodes[id].children.is_empty() {
                self.map.nodes[id].folded = folded && self.map.depth(id) >= 1;
            }
        }
        self.fit_next = true;
    }

    fn reveal(&mut self, id: NodeId) {
        let mut p = self.map.nodes[id].parent;
        while let Some(x) = p {
            self.map.nodes[x].folded = false;
            p = self.map.nodes[x].parent;
        }
    }

    fn run_search(&mut self) {
        self.hits = self.map.find(&self.search);
        self.hit_pos = 0;
    }

    fn next_hit(&mut self) {
        if self.hits.is_empty() {
            return;
        }
        let id = self.hits[self.hit_pos % self.hits.len()];
        self.hit_pos = (self.hit_pos + 1) % self.hits.len();
        self.reveal(id);
        self.selected = id;
        self.center_on = Some(id);
    }

    fn navigate(&mut self, key: Key) {
        let Some(layout) = &self.last_layout else { return };
        let id = self.selected;
        let map = &self.map;
        let Some(p) = layout.get(id) else { return };
        let dir = if id == map.root { None } else { Some(p.dir) };
        let kids: Vec<NodeId> = if map.nodes[id].folded { vec![] } else { map.nodes[id].children.clone() };
        let first_kid_on = |side: Side| {
            kids.iter().copied().find(|&k| id != map.root || self.layout_kind != LayoutKind::Mindmap || map.nodes[k].side == side)
        };
        let parent = map.nodes[id].parent;
        let sib = |delta: i32| -> Option<NodeId> {
            let par = parent?;
            let ch = &map.nodes[par].children;
            let pos = ch.iter().position(|&c| c == id)? as i32 + delta;
            if pos < 0 || pos >= ch.len() as i32 {
                return None;
            }
            Some(ch[pos as usize])
        };
        let target = match (key, dir) {
            (Key::ArrowRight, None) => first_kid_on(Side::Right),
            (Key::ArrowLeft, None) => first_kid_on(Side::Left),
            (Key::ArrowDown, None) if self.layout_kind == LayoutKind::OrgChart => first_kid_on(Side::Right),
            (Key::ArrowRight, Some(Dir::Right)) | (Key::ArrowLeft, Some(Dir::Left)) | (Key::ArrowDown, Some(Dir::Down)) => {
                kids.first().copied()
            }
            (Key::ArrowLeft, Some(Dir::Right)) | (Key::ArrowRight, Some(Dir::Left)) | (Key::ArrowUp, Some(Dir::Down)) => parent,
            (Key::ArrowUp, Some(Dir::Left | Dir::Right)) | (Key::ArrowLeft, Some(Dir::Down)) => sib(-1),
            (Key::ArrowDown, Some(Dir::Left | Dir::Right)) | (Key::ArrowRight, Some(Dir::Down)) => sib(1),
            _ => None,
        };
        if let Some(t) = target {
            self.selected = t;
            self.center_on = Some(t);
        }
    }

    fn request(&mut self, p: Pending) {
        self.commit_edit();
        if self.dirty {
            self.pending = p;
            self.confirm = true;
        } else {
            self.do_pending(p);
        }
    }

    fn do_pending(&mut self, p: Pending) {
        match p {
            Pending::New => {
                self.map = Map::new("Zentrales Thema");
                self.path = None;
                self.selected = 0;
                self.undo.clear();
                self.redo.clear();
                self.dirty = false;
                self.fit_next = true;
                self.start_edit(0, false, None);
            }
            Pending::Open => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Mindmap (Freeplane/FreeMind)", &["mm"]).pick_file() {
                    self.load(p);
                }
            }
            Pending::OpenPath(p) => self.load(PathBuf::from(p)),
            Pending::Close => {
                self.allow_close = true;
            }
            Pending::None => {}
        }
    }

    // ---------- Tastatur ----------

    fn shortcuts(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        let shift_cmd = Modifiers::COMMAND | Modifiers::SHIFT;
        let consume = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));

        if consume(shift_cmd, Key::Z) {
            self.redo();
        }
        if consume(cmd, Key::Z) {
            self.undo();
        }
        if consume(cmd, Key::Y) {
            self.redo();
        }
        if consume(shift_cmd, Key::S) {
            self.save(true);
        }
        if consume(cmd, Key::S) {
            self.save(false);
        }
        if consume(cmd, Key::O) {
            self.request(Pending::Open);
        }
        if consume(cmd, Key::N) {
            self.request(Pending::New);
        }
        if consume(cmd, Key::F) {
            self.focus_search = true;
        }
        if consume(cmd, Key::Num0) {
            self.fit_next = true;
        }
        if consume(cmd, Key::Equals) || consume(cmd, Key::Plus) {
            self.zoom = (self.zoom * 1.2).min(4.0);
        }
        if consume(cmd, Key::Minus) {
            self.zoom = (self.zoom / 1.2).max(0.15);
        }

        let text_focus = ctx.memory(|m| m.focused().is_some());
        if self.edit.is_some() || text_focus {
            return;
        }
        if consume(cmd, Key::ArrowUp) {
            self.checkpoint();
            self.map.move_within(self.selected, -1);
        }
        if consume(cmd, Key::ArrowDown) {
            self.checkpoint();
            self.map.move_within(self.selected, 1);
        }
        for k in [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
            if consume(Modifiers::NONE, k) {
                self.navigate(k);
            }
        }
        if consume(Modifiers::NONE, Key::Tab) || consume(Modifiers::NONE, Key::Insert) {
            self.add_child();
        } else if consume(Modifiers::NONE, Key::Enter) {
            self.add_sibling();
        } else if consume(Modifiers::NONE, Key::F2) {
            self.start_edit(self.selected, false, None);
        } else if consume(Modifiers::NONE, Key::Delete) || consume(Modifiers::NONE, Key::Backspace) {
            self.delete_selected();
        } else if consume(Modifiers::NONE, Key::Space) {
            self.toggle_fold(self.selected);
        } else if consume(Modifiers::NONE, Key::Escape) {
            self.search.clear();
            self.run_search();
        } else {
            // Direkt lostippen ersetzt den Text des gewählten Knotens
            let typed = ctx.input_mut(|i| {
                let mut t = None;
                i.events.retain(|e| match e {
                    egui::Event::Text(s) if t.is_none() && !s.trim().is_empty() => {
                        t = Some(s.clone());
                        false
                    }
                    _ => true,
                });
                t
            });
            if let Some(t) = typed {
                self.checkpoint();
                self.start_edit(self.selected, true, Some(t));
            }
        }
    }

    // ---------- Oberfläche ----------

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Datei", |ui| {
                if ui.button(keys("Neu            ⌘N")).clicked() {
                    self.request(Pending::New);
                }
                if ui.button(keys("Öffnen …       ⌘O")).clicked() {
                    self.request(Pending::Open);
                }
                ui.menu_button("Zuletzt geöffnet", |ui| {
                    if self.recent.is_empty() {
                        ui.label("–");
                    }
                    for r in self.recent.clone() {
                        if ui.button(&r).clicked() {
                            self.request(Pending::OpenPath(r));
                        }
                    }
                });
                ui.separator();
                if ui.button(keys("Speichern      ⌘S")).clicked() {
                    self.save(false);
                }
                if ui.button(keys("Speichern unter … ⇧⌘S")).clicked() {
                    self.save(true);
                }
                ui.separator();
                #[cfg(not(target_arch = "wasm32"))]
                ui.menu_button("Exportieren", |ui| {
                    if ui.button("Markdown (.md)").clicked() {
                        self.export("md");
                    }
                    if ui.button("OPML (.opml)").clicked() {
                        self.export("opml");
                    }
                    if ui.button("Grafik (.svg)").clicked() {
                        self.export("svg");
                    }
                });
            });
            ui.menu_button("Bearbeiten", |ui| {
                if ui.add_enabled(!self.undo.is_empty(), egui::Button::new(keys("Rückgängig     ⌘Z"))).clicked() {
                    self.undo();
                }
                if ui.add_enabled(!self.redo.is_empty(), egui::Button::new(keys("Wiederholen   ⇧⌘Z"))).clicked() {
                    self.redo();
                }
                ui.separator();
                if ui.button("Unterpunkt      Tab").clicked() {
                    self.add_child();
                }
                if ui.button("Nachbarpunkt    Enter").clicked() {
                    self.add_sibling();
                }
                if ui.button("Bearbeiten      F2").clicked() {
                    self.start_edit(self.selected, false, None);
                }
                if ui.button("Löschen         Entf").clicked() {
                    self.delete_selected();
                }
            });
            ui.menu_button("Ansicht", |ui| {
                for k in LayoutKind::ALL {
                    if ui.radio(self.layout_kind == k, k.label()).clicked() {
                        self.layout_kind = k;
                        self.fit_next = true;
                    }
                }
                ui.separator();
                let mut changed = false;
                for (i, t) in self.themes.iter().enumerate() {
                    if ui.radio(self.theme == i, format!("Thema „{}“", t.name)).clicked() {
                        self.theme = i;
                        changed = true;
                    }
                }
                if changed {
                    self.apply_style(ui.ctx());
                }
                ui.separator();
                if ui.button("Alles einklappen").clicked() {
                    self.set_fold_all(true);
                }
                if ui.button("Alles ausklappen").clicked() {
                    self.set_fold_all(false);
                }
                if ui.button(keys("Einpassen      ⌘0")).clicked() {
                    self.fit_next = true;
                }
                ui.checkbox(&mut self.show_panel, "Eigenschaften anzeigen");
            });
            ui.menu_button("Hilfe", |ui| {
                ui.label("Tab – Unterpunkt anlegen");
                ui.label("Enter – Nachbarpunkt anlegen");
                ui.label("F2, Doppelklick oder lostippen – Text bearbeiten");
                ui.label("Umschalt+Enter – neue Zeile im Text");
                ui.label("Leertaste – ein-/ausklappen");
                ui.label("Pfeiltasten – navigieren");
                ui.label(keys("⌘↑ / ⌘↓ – Punkt verschieben"));
                ui.label("Entf – löschen");
                ui.label("Ziehen eines Punkts auf einen anderen – umhängen");
                ui.label(keys("Ziehen der Fläche – verschieben, ⌘+Mausrad – zoomen"));
                ui.label(keys("⌘-Klick auf Link – Link öffnen"));
                ui.separator();
                ui.label(format!("PJmind {}", env!("CARGO_PKG_VERSION")));
            });
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui.button("+ Unterpunkt").on_hover_text("Tab").clicked() {
                self.add_child();
            }
            if ui.button("+ Nachbar").on_hover_text("Enter").clicked() {
                self.add_sibling();
            }
            if ui.button("Löschen").on_hover_text("Entf").clicked() {
                self.delete_selected();
            }
            ui.separator();
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Zurück")).on_hover_text(keys("Rückgängig ⌘Z")).clicked() {
                self.undo();
            }
            if ui.add_enabled(!self.redo.is_empty(), egui::Button::new("Vor")).on_hover_text(keys("Wiederholen ⇧⌘Z")).clicked() {
                self.redo();
            }
            ui.separator();
            egui::ComboBox::from_id_salt("layout")
                .selected_text(self.layout_kind.label())
                .show_ui(ui, |ui| {
                    for k in LayoutKind::ALL {
                        if ui.selectable_value(&mut self.layout_kind, k, k.label()).clicked() {
                            self.fit_next = true;
                        }
                    }
                });
            let before = self.theme;
            egui::ComboBox::from_id_salt("theme")
                .selected_text(self.themes[self.theme].name)
                .show_ui(ui, |ui| {
                    for (i, t) in self.themes.iter().enumerate() {
                        ui.selectable_value(&mut self.theme, i, t.name);
                    }
                });
            if before != self.theme {
                self.apply_style(ui.ctx());
            }
            ui.separator();
            if ui.button("−").clicked() {
                self.zoom = (self.zoom / 1.2).max(0.15);
            }
            ui.label(format!("{:.0} %", self.zoom * 100.0));
            if ui.button("+").clicked() {
                self.zoom = (self.zoom * 1.2).min(4.0);
            }
            if ui.button("Einpassen").clicked() {
                self.fit_next = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.hits.is_empty() {
                    String::new()
                } else {
                    format!("{} Treffer", self.hits.len())
                };
                ui.label(label);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(keys("Suchen …  ⌘F"))
                        .desired_width(200.0),
                );
                if self.focus_search {
                    r.request_focus();
                    self.focus_search = false;
                }
                if r.changed() {
                    self.run_search();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.next_hit();
                    r.request_focus();
                }
            });
        });
    }

    fn inspector(&mut self, ui: &mut egui::Ui) {
        let id = self.selected;
        let depth = self.map.depth(id);
        ui.add_space(6.0);
        ui.heading("Eigenschaften");
        ui.add_space(4.0);

        let snap = |s: &mut Self, resp: &egui::Response| {
            if resp.gained_focus() && !s.panel_snapshot {
                s.checkpoint();
                s.panel_snapshot = true;
            }
            if resp.lost_focus() {
                s.panel_snapshot = false;
            }
            if resp.changed() {
                s.dirty = true;
            }
        };

        ui.label("Text");
        let mut text = self.map.nodes[id].text.clone();
        let r = ui.add(egui::TextEdit::multiline(&mut text).desired_rows(2).desired_width(f32::INFINITY));
        snap(self, &r);
        if r.changed() {
            self.map.nodes[id].text = text;
            self.run_search();
        }

        ui.add_space(4.0);
        ui.label("Notiz");
        let mut note = self.map.nodes[id].note.clone();
        let r = ui.add(
            egui::TextEdit::multiline(&mut note)
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .hint_text("Details, Quellen, Gedanken …"),
        );
        snap(self, &r);
        if r.changed() {
            self.map.nodes[id].note = note;
        }

        ui.add_space(4.0);
        ui.label("Link");
        let mut link = self.map.nodes[id].link.clone().unwrap_or_default();
        let r = ui.add(egui::TextEdit::singleline(&mut link).hint_text("https://…").desired_width(f32::INFINITY));
        snap(self, &r);
        if r.changed() {
            self.map.nodes[id].link = if link.trim().is_empty() { None } else { Some(link) };
        }
        if let Some(l) = self.map.nodes[id].link.clone() {
            ui.hyperlink_to("Link öffnen ↗", l);
        }

        ui.add_space(8.0);
        ui.separator();
        if depth >= 2 {
            ui.label("Markierung");
            ui.horizontal_wrapped(|ui| {
                let options: [(&str, Option<&str>); 6] = [
                    ("keine", None),
                    ("rosa", Some("#f7dcdc")),
                    ("gelb", Some("#fbefb3")),
                    ("grün", Some("#d6f0dc")),
                    ("blau", Some("#d8e7f8")),
                    ("lila", Some("#e6dcf5")),
                ];
                for (name, col) in options {
                    let c = col.and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
                    let current = self.map.nodes[id].background.as_deref() == col;
                    if swatch(ui, c, current, name).clicked() {
                        self.checkpoint();
                        self.map.nodes[id].background = col.map(String::from);
                    }
                }
            });
            let mut bold = self.map.nodes[id].bold;
            if ui.checkbox(&mut bold, "Fett").changed() {
                self.checkpoint();
                self.map.nodes[id].bold = bold;
            }
        }
        if depth >= 1 {
            let branch = self.map.branch_of(id).unwrap_or(id);
            ui.label("Astfarbe");
            ui.horizontal_wrapped(|ui| {
                let palette = self.theme().branches.clone();
                if swatch(ui, Color32::TRANSPARENT, self.map.nodes[branch].color.is_none(), "automatisch").clicked() {
                    self.checkpoint();
                    self.map.nodes[branch].color = None;
                }
                for c in palette {
                    let hex = to_hex(c);
                    let current = self.map.nodes[branch].color.as_deref().map(|s| s.eq_ignore_ascii_case(&hex)).unwrap_or(false);
                    if swatch(ui, c, current, &hex).clicked() {
                        self.checkpoint();
                        self.map.nodes[branch].color = Some(hex);
                    }
                }
            });
        }
        if depth == 1 && self.layout_kind == LayoutKind::Mindmap {
            ui.horizontal(|ui| {
                ui.label("Seite");
                let side = self.map.nodes[id].side;
                if ui.selectable_label(side == Side::Left, "links").clicked() && side != Side::Left {
                    self.checkpoint();
                    self.map.nodes[id].side = Side::Left;
                }
                if ui.selectable_label(side == Side::Right, "rechts").clicked() && side != Side::Right {
                    self.checkpoint();
                    self.map.nodes[id].side = Side::Right;
                }
            });
        }
        ui.add_space(8.0);
        ui.separator();
        ui.small(format!(
            "Ebene {depth} · {} Unterpunkte · {} Knoten gesamt",
            self.map.nodes[id].children.len(),
            self.map.count()
        ));
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let t = self.theme().clone();
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let area = resp.rect;
        painter.rect_filled(area, 0.0, t.background);

        // Layout in Weltkoordinaten
        let lines = self.compute_lines(&painter);
        let map = &self.map;
        let measure = |id: NodeId, d: usize| {
            let n = &map.nodes[id];
            let fs = font_size(d);
            let bold = d <= 1 || n.bold;
            let key = (n.text.clone(), fs as u32, bold, WRAP[d.min(2)] as u32);
            let ls = &lines[&key];
            let w = ls
                .iter()
                .map(|l| painter.layout_no_wrap(l.clone(), FontId::new(fs, family(bold)), Color32::WHITE).size().x)
                .fold(0.0f32, f32::max);
            let pad = padding(d);
            let extra = if n.note.is_empty() { 0.0 } else { 14.0 };
            let w = (w + extra).max(if d == 0 { 80.0 } else { 24.0 });
            (w + 2.0 * pad.x, ls.len().max(1) as f32 * fs * 1.3 + 2.0 * pad.y)
        };
        let layout = layout::compute(&self.map, self.layout_kind, &measure);

        // Ansicht anpassen
        if self.fit_next {
            let b = layout.bounds;
            let zx = (area.width() - 80.0) / b.w.max(1.0);
            let zy = (area.height() - 80.0) / b.h.max(1.0);
            let fit = zx.min(zy);
            if fit >= 0.55 {
                self.zoom = fit.min(1.4);
                self.pan = -vec2(b.x + b.w / 2.0, b.y + b.h / 2.0) * self.zoom;
            } else {
                // Große Map: lesbar bleiben und das zentrale Thema zeigen
                self.zoom = 0.75;
                let (cx, cy) = layout.get(self.map.root).map(|p| p.rect.center()).unwrap_or((0.0, 0.0));
                self.pan = -vec2(cx, cy) * self.zoom;
            }
            self.fit_next = false;
        }
        if let Some(id) = self.center_on.take() {
            if let Some(p) = layout.get(id) {
                let (cx, cy) = p.rect.center();
                let screen = area.center() + vec2(cx, cy) * self.zoom + self.pan;
                let margin = area.shrink(60.0);
                if !margin.contains(screen) {
                    self.pan = -vec2(cx, cy) * self.zoom;
                }
            }
        }

        // Zoom und Pan per Eingabe
        if resp.hovered() {
            let (zoom_delta, scroll, hover) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if zoom_delta != 1.0 {
                let new = (self.zoom * zoom_delta).clamp(0.15, 4.0);
                if let Some(h) = hover {
                    let world = (h - area.center() - self.pan) / self.zoom;
                    self.pan = h - area.center() - world * new;
                }
                self.zoom = new;
            } else {
                self.pan += scroll;
            }
        }

        let z = self.zoom;
        let origin = area.center() + self.pan;
        let to_screen = |x: f32, y: f32| origin + vec2(x, y) * z;
        let to_world = |p: Pos2| {
            let v = (p - origin) / z;
            (v.x, v.y)
        };
        let srect = |r: &layout::Rect| Rect::from_min_size(to_screen(r.x, r.y), vec2(r.w, r.h) * z);

        // Punktraster
        let step = 28.0 * z;
        if step > 8.0 {
            let start = pos2(
                area.left() + (origin.x - area.left()).rem_euclid(step),
                area.top() + (origin.y - area.top()).rem_euclid(step),
            );
            let mut y = start.y;
            while y < area.bottom() {
                let mut x = start.x;
                while x < area.right() {
                    painter.circle_filled(pos2(x, y), 1.0, t.dots);
                    x += step;
                }
                y += step;
            }
        }

        // Kanten
        for p in &layout.placed {
            let Some(par) = self.map.nodes[p.id].parent else { continue };
            let Some(pp) = layout.get(par) else { continue };
            let (a, b) = edge_points(pp, p);
            let (a, b) = (to_screen(a.0, a.1), to_screen(b.0, b.1));
            let col = branch_color(&self.map, &t, p.id);
            let w = match p.depth {
                1 => 4.0,
                2 => 2.2,
                _ => 1.4,
            } * z.sqrt();
            let pts = if p.dir == Dir::Down {
                let my = (a.y + b.y) / 2.0;
                [a, pos2(a.x, my), pos2(b.x, my), b]
            } else {
                let mx = (a.x + b.x) / 2.0;
                [a, pos2(mx, a.y), pos2(mx, b.y), b]
            };
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                pts,
                false,
                Color32::TRANSPARENT,
                Stroke::new(w, col),
            ));
        }

        // Knoten
        let hits: std::collections::HashSet<NodeId> = self.hits.iter().copied().collect();
        for p in &layout.placed {
            let n = &self.map.nodes[p.id];
            let r = srect(&p.rect);
            let col = branch_color(&self.map, &t, p.id);
            let fs = font_size(p.depth) * z;
            let bold = p.depth <= 1 || n.bold;
            let font = FontId::new(fs, family(bold));
            let key = (n.text.clone(), font_size(p.depth) as u32, bold, WRAP[p.depth.min(2)] as u32);
            let ls = &lines[&key];

            if hits.contains(&p.id) {
                painter.rect_filled(r.expand(4.0 * z), CornerRadius::same(8), t.search.gamma_multiply(0.7));
            }
            let text_col = match p.depth {
                0 => {
                    painter.rect_filled(r, CornerRadius::same((r.height() / 2.0).min(120.0) as u8), t.root_fill);
                    t.root_text
                }
                1 => {
                    painter.rect_filled(r, CornerRadius::same((9.0 * z).min(40.0) as u8), col);
                    // feiner Schatten unten für die handwerkliche Anmutung
                    painter.line_segment(
                        [r.left_bottom() + vec2(6.0 * z, 1.5 * z), r.right_bottom() + vec2(-6.0 * z, 1.5 * z)],
                        Stroke::new(2.0 * z, col.gamma_multiply(0.45)),
                    );
                    Color32::WHITE
                }
                _ => {
                    if let Some(bg) = n.background.as_deref().and_then(parse_hex) {
                        painter.rect_filled(r, CornerRadius::same((4.0 * z) as u8), bg);
                    }
                    painter.line_segment(
                        [r.left_bottom(), r.right_bottom()],
                        Stroke::new((if p.depth == 2 { 2.2 } else { 1.4 }) * z.sqrt(), col),
                    );
                    if n.link.is_some() {
                        t.link
                    } else {
                        t.text
                    }
                }
            };

            let pad = padding(p.depth) * z;
            let lh = font_size(p.depth) * 1.3 * z;
            let mut y = r.top() + pad.y;
            let note_space = if n.note.is_empty() { 0.0 } else { 14.0 * z };
            for l in ls {
                let (anchor, x) = if p.depth <= 1 || p.dir == Dir::Down {
                    (Align2::CENTER_TOP, r.center().x - note_space / 2.0)
                } else if p.dir == Dir::Left {
                    (Align2::RIGHT_TOP, r.right() - pad.x)
                } else {
                    (Align2::LEFT_TOP, r.left() + pad.x + note_space)
                };
                painter.text(pos2(x, y), anchor, l, font.clone(), text_col);
                y += lh;
            }
            if !n.note.is_empty() {
                let nx = if p.depth >= 2 && p.dir == Dir::Right { r.left() + pad.x + 5.0 * z } else { r.right() - pad.x - 5.0 * z };
                let ny = r.top() + pad.y + fs * 0.62;
                let nc = if p.depth <= 1 { text_col.gamma_multiply(0.85) } else { col };
                for k in 0..3 {
                    let yy = ny - 3.0 * z + k as f32 * 3.0 * z;
                    painter.line_segment([pos2(nx - 4.0 * z, yy), pos2(nx + 4.0 * z, yy)], Stroke::new(1.2 * z.sqrt(), nc));
                }
            }

            // Einklapp-Knopf
            if !n.children.is_empty() && p.id != self.map.root {
                let c = fold_button_pos(p, r);
                if n.folded {
                    painter.circle_filled(c, 9.0 * z.sqrt(), col);
                    painter.text(
                        c,
                        Align2::CENTER_CENTER,
                        format!("{}", n.children.len()),
                        FontId::new(10.0 * z.sqrt(), family(true)),
                        Color32::WHITE,
                    );
                } else if r.expand(14.0).contains(resp.hover_pos().unwrap_or(Pos2::ZERO)) {
                    painter.circle_filled(c, 7.0 * z.sqrt(), t.background);
                    painter.circle_stroke(c, 7.0 * z.sqrt(), Stroke::new(1.3, col));
                    painter.line_segment([c - vec2(3.5, 0.0) * z.sqrt(), c + vec2(3.5, 0.0) * z.sqrt()], Stroke::new(1.3, col));
                }
            }

            if p.id == self.selected {
                painter.rect_stroke(
                    r.expand(4.0),
                    CornerRadius::same(if p.depth == 0 { (r.height() / 2.0 + 4.0).min(120.0) as u8 } else { 10 }),
                    Stroke::new(2.0, t.select),
                    StrokeKind::Outside,
                );
            }
        }

        // Interaktion
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        let hit_node = |pos: Pos2| -> Option<NodeId> {
            let (x, y) = to_world(pos);
            layout.hit(x, y)
        };
        let fold_hit = |pos: Pos2| -> Option<NodeId> {
            layout.placed.iter().find_map(|p| {
                let n = &self.map.nodes[p.id];
                if n.children.is_empty() || p.id == self.map.root {
                    return None;
                }
                let c = fold_button_pos(p, srect(&p.rect));
                (c.distance(pos) <= 10.0 * z.sqrt().max(1.0)).then_some(p.id)
            })
        };

        if resp.clicked() {
            if let Some(pos) = pointer {
                if let Some(id) = fold_hit(pos) {
                    self.commit_edit();
                    self.toggle_fold(id);
                } else if let Some(id) = hit_node(pos) {
                    let cmd = ui.input(|i| i.modifiers.command);
                    if cmd {
                        if let Some(l) = self.map.nodes[id].link.clone() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(l));
                        }
                    }
                    if self.edit.as_ref().map(|e| e.id) != Some(id) {
                        self.commit_edit();
                    }
                    self.selected = id;
                } else {
                    self.commit_edit();
                }
            }
        }
        if resp.double_clicked() {
            if let Some(id) = pointer.and_then(hit_node) {
                self.start_edit(id, false, None);
            } else if let Some(pos) = pointer {
                // Doppelklick ins Leere: neuer Hauptast
                let _ = pos;
                self.selected = self.map.root;
                self.add_child();
            }
        }
        if resp.drag_started() {
            if let Some(id) = pointer.and_then(hit_node) {
                if id != self.map.root {
                    self.commit_edit();
                    self.drag_node = Some(id);
                    self.selected = id;
                }
            }
        }
        if resp.dragged() {
            if self.drag_node.is_some() {
                self.drag_pos = pointer;
            } else {
                self.pan += resp.drag_delta();
            }
        }
        if let (Some(id), Some(pos)) = (self.drag_node, self.drag_pos) {
            let target = hit_node(pos).filter(|&t| t != id && !self.map.is_ancestor(id, t));
            if let Some(tid) = target {
                if let Some(tp) = layout.get(tid) {
                    painter.rect_stroke(srect(&tp.rect).expand(6.0), CornerRadius::same(10), Stroke::new(2.5, t.select), StrokeKind::Outside);
                }
            }
            painter.text(
                pos + vec2(14.0, 10.0),
                Align2::LEFT_TOP,
                self.map.nodes[id].text.lines().next().unwrap_or(""),
                FontId::new(13.0, family(true)),
                t.select,
            );
            if resp.drag_stopped() {
                if let Some(tid) = target {
                    if self.map.nodes[id].parent != Some(tid) {
                        self.checkpoint();
                        self.map.reparent(id, tid);
                        self.status = "Punkt umgehängt".into();
                    }
                } else if self.map.nodes[id].parent == Some(self.map.root) && self.layout_kind == LayoutKind::Mindmap {
                    let (wx, _) = to_world(pos);
                    let side = if wx < 0.0 { Side::Left } else { Side::Right };
                    if self.map.nodes[id].side != side {
                        self.checkpoint();
                        self.map.nodes[id].side = side;
                    }
                }
                self.drag_node = None;
                self.drag_pos = None;
            }
        }
        if !resp.dragged() && !resp.drag_stopped() && self.drag_pos.is_none() {
            self.drag_node = None;
        }

        // Hover-Hinweis für Notizen
        if self.drag_node.is_none() {
            if let Some(id) = resp.hover_pos().and_then(hit_node) {
                let n = &self.map.nodes[id];
                if !n.note.is_empty() || n.link.is_some() {
                    let mut tip = n.note.clone();
                    if let Some(l) = &n.link {
                        if !tip.is_empty() {
                            tip.push_str("\n\n");
                        }
                        tip.push_str(&format!("{l}\n({})", keys("⌘-Klick öffnet den Link")));
                    }
                    resp.clone().on_hover_text_at_pointer(tip);
                }
            }
        }

        // Textfeld beim Bearbeiten
        let self_theme_bg = if t.dark { Color32::from_gray(30) } else { Color32::WHITE };
        let self_theme_sel = t.select;
        let mut finish: Option<bool> = None; // Some(true)=übernehmen, Some(false)=abbrechen
        let mut then_child = false;
        if let Some(e) = &mut self.edit {
            if let Some(p) = layout.get(e.id) {
                let r = srect(&p.rect).expand(3.0);
                let r = Rect::from_min_size(r.min, vec2(r.width().max(140.0 * z), r.height()));
                let enter = ui.input_mut(|i| {
                    let mut hit = false;
                    i.events.retain(|ev| match ev {
                        egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift => {
                            hit = true;
                            false
                        }
                        _ => true,
                    });
                    hit
                });
                let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
                let esc = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                let font = FontId::new(font_size(p.depth) * z, family(p.depth <= 1 || self.map.nodes[e.id].bold));
                let out = ui.put(
                    r,
                    egui::TextEdit::multiline(&mut e.text)
                        .font(font)
                        .desired_width(r.width())
                        .frame(egui::Frame::new().fill(self_theme_bg).inner_margin(egui::Margin::same(2)).stroke(Stroke::new(1.5, self_theme_sel)).corner_radius(CornerRadius::same(6)))
                        .margin(vec2(4.0, 2.0)),
                );
                if e.focus {
                    out.request_focus();
                    e.focus = false;
                } else if out.lost_focus() && !enter && !tab && !esc {
                    finish = Some(true);
                }
                if enter {
                    finish = Some(true);
                }
                if tab {
                    finish = Some(true);
                    then_child = true;
                }
                if esc {
                    finish = Some(false);
                }
            }
        }
        match finish {
            Some(true) => {
                let id = self.edit.as_ref().map(|e| e.id);
                let created = self.edit.as_ref().map(|e| e.created).unwrap_or(false);
                let empty = self.edit.as_ref().map(|e| e.text.trim().is_empty()).unwrap_or(false);
                if created && empty {
                    self.cancel_edit();
                } else {
                    self.commit_edit();
                    if then_child {
                        if let Some(id) = id {
                            self.selected = id;
                            self.add_child();
                        }
                    }
                }
            }
            Some(false) => self.cancel_edit(),
            None => {}
        }

        self.last_layout = Some(layout);
    }

    /// Zeilenumbruch für alle Knoten; Ergebnis wird zwischengespeichert.
    fn compute_lines(&mut self, painter: &egui::Painter) -> std::collections::HashMap<(String, u32, bool, u32), Vec<String>> {
        let mut out = std::collections::HashMap::new();
        for id in self.map.preorder() {
            let d = self.map.depth(id);
            let n = &self.map.nodes[id];
            let fs = font_size(d);
            let bold = d <= 1 || n.bold;
            let wrap = WRAP[d.min(2)];
            let key = (n.text.clone(), fs as u32, bold, wrap as u32);
            if out.contains_key(&key) {
                continue;
            }
            let ls = if let Some(c) = self.lines_cache.get(&key) {
                c.clone()
            } else {
                let font = FontId::new(fs, family(bold));
                let width = |s: &str| painter.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x;
                let ls = wrap_text(&n.text, wrap, &width);
                self.lines_cache.insert(key.clone(), ls.clone());
                ls
            };
            out.insert(key, ls);
        }
        if self.lines_cache.len() > 20_000 {
            self.lines_cache.clear();
        }
        out
    }

    fn confirm_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm {
            return;
        }
        let mut choice = None;
        egui::Window::new("Ungespeicherte Änderungen")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("Die Mindmap hat ungespeicherte Änderungen.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Speichern").clicked() {
                        choice = Some(0);
                    }
                    if ui.button("Verwerfen").clicked() {
                        choice = Some(1);
                    }
                    if ui.button("Abbrechen").clicked() {
                        choice = Some(2);
                    }
                });
            });
        if let Some(c) = choice {
            self.confirm = false;
            let p = std::mem::replace(&mut self.pending, Pending::None);
            match c {
                0 => {
                    if self.save(false) {
                        self.do_pending(p);
                    }
                }
                1 => {
                    self.dirty = false;
                    self.do_pending(p);
                }
                _ => {}
            }
            if self.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn fold_button_pos(p: &Placed, r: Rect) -> Pos2 {
    let y = if p.depth >= 2 { r.bottom() } else { r.center().y };
    match p.dir {
        Dir::Right => pos2(r.right() + 9.0, y),
        Dir::Left => pos2(r.left() - 9.0, y),
        Dir::Down => pos2(r.center().x, r.bottom() + 9.0),
    }
}

fn swatch(ui: &mut egui::Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let p = ui.painter();
    if c == Color32::TRANSPARENT {
        p.circle_stroke(rect.center(), 8.0, Stroke::new(1.0, ui.visuals().weak_text_color()));
        p.line_segment([rect.left_bottom() + vec2(5.0, -5.0), rect.right_top() + vec2(-5.0, 5.0)], Stroke::new(1.0, ui.visuals().weak_text_color()));
    } else {
        p.circle_filled(rect.center(), 8.0, c);
    }
    if selected {
        p.circle_stroke(rect.center(), 10.0, Stroke::new(2.0, ui.visuals().selection.stroke.color));
    }
    resp.on_hover_text(tip)
}

pub fn branch_color(map: &Map, t: &Theme, id: NodeId) -> Color32 {
    if let Some(c) = map.nodes[id].color.as_deref().and_then(parse_hex) {
        if map.depth(id) >= 1 {
            return c;
        }
    }
    let Some(b) = map.branch_of(id) else { return t.root_fill };
    if let Some(c) = map.nodes[b].color.as_deref().and_then(parse_hex) {
        return c;
    }
    let idx = map.nodes[map.root].children.iter().position(|&c| c == b).unwrap_or(0);
    t.branches[idx % t.branches.len()]
}

/// Bricht Text an Wortgrenzen um. Harte Zeilenumbrüche bleiben erhalten.
pub fn wrap_text(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && width(&cand) > max {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn sanitize(s: &str) -> String {
    let s: String = s
        .lines()
        .next()
        .unwrap_or("Mindmap")
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { ' ' })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        "Mindmap".into()
    } else {
        s.chars().take(60).collect()
    }
}

fn install_fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "fira".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/FiraSans-Regular.ttf"))),
    );
    fonts.font_data.insert(
        "fira-semibold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/FiraSans-SemiBold.ttf"))),
    );
    if let Some(p) = fonts.families.get_mut(&FontFamily::Proportional) {
        p.insert(0, "fira".into());
    }
    let mut bold = vec!["fira-semibold".to_string()];
    if let Some(p) = fonts.families.get(&FontFamily::Proportional) {
        bold.extend(p.iter().filter(|f| f.as_str() != "fira").cloned());
    }
    fonts.families.insert(FontFamily::Name("bold".into()), bold);
    ctx.set_fonts(fonts);
}

fn welcome_map() -> Map {
    let mut m = Map::new("PJmind");
    let a = m.add_child(m.root, "Loslegen");
    for t in [
        "Tab – Unterpunkt anlegen",
        "Enter – Nachbarpunkt anlegen",
        "Lostippen, F2 oder Doppelklick – Text ändern",
        "Leertaste – ein- und ausklappen",
        "Entf – Punkt löschen",
    ] {
        m.add_child(a, t);
    }
    let b = m.add_child(m.root, "Dateien");
    for t in [
        ".mm-Format, kompatibel mit Freeplane und FreeMind",
        "Export als Markdown, OPML und SVG",
        &keys("⌘S speichern, ⌘O öffnen"),
    ] {
        m.add_child(b, t);
    }
    let c = m.add_child(m.root, "Ansicht");
    for t in [
        "Mindmap, logisches Diagramm, Organigramm",
        "Themen: Papier, Nacht, Klar",
        &keys("⌘ + Mausrad zoomen, Fläche ziehen verschiebt"),
    ] {
        m.add_child(c, t);
    }
    let d = m.add_child(m.root, "Gestalten");
    let h = m.add_child(d, "Markierungen in Farbe");
    m.nodes[h].background = Some("#f7dcdc".into());
    let n = m.add_child(d, "Notizen an jedem Punkt");
    m.nodes[n].note = "Notizen erscheinen beim Darüberfahren und im Eigenschaften-Feld.".into();
    let l = m.add_child(d, &keys("Links mit ⌘-Klick öffnen"));
    m.nodes[l].link = Some("https://github.com/pjlabsdev/PJmind".into());
    m.add_child(d, "Punkte per Ziehen umhängen");
    m
}

impl eframe::App for PjMind {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.request(Pending::Close);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.title()));
        self.shortcuts(ctx);

        let panel = self.theme().panel;
        let bg = self.theme().background;
        egui::Panel::top("menu").show(root, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar")
            .frame(egui::Frame::new().fill(panel).inner_margin(egui::Margin::symmetric(10, 6)))
            .show(root, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(panel).inner_margin(egui::Margin::symmetric(10, 4)))
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.small(&self.status);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.small(format!("{} Knoten · {:.0} %", self.map.count(), self.zoom * 100.0));
                    });
                });
            });
        if self.show_panel {
            egui::Panel::right("inspector")
                .default_size(280.0)
                .frame(egui::Frame::new().fill(panel).inner_margin(egui::Margin::same(12)))
                .show(root, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.inspector(ui));
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg))
            .show(root, |ui| self.canvas(ui));
        self.confirm_dialog(ctx);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let s = Settings {
            theme: self.theme,
            layout: Some(self.layout_kind),
            recent: self.recent.clone(),
            last_file: self.path.as_ref().map(|p| p.to_string_lossy().to_string()),
        };
        eframe::set_value(storage, eframe::APP_KEY, &s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_on_words() {
        let w = |s: &str| s.chars().count() as f32 * 10.0;
        let l = wrap_text("eins zwei drei vier", 95.0, &w);
        assert_eq!(l, vec!["eins zwei", "drei vier"]);
        let l = wrap_text("a\nb", 1000.0, &w);
        assert_eq!(l, vec!["a", "b"]);
    }

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize("NISG 2026 / Lactosan"), "NISG 2026 Lactosan");
        assert_eq!(sanitize(""), "Mindmap");
    }
}

//! Zu schmales Fenster: Das Menüband verkleinert sich wie in Word. Zuerst verlieren die Gruppen von
//! rechts nach links ihre Beschriftungen und Galerien, dann wird eine nach der anderen zu einer
//! Schaltfläche, die ihren Inhalt aufklappt. Passt auch das nicht, rollt ein Pfeil am Rand weiter.

use super::*;

/// Wie eine Gruppe gerade dasteht.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Level {
    #[default]
    Full,
    /// kleine Schaltflächen nur als Symbol, Galerien als eine Schaltfläche
    Small,
    /// die ganze Gruppe als eine Schaltfläche
    Button,
}

/// Gemessene Breiten einer Gruppe je [`Level`]; 0 = noch nicht gemessen oder gibt es nicht.
#[derive(Clone, PartialEq, Debug)]
pub struct Widths {
    pub name: String,
    pub w: [f32; 3],
}

/// Zustand, während ein Register gezeichnet wird.
#[derive(Default)]
struct Flow {
    tab: usize,
    levels: Vec<(String, Level)>,
    seen: Vec<Widths>,
    /// Ebene der Gruppe, die gerade nur Symbole zeigt; ihre Menüs liegen in einer anderen
    small: Option<egui::LayerId>,
    #[cfg(test)]
    folded: Vec<Rect>,
}

thread_local! {
    static FLOW: std::cell::RefCell<Flow> = std::cell::RefCell::default();
    /// In diesem Bild wurde eine Schaltfläche geklickt, nach der sich eine aufgeklappte Gruppe schließt.
    static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Ob die Gruppe gerade ohne Beschriftungen und Galerien dasteht.
pub(in crate::app) fn icons_only(ui: &Ui) -> bool {
    FLOW.with(|f| f.borrow().small) == Some(ui.layer_id())
}

pub(super) fn command_done() {
    DONE.set(true);
}

pub(super) fn begin_group(ui: &Ui, name: &str) -> Level {
    FLOW.with(|f| {
        let mut f = f.borrow_mut();
        let level = f.levels.iter().find(|l| l.0 == name).map_or(Level::Full, |l| l.1);
        f.small = (level == Level::Small).then(|| ui.layer_id());
        level
    })
}

pub(super) fn end_group(ui: &Ui, name: &str, level: Level, width: f32) {
    let mut w = [0.0; 3];
    if folds(FLOW.with(|f| f.borrow().tab), name) {
        w[2] = fold_size(ui, name).0 + 13.0;
    }
    w[level as usize] = width;
    FLOW.with(|f| {
        let mut f = f.borrow_mut();
        f.small = None;
        f.seen.push(Widths { name: name.into(), w });
    });
}

/// Gruppen aus einer einzigen Schaltfläche bleiben, wie sie sind; auch die Formatvorlagen, die schon
/// verkleinert nur noch eine sind.
pub(super) fn folds(tab: usize, name: &str) -> bool {
    match name {
        "Schließen" | "Makros" | "Schützen" | "Schattierung" | "Formatvorlagen" | "Tabellenformatvorlagen" => false,
        "Tabelle" => tab != 1,
        "Anzeigen" => tab != 6,
        "Exportieren" => tab == GA_TAB,
        _ => true,
    }
}

/// Gruppen, deren Schaltflächen sich ohne Beschriftung nicht unterscheiden ließen.
pub(super) fn keeps_text(name: &str) -> bool {
    matches!(name, "Thema" | "Abstand")
}

/// Symbol einer Gruppe, wenn sie als eine Schaltfläche dasteht.
pub(super) fn group_icon(tab: usize, name: &str) -> Option<Icon> {
    Some(match name {
        "Rückgängig" => Icon::Undo,
        "Zwischenablage" => Icon::Paste,
        "Schriftart" | "Text" => Icon::TextColor,
        "Absatz" => Icon::AlignLeft,
        "Bearbeiten" => Icon::Search,
        "Thema" => Icon::Child,
        "Elemente" | "Beziehung" => Icon::Relation,
        "Inhalt" => Icon::Note,
        "Tabelle" => Icon::Table,
        "Illustrationen" | "Bild" => Icon::Image,
        "Kopf- und Fußzeile" => Icon::HeaderLine,
        "Astfarbe" => Icon::AutoColor,
        "Markierung" => Icon::Highlight,
        "Symbole" => Icon::Smiley,
        "Themenform" | "Form" => Icon::ShapeRounded,
        "Anordnung" => Icon::LayoutMind,
        "Abstand" => Icon::Spacing,
        "Linie" => Icon::LineCurve,
        "Design" => Icon::Design,
        "Seite" | "Papier" => Icon::Paper,
        "Seitenhintergrund" => Icon::Watermark,
        "Rechtschreibung" => Icon::Spelling,
        "Lesen" => Icon::ReadAloud,
        "Kommentare" => Icon::Comment,
        "Nachverfolgung" => Icon::TrackChanges,
        "Änderungen" => Icon::ChangeAccept,
        "Versionen und Schutz" => Icon::Compare,
        "Filtern" => Icon::Filter,
        "Ansichten" if tab == DATA_TAB => Icon::Views,
        "Auswerten" => Icon::Rules,
        "Punkte" => Icon::Series,
        "Quellen" => Icon::Sources,
        "Ansichten" => Icon::LayoutMind,
        "Fokus" => Icon::Focus,
        "Dunkler Modus" => Icon::UiMode,
        "Anzeigen" => Icon::Panel,
        "Zoom" => Icon::Zoom,
        "Fenster" => Icon::Windows,
        "Gliederung" => Icon::Outline,
        "Folien erstellen" => Icon::AutoSlides,
        "Präsentation starten" => Icon::Present,
        "Hilfe" => Icon::Manual,
        "Vorlagen" if tab == GR_TAB => Icon::Grid,
        "Vorlagen" => Icon::Fields,
        "Zeichnungsrahmen" => Icon::Frame,
        "Position" => Icon::SnapGrid,
        "Felder" => Icon::Fields,
        "Anpassen" => Icon::Brightness,
        "Bildvorlagen" => Icon::Effects,
        "Anordnen" if tab == LN_TAB => Icon::LineFront,
        "Anordnen" => Icon::PicturePos,
        "Größe" => Icon::Crop,
        "Seite einrichten" => Icon::Margins,
        "Hilfslinien" => Icon::Borders,
        "Pfeile" => Icon::LineStraight,
        "Führung" => Icon::LineElbow,
        "Darstellung" => Icon::GridDots,
        "Ausrichten" => Icon::SnapGrid,
        "Neue Maps" => Icon::New,
        "Tabellenformatoptionen" => Icon::TableProps,
        "Rahmen" => Icon::Borders,
        "Zeichnen" => Icon::TableDraw,
        "Zeilen und Spalten" => Icon::RowBelow,
        "Zusammenführen" => Icon::CellMerge,
        "Zellengröße" => Icon::TableFit,
        "Ausrichtung" => Icon::CellMargins,
        "Daten" => Icon::Sort,
        "Aufgaben" => Icon::TaskAdd,
        "Zeitskala" => Icon::ScaleWeeks,
        "Zeitachse" => Icon::GoToday,
        "Balken" => Icon::Gantt,
        "Soll-Ist" => Icon::PlanKeep,
        "Exportieren" => Icon::ExportChart,
        _ => return None,
    })
}

/// Je Gruppe das [`Level`], mit dem das Register in `avail` passt, und die Breite, die es dann braucht.
/// Von rechts nach links, die Schriftart als letzte: Sie wird am häufigsten gebraucht.
pub fn pick(groups: &[Widths], avail: f32) -> (Vec<Level>, f32) {
    let mut levels = vec![Level::Full; groups.len()];
    let mut total: f32 = groups.iter().map(|g| g.w[0]).sum();
    let late = |i: &usize| groups[*i].name == "Schriftart";
    let order: Vec<usize> = (0..groups.len()).rev().filter(|i| !late(i)).chain((0..groups.len()).filter(late)).collect();
    'fits: for next in [Level::Small, Level::Button] {
        for &i in &order {
            if total <= avail {
                break 'fits;
            }
            let (now, then) = (groups[i].w[levels[i] as usize], groups[i].w[next as usize]);
            // nur wenn es wirklich Platz bringt
            if then > 0.0 && then < now - 4.0 {
                total += then - now;
                levels[i] = next;
            }
        }
    }
    // Hat eine große Gruppe viel Platz frei gemacht, bekommen ihn die anderen zurück, die linken zuerst.
    for &i in order.iter().rev() {
        for back in [Level::Full, Level::Small] {
            let (now, then) = (groups[i].w[levels[i] as usize], groups[i].w[back as usize]);
            if then > now && total + then - now <= avail {
                total += then - now;
                levels[i] = back;
            }
        }
    }
    (levels, total)
}

/// Wo die Breiten eines Registers stehen; andere Sprache oder Schrift, andere Breiten.
fn width_key(ctx: &egui::Context, tab: usize) -> egui::Id {
    let probe = ctx.fonts_mut(|f| f.layout_no_wrap("Mindfrei".into(), FontId::proportional(12.5), Color32::WHITE)).size().x;
    egui::Id::unique(("pj_ribbon_widths", tab, crate::i18n::current().code, probe.to_bits()))
}

/// Breiten der Gruppen eines Registers, soweit schon gemessen (für Tests).
#[cfg(test)]
pub fn group_widths(ctx: &egui::Context, tab: usize) -> Vec<Widths> {
    ctx.data(|d| d.get_temp(egui::Id::unique(("pj_ribbon_last", tab)))).unwrap_or_default()
}

/// Schaltflächen der zusammengeklappten Gruppen im letzten Bild (für Tests).
#[cfg(test)]
pub fn folded_buttons(ctx: &egui::Context, tab: usize) -> Vec<Rect> {
    ctx.data(|d| d.get_temp(egui::Id::unique(("pj_ribbon_folded", tab)))).unwrap_or_default()
}

/// Zeichnet das Register so verkleinert, dass es in `inner` passt.
pub(super) fn fitted(ui: &mut Ui, k: &Tok, tab: usize, inner: Rect, draw: impl FnOnce(&mut Ui)) {
    let ctx = ui.ctx().clone();
    let key = width_key(&ctx, tab);
    let known: Vec<Widths> = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    let (mut levels, mut total) = pick(&known, inner.width());
    // Wie breit die Gruppen verkleinert sind, zeigt erst ein Bild; egui zeichnet es danach gleich neu.
    let unknown = |g: &Widths| g.w[1] == 0.0 && !keeps_text(&g.name);
    if known.iter().map(|g| g.w[0]).sum::<f32>() > inner.width() && known.iter().any(unknown) {
        for (l, _) in levels.iter_mut().zip(&known).filter(|(_, g)| unknown(g)) {
            *l = Level::Small;
        }
        total = 0.0;
    }
    let as_button: Vec<bool> = levels.iter().map(|l| *l == Level::Button).collect();
    FLOW.with(|f| *f.borrow_mut() = Flow { tab, levels: known.iter().map(|g| g.name.clone()).zip(levels).collect(), ..Default::default() });
    scrolled(ui, k, tab, inner, total, draw);
    let done = FLOW.with(|f| std::mem::take(&mut *f.borrow_mut()));
    #[cfg(test)]
    let folded = done.folded;
    let mut seen = done.seen;
    for g in &mut seen {
        let Some(at) = known.iter().position(|o| o.name == g.name) else { continue };
        let old = &known[at];
        // Als Schaltfläche ist die Breite gemessen, sonst nur geschätzt. Beide im Wechsel teilten das
        // Menüband in jedem Bild neu ein, wenn die Fensterbreite gerade dazwischen liegt.
        if !as_button[at] && old.w[Level::Button as usize] > 0.0 {
            g.w[Level::Button as usize] = old.w[Level::Button as usize];
        }
        for (new, old) in g.w.iter_mut().zip(old.w) {
            // Bruchteile kommen vom Runden auf Bildpunkte und sollen kein neues Bild auslösen
            if *new == 0.0 || (*new - old).abs() < 0.5 {
                *new = old;
            }
        }
    }
    #[cfg(test)]
    ctx.data_mut(|d| {
        d.insert_temp(egui::Id::unique(("pj_ribbon_last", tab)), seen.clone());
        d.insert_temp(egui::Id::unique(("pj_ribbon_folded", tab)), folded);
    });
    if seen != known {
        ctx.data_mut(|d| d.insert_temp(key, seen));
        ctx.request_discard("Menüband neu einteilen");
        ctx.request_repaint();
    }
}

/// Reicht der Platz selbst für die kleinste Form nicht, rollen Pfeile am Rand das Register zur Seite.
fn scrolled(ui: &mut Ui, k: &Tok, tab: usize, inner: Rect, total: f32, draw: impl FnOnce(&mut Ui)) {
    let hidden = (total - inner.width()).max(0.0);
    if hidden < 1.0 {
        ui.horizontal(draw);
        return;
    }
    let id = egui::Id::unique(("pj_ribbon_scroll", tab));
    let goal = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0).clamp(0.0, hidden);
    let at = motion::value(ui.ctx(), id.with("bewegt"), goal, motion::SHORT).clamp(0.0, hidden);
    ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_size(inner.min - vec2(at, 0.0), vec2(total + 20.0, inner.height()))), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(inner.expand2(vec2(4.0, 6.0))));
        ui.horizontal(draw);
    });
    let mut next = goal;
    for (left, show) in [(true, goal > 0.5), (false, goal < hidden - 0.5)] {
        if !show {
            continue;
        }
        let x = if left { inner.left() - 4.0 } else { inner.right() - 14.0 };
        let r = Rect::from_min_size(pos2(x, inner.top() - 4.0), vec2(18.0, inner.height() + 8.0));
        let resp = ui.interact(r, id.with(left), Sense::click());
        ui.painter().rect_filled(r, 4.0, k.card);
        paint_fill(ui, r, 4.0, &resp, k, false, true);
        let (c, d) = (r.center(), if left { -2.0 } else { 2.0 });
        ui.painter().add(egui::Shape::line(vec![c + vec2(-d, -4.0), c + vec2(d, 0.0), c + vec2(-d, 4.0)], Stroke::new(1.2, k.text)));
        let tip = crate::i18n::tr(if left { "Menüband nach links rollen" } else { "Menüband nach rechts rollen" });
        if resp.tip_icon(tip).clicked() {
            next = goal + if left { -0.7 } else { 0.7 } * inner.width();
        }
    }
    ui.data_mut(|d| d.insert_temp(id, next.clamp(0.0, hidden)));
}

const FOLD_FONT: f32 = 12.5;

/// Breite der Schaltfläche einer Gruppe und ihr Name in ein oder zwei Zeilen.
fn fold_size(ui: &Ui, name: &str) -> (f32, Vec<String>) {
    let width = |t: &str| ui.painter().layout_no_wrap(t.into(), FontId::proportional(FOLD_FONT), Color32::WHITE).size().x;
    let words: Vec<&str> = group_name(name).split(' ').collect();
    // die Teilung mit der kürzesten längsten Zeile; kurze Namen bleiben in einer
    let whole = words.join(" ");
    let mut best = (width(&whole), vec![whole]);
    if best.0 > 62.0 {
        for i in 1..words.len() {
            let lines = vec![words[..i].join(" "), words[i..].join(" ")];
            let w = lines.iter().map(|l| width(l)).fold(0.0, f32::max);
            if w < best.0 {
                best = (w, lines);
            }
        }
    }
    ((best.0 + 14.0).max(60.0), best.1)
}

/// Eine ganze Gruppe als Schaltfläche; ein Klick klappt ihren Inhalt darunter auf.
pub(super) fn folded_group(ui: &mut Ui, k: &Tok, name: &str, add: impl FnOnce(&mut Ui) -> bool) -> bool {
    let tab = FLOW.with(|f| f.borrow().tab);
    let (w, lines) = fold_size(ui, name);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, BIG_H), Sense::click());
    #[cfg(test)]
    FLOW.with(|f| f.borrow_mut().folded.push(rect));
    let mut menu = FoldMenu::begin(ui.ctx(), tab, name, &resp);
    paint_fill(ui, rect, 5.0, &resp, k, menu.open, true);
    let p = ui.painter();
    let at = pos2(rect.center().x - 6.0, rect.top() + 20.0);
    icons::paint(p, Rect::from_center_size(at, vec2(ICON_BIG, ICON_BIG)), group_icon(tab, name).unwrap_or(Icon::More), k.text, k.accent);
    syslook::chevron(p, at + vec2(ICON_BIG / 2.0 + 7.0, 0.0), k.text);
    for (i, l) in lines.iter().enumerate() {
        p.text(pos2(rect.center().x, rect.top() + 39.0 + 14.0 * i as f32), Align2::CENTER_TOP, l, FontId::proportional(FOLD_FONT), k.text);
    }
    let label = group_name(name);
    let tip = crate::i18n::trf("Gruppe „{}“ aufklappen: Das Fenster ist zu schmal, um alles zu zeigen", &[&label]);
    let resp = syslook::explain(resp, &Gate::OPEN, Some(label.to_string()), &tip, false);

    // Felder und Schaltflächen sehen darin aus wie im Menüband, nur der Rahmen ist der eines Menüs
    let plain = ui.style().clone();
    let style = move |s: &mut egui::Style| {
        syslook::office_style(s);
        let (corner, shadow) = (s.visuals.menu_corner_radius, s.visuals.popup_shadow);
        *s = (*plain).clone();
        s.visuals.menu_corner_radius = corner;
        s.visuals.popup_shadow = shadow;
        s.spacing.menu_margin = egui::Margin::same(8);
    };
    DONE.set(false);
    let close = menu.close_behavior();
    let inner = syslook::popup(&resp).style(style).open_bool(&mut menu.open).close_behavior(close).show(|ui| {
        ui.horizontal_top(|ui| {
            // der Gruppenname ist nur gemalt und braucht seinen Platz im Rahmen
            ui.set_min_height(BIG_H + 20.0);
            add(ui)
        })
        .inner
    });
    if inner.is_some() && DONE.take() {
        menu.open = false;
    }
    menu.end(ui.ctx());
    inner.is_some_and(|r| r.inner)
}

/// Die eine aufgeklappte Gruppe: Register, Name und das Bild, in dem sie zuletzt zu sehen war.
type Shown = (usize, String, u64);

/// Zustand einer aufgeklappten Gruppe. egui merkt sich nur ein offenes Menü: Klappt eine Schaltfläche
/// darin ihr eigenes auf, gälte dieses hier als geschlossen, und mit ihm verschwände auch das neue.
struct FoldMenu {
    id: egui::Id,
    tab: usize,
    name: String,
    open: bool,
    /// Eine Schaltfläche der Gruppe hat gerade ihr eigenes Menü offen
    nested: bool,
}

impl FoldMenu {
    fn key() -> egui::Id {
        egui::Id::unique("pj_ribbon_fold")
    }

    fn begin(ctx: &egui::Context, tab: usize, name: &str, button: &egui::Response) -> Self {
        let id = Self::key().with((tab, name));
        let pass = ctx.cumulative_pass_nr();
        // offen ist sie nur, wenn sie im vorigen Bild gezeigt wurde (anderes Register, breiteres Fenster)
        // und Esc seither nicht alle Menüs geschlossen hat (`Popup::close_all`)
        let shown = ctx.data(|d| d.get_temp::<Shown>(Self::key())).is_some_and(|(t, n, p)| t == tab && n == name && p + 1 >= pass);
        let was = shown && egui::Popup::is_any_open(ctx);
        let open = was != button.clicked();
        let nested = was && open && !egui::Popup::is_id_open(ctx, id);
        if open && !nested {
            egui::Popup::open_id(ctx, id);
        }
        Self { id, tab, name: name.into(), open, nested }
    }

    /// Klicks in das Menü einer Schaltfläche liegen neben diesem hier und schließen es nicht.
    fn close_behavior(&self) -> egui::PopupCloseBehavior {
        if self.nested { egui::PopupCloseBehavior::IgnoreClicks } else { egui::PopupCloseBehavior::CloseOnClickOutside }
    }

    fn end(self, ctx: &egui::Context) {
        // ist im inneren Menü gewählt oder daneben geklickt, gehen beide zu
        if self.open && (!self.nested || egui::Popup::is_any_open(ctx)) {
            let pass = ctx.cumulative_pass_nr();
            ctx.data_mut(|d| d.insert_temp::<Shown>(Self::key(), (self.tab, self.name, pass)));
            return;
        }
        ctx.data_mut(|d| {
            // eine andere Gruppe kann inzwischen offen sein
            if d.get_temp::<Shown>(Self::key()).is_some_and(|s| s.0 == self.tab && s.1 == self.name) {
                d.remove::<Shown>(Self::key());
            }
        });
        egui::Popup::close_id(ctx, self.id);
    }
}

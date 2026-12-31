//! Menü-Knöpfe für Text und Inhalt. Als eigene Funktionen, weil sie im Menüband und im
//! Schnellzugriff stehen können.

use super::*;
use crate::app::shared_look::given;
use super::tab_start::spacing_menu;

pub(in crate::app) fn case_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cc = small_menu(ui, k, Icon::ChangeCase, "", "Groß-/Kleinschreibung ändern", false, app.gate("menu.case"));
    crate::app::syslook::popup(&cc).show(|ui| {
        for (mode, label) in [("sentence", "Satzanfang groß."), ("lower", "kleinbuchstaben"), ("upper", "GROSSBUCHSTABEN"), ("title", "Ersten Buchstaben Groß"), ("toggle", "gROSS/kLEIN umkehren")] {
            if ui.button(crate::i18n::tr(label)).clicked() {
                app.run(&format!("node.case.{mode}"));
            }
        }
    });
}

pub(in crate::app) fn highlight_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let hl = small_menu(ui, k, Icon::Highlight, "", "Hervorhebung bzw. Füllung (auch „Keine Farbe“)", given(n.background.as_deref()), app.gate("menu.highlight"));
    crate::app::syslook::popup(&hl).show(|ui| {
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            marker_row(app, ui);
        });
        app.color_menu(ui, ColorTarget::Sel("format.marker", "color"), n.background.as_deref(), MenuOpts { auto: Some("Wie das Design"), none: true, ..Default::default() });
    });
}

pub(in crate::app) fn text_color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let tc = small_menu(ui, k, Icon::TextColor, "", "Schriftfarbe", given(n.text_color.as_deref()), app.gate("menu.fontColor"));
    crate::app::syslook::popup(&tc).show(|ui| {
        app.color_menu(ui, ColorTarget::Sel("node.font", "color"), n.text_color.as_deref(), MenuOpts { auto: Some("Automatisch"), none: false, ..Default::default() });
    });
}

pub(in crate::app) fn line_spacing_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let now = app.common(|a, i| mindfrei_core::look::line_spacing(&a.s.map.nodes[i])).unwrap_or(f32::NAN);
    let sp = small_menu(ui, k, Icon::LineSpacing, "", "Zeilenabstand", false, app.gate("menu.lineSpacing"));
    crate::app::syslook::popup(&sp).show(|ui| spacing_menu(app, ui, now));
}

pub(in crate::app) fn arrange_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let more = small_menu(ui, k, Icon::Sort, "", "Sortieren, an den Anfang oder an das Ende, teilen, zusammenführen", false, app.gate("menu.arrange"));
    crate::app::syslook::popup(&more).show(|ui| arrange_menu(app, ui));
}

/// Freie Themen ausrichten und verteilen (Gestalten → Anordnung).
pub(in crate::app) fn align_free_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::AlignFree, "Freie Themen ausrichten", "Ausgewählte freie Themen an einer Kante oder Mitte ausrichten oder gleichmäßig verteilen", false, app.gate("menu.alignFree"));
    crate::app::syslook::popup(&b).show(|ui| align_free_menu(app, ui));
}

pub(in crate::app) fn select_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let sel = small_menu(ui, k, Icon::Selection, "Auswählen", "Alles, gleiche Ebene, nächste Ebene, gleicher Typ, Ast, umkehren, Themen mit Umrandung, Notiz …", false, true);
    crate::app::syslook::popup(&sel).show(|ui| select_menu(app, ui));
}

pub(in crate::app) fn topic_more_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let free = app.s.map.nodes[app.s.sel].free.is_some();
    let more = small_menu(ui, k, Icon::More, "Weitere", "Mehrere Themen auf einmal, Klebezettel, Thema lösen oder anhängen", false, true);
    quick::named(ui, "menu.topics", more.rect);
    crate::app::syslook::popup(&more).show(|ui| {
        for (label, id) in [
            ("Elternthema", "node.parent"),
            ("Mehrere Themen …", "edit.addMultiple"),
            ("Klebezettel", "node.sticky"),
            (if free { "Anhängen" } else { "Lösen" }, if free { "node.attach" } else { "node.detach" }),
        ] {
            if ui.button_if(app.gate(id), label).clicked() {
                app.run(id);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn picture_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.s.map.nodes[app.s.sel].clone();
    const TIP: &str = "Bild in den Punkt einfügen (oder Datei auf den Punkt ziehen); mit Bild: drehen, spiegeln, zuschneiden, Größe, Lage";
    let g = app.gate("node.imagePick");
    if n.image.is_some() {
        let ib = small_menu(ui, k, Icon::Image, "Bild", TIP, true, g);
        crate::app::syslook::popup(&ib).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| app.image_menu(ui));
        return;
    }
    // im Browser gibt es kein Bildschirmfoto
    if cfg!(target_arch = "wasm32") {
        if small(ui, k, Icon::Image, "Bild", TIP, false, g).clicked() {
            app.run("node.imagePick");
        }
        return;
    }
    let ib = small_menu(ui, k, Icon::Image, "Bild", TIP, false, g);
    crate::app::syslook::popup(&ib).show(|ui| {
        for (icon, label, id) in [(Icon::Image, "Aus Datei …", "node.imagePick"), (Icon::Screenshot, "Bildschirmfoto …", "node.screenshot")] {
            if crate::app::syslook::icon_item(ui, icon, label, app.gate(id)).clicked() {
                app.run(id);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn content_more_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let more = small_menu(ui, k, Icon::More, "Weitere", "Link zu Punkt, Links in beide Richtungen, Anhang, Erinnerung, Tags verwalten", app.link_pick.is_some(), app.gate("menu.contents"));
    quick::named(ui, "menu.contents", more.rect);
    crate::app::syslook::popup(&more).show(|ui| {
        for (i, (label, id)) in [
            ("Link zu Punkt", "node.linkPick"),
            ("Links beidseitig", "node.linkBoth"),
            ("Anhang …", "node.attachment"),
            ("Erinnerung …", "node.remindEdit"),
            ("Tags verwalten …", "tags.manage"),
            ("Tag-Gruppen …", "tags.groupsEdit"),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 4 {
                ui.separator();
            }
            if ui.button_if(app.gate(id), label).clicked() {
                app.run(id);
                ui.close();
            }
        }
    });
}

pub(in crate::app) fn table_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.s.map.nodes[app.s.sel].clone();
    let tb = big_menu(ui, k, Icon::Table, "Tabelle", "Tabelle einfügen: Größe im Raster aufziehen, zeichnen, aus Text oder als Schnelltabelle", n.table.is_some(), true);
    crate::app::syslook::popup(&tb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| crate::app::table_ui::table_menu(app, ui));
}

pub(in crate::app) fn clipart_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let clip = |a: &Mindfrei, i: NodeId| a.s.map.nodes[i].image.as_deref().and_then(|i| i.strip_prefix("clip:")).map(String::from);
    let clips: Vec<NodeId> = app.targets().into_iter().filter(|&i| clip(app, i).is_some()).collect();
    // mehrere Punkte: hervorgehoben ist nur, was alle tragen
    let shared = app.common(clip).flatten();
    let cb = small_menu(ui, k, Icon::Clipart, "Clipart", "Eingebaute Bilder: Idee, Stern, Rakete, Team …", clips.len() == app.targets().len(), app.gate("menu.contents"));
    crate::app::syslook::popup(&cb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Clipart"));
        crate::app::syslook::menu_body(ui, |ui| {
            let gid = egui::Id::unique("clipart_group");
            let mut g: usize = ui.ctx().data(|d| d.get_temp(gid)).unwrap_or(0);
            ui.horizontal_wrapped(|ui| {
                for (gi, (gname, _)) in crate::media::CLIPART_GROUPS.iter().enumerate() {
                    if ui.selectable_label(g == gi, crate::i18n::trc("Clipart", gname)).clicked() {
                        g = gi;
                    }
                }
            });
            g = g.min(crate::media::CLIPART_GROUPS.len() - 1);
            ui.ctx().data_mut(|d| d.insert_temp(gid, g));
            egui::Grid::new("clipart_grid").spacing(vec2(3.0, 3.0)).show(ui, |ui| {
                let names = crate::media::CLIPART_GROUPS[g].1;
                for (i, name) in names.iter().enumerate() {
                    let label = crate::media::CLIPARTS.iter().find(|(c, _)| c == name).map_or(*name, |(_, l)| *l);
                    let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                    let on = shared.as_deref() == Some(*name);
                    paint_fill(ui, r, 5.0, &resp, k, on, true);
                    draw::clipart(&mut draw::EguiPen { painter: ui.painter() }, r.shrink(5.0), name, k.accent, k.dark);
                    if resp.tip_icon(crate::i18n::tr(label)).clicked() {
                        app.exec_sel("node.clipart", serde_json::json!({"name": name}));
                    }
                    if i % 7 == 6 {
                        ui.end_row();
                    }
                }
            });
        });
        if !clips.is_empty() && ui.button(crate::i18n::tr("Clipart entfernen")).clicked() {
            // Fotos an anderen ausgewählten Punkten bleiben stehen
            app.exec_for(&clips, "node.clipart", serde_json::json!({"name": null}));
        }
    });
}

pub(in crate::app) fn icons_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, label: &str) {
    let more = small_menu(ui, k, Icon::Smiley, label, "Symbolbibliothek: Pfeile, Ampeln, Bewertungen, Zeichen und mehr", false, app.gate("menu.icons"));
    crate::app::syslook::popup(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| icon_library(app, ui, k));
}

/// Formen eines Themas: Name und Kennung aus `node.shape`; „auto“ = wie das Design
pub(in crate::app) const SHAPES: [(&str, &str); 25] = [
    ("Wie das Design", "auto"),
    ("Abgerundet", "rounded"),
    ("Rechteck", "rect"),
    ("Kapsel", "capsule"),
    ("Ellipse", "ellipse"),
    ("Kreis", "circle"),
    ("Raute", "diamond"),
    ("Sechseck", "hexagon"),
    ("Wolke", "cloud"),
    ("Blume", "flower"),
    ("Explosion", "burst"),
    ("Herz", "heart"),
    ("Stern", "star"),
    ("Dreieck", "triangle"),
    ("Etikett", "tag"),
    ("Laubblatt", "leaf"),
    ("Zettel", "sticky"),
    ("Parallelogramm", "parallelogram"),
    ("Achteck", "octagon"),
    ("Pfeil", "arrow"),
    ("Sprechblase", "speech"),
    ("Zylinder", "cylinder"),
    ("Welle", "wave"),
    ("Unterstrichen", "underline"),
    ("Nur Text", "plain"),
];

pub(in crate::app) fn shape_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let sh = small_menu(ui, k, Icon::ShapeRounded, "Form", "Eigene Form dieses Themas: Ellipse, Raute, Sechseck, Wolke, Zettel …", given(n.prop(crate::model::P_SHAPE)), app.gate("menu.shape"));
    let own = n.prop(crate::model::P_SHAPE).map(String::from);
    crate::app::syslook::popup(&sh).show(|ui| {
        // dreispaltig, damit die Liste ohne Rollen auf den Bildschirm passt
        ui.set_width(480.0);
        ui.columns(3, |cols| {
            for (ui, part) in cols.iter_mut().zip(SHAPES.chunks(SHAPES.len().div_ceil(3))) {
                ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
                    for (label, id) in part {
                        let on = own.as_deref().unwrap_or("auto") == *id;
                        if crate::app::syslook::shape_item(ui, if *id == "auto" { "" } else { id }, label, on).clicked() {
                            app.run(&format!("node.shape.{id}"));
                            ui.close();
                        }
                    }
                });
            }
        });
    });
}

pub(in crate::app) fn border_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let border = crate::more::kv(n.prop(crate::model::P_BORDER));
    let b = small_menu(ui, k, Icon::ShapeRect, "Formkontur", "Farbe, Stärke und Strichart der Linie um das Thema", !border.is_empty(), app.gate("menu.border"));
    crate::app::syslook::popup(&b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| stroke_menu(app, ui, "node.border", &border, true));
}

pub(in crate::app) fn fill_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let fill = crate::more::kv(n.prop(crate::model::P_FILL));
    let f = small_menu(ui, k, Icon::Shading, "Fülleffekt", "Farbe, Farbverlauf und Muster des Themas", n.background.is_some() || !fill.is_empty(), app.gate("menu.fill"));
    crate::app::syslook::popup(&f).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| fill_menu(app, ui, &fill));
}

pub(in crate::app) fn topic_effects_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let on = app.is_on("node.shadow") || app.shared_glow().flatten().is_some();
    let b = small_menu(ui, k, Icon::Shadow, "Formeffekte", "Schatten und Leuchten des Themas", on, app.gate("menu.topicEffects"));
    crate::app::syslook::popup(&b).show(|ui| effects_menu(app, ui));
}

pub(in crate::app) fn topic_size_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let sized = n.prop(crate::model::P_WIDTH).is_some() || n.prop(crate::model::P_HEIGHT).is_some() || n.prop(crate::model::P_PADDING).is_some();
    let sz = small_menu(ui, k, Icon::TopicSize, "Größe", "Feste Textbreite, Mindesthöhe und Innenrand", sized, app.gate("menu.topicSize"));
    crate::app::syslook::popup(&sz).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| size_menu(app, ui, &n));
}

pub(in crate::app) fn branch_line_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let n = app.shared_node();
    let line = crate::more::kv(n.prop(crate::model::P_LINE));
    let l = small_menu(ui, k, Icon::LineCurve, "Astlinie", "Stärke, Strichart und Pfeil der Linie zu diesem Thema", !line.is_empty(), app.gate("menu.branchLine"));
    crate::app::syslook::popup(&l).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| stroke_menu(app, ui, "node.line", &line, false));
}

/// Einfügeoptionen; im Menüband hängen sie am großen Knopf „Einfügen“.
pub(in crate::app) fn paste_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::Paste, "Einfügeoptionen", "Inhalte einfügen: Text einfügen und die Art wählen", false, true);
    crate::app::syslook::popup(&b).show(|ui| app.paste_menu(ui));
}

pub(in crate::app) fn copy_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = small_menu(ui, k, Icon::Copy, "Kopieren als", "Kopieren als: nur Text, nur das Thema oder ein einzelner Inhalt", false, app.gate("menu.copy"));
    crate::app::syslook::popup(&b).show(|ui| app.copy_menu(ui));
}

/// Farbe des Hauptasts; im Menüband stehen die Farben offen im Register Format.
pub(in crate::app) fn branch_color_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cur = app.shared_branch_color();
    let b = small_menu(ui, k, Icon::Marker, "Astfarbe", "Farbe des Hauptasts mit allen Unterpunkten", given(cur.as_deref()), app.gate("menu.branchColor"));
    crate::app::syslook::popup(&b).show(|ui| app.color_menu(ui, ColorTarget::Sel("format.branchColor", "color"), cur.as_deref(), MenuOpts { auto: Some("Automatisch"), none: true, ..Default::default() }));
}

/// Auswahlfeld der Schriftart für die ausgewählten Punkte.
pub(in crate::app) fn node_font_field(app: &mut Mindfrei, ui: &mut Ui, salt: &str) {
    let (shown, inherited) = app.shown_font();
    let r = ui.gated(app.gate("menu.font"), "Schriftart", |ui| font_picker(ui, salt, &shown, inherited, true, true));
    quick::named(ui, "menu.font", r.response.rect);
    if let Some(choice) = r.inner {
        app.exec_sel("node.font", serde_json::json!({"family": choice}));
    } else if let Some(f) = font_over() {
        app.offer_sel("node.font", serde_json::json!({"family": f}));
    }
}

/// Auswahlfeld der Schrift, die für die ganze Map gilt.
pub(in crate::app) fn map_font_field(app: &mut Mindfrei, ui: &mut Ui, salt: &str) {
    let cur = app.s.map.style.font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
    let r = ui.scope(|ui| font_picker(ui, salt, &cur, false, false, true));
    quick::named(ui, "menu.mapFont", r.response.rect);
    if let Some(choice) = r.inner {
        let v = choice.filter(|c| c != crate::fonts::DEFAULT);
        app.exec("style.set", serde_json::json!({"font": v}));
    } else if let Some(f) = font_over() {
        app.offer_map("style.set", serde_json::json!({"font": Some(f).filter(|f| *f != crate::fonts::DEFAULT)}));
    }
}

/// Feld mit Liste für die Schriftgröße der ausgewählten Punkte oder Zellen.
pub(in crate::app) fn node_size_field(app: &mut Mindfrei, ui: &mut Ui, salt: &str) {
    let pt = app.shown_size();
    let r = ui.gated(app.gate("menu.fontSize"), "Schriftgröße", |ui| crate::app::syslook::size_box(ui, salt, pt, crate::app::syslook::Take::Keys));
    quick::named(ui, "menu.fontSize", r.response.rect);
    if let Some(v) = r.inner {
        if !app.set_label_size(v) {
            app.exec_sel("node.font", serde_json::json!({"size": v}));
        }
    } else if let Some(v) = crate::app::syslook::size_over().filter(|_| app.written_label().is_none()) {
        app.offer_sel("node.font", serde_json::json!({"size": v}));
    }
}

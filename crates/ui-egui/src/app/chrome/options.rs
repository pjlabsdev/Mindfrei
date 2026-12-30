//! Alle Befehle: die mit eigenem Namen aus der Befehlssuche und jede einzelne Auswahl aus den
//! Galerien und Menüs (Designs, Formen, Symbole, Ränder …), damit alles im Schnellzugriff stehen
//! und eine Taste bekommen kann.

use super::*;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Was hinter einer Auswahl steckt.
pub(super) enum Do {
    /// Befehl des Kerns für alle ausgewählten Punkte
    Sel(&'static str, Value),
    /// Befehl des Kerns für die ganze Map
    Map(&'static str, Value),
    /// wie `Map`, danach die Ansicht einpassen
    Fit(&'static str, Value),
    /// Bild am ausgewählten Punkt: nur, wenn einer eins hat
    Picture(&'static str, Value),
    /// Aussehen der ausgewählten Beziehung
    Relation(Value),
    /// markierte Zellen
    Cells(&'static str, Value),
    /// läuft über `run_switch` oder die übrigen Stellen in `run`
    Own,
}

struct List(Vec<(&'static str, &'static str)>, HashMap<&'static str, Do>);

impl List {
    fn add(&mut self, label: impl Into<String>, id: impl Into<String>, what: Do) {
        let id: &'static str = Box::leak(id.into().into_boxed_str());
        // Befehle mit eigenem Namen gehen vor
        if self.1.contains_key(id) || self.0.iter().any(|c| c.1 == id) {
            return;
        }
        self.0.push((Box::leak(label.into().into_boxed_str()), id));
        self.1.insert(id, what);
    }
}

static ALL: LazyLock<List> = LazyLock::new(|| {
    let mut l = List(BASE.to_vec(), HashMap::new());
    switches(&mut l);
    map_options(&mut l);
    topic_options(&mut l);
    relation_options(&mut l);
    page_options(&mut l);
    grid_options(&mut l);
    picture_options(&mut l);
    table_options(&mut l);
    for g in mindfrei_core::model::ICON_GROUPS {
        for (name, label) in g.icons {
            l.add(format!("Symbol: {label}"), format!("node.icon.{name}"), Do::Own);
        }
    }
    for (name, label) in crate::media::CLIPARTS {
        l.add(format!("Clipart: {label}"), format!("node.clipart.{name}"), Do::Sel("node.clipart", json!({"name": name})));
    }
    l
});

/// Was hinter einer Auswahl steckt; `None` bei Befehlen mit eigenem Namen
pub(super) fn action(id: &str) -> Option<&'static Do> {
    ALL.1.get(id)
}

/// Alle Befehle mit Namen (deutsch) und Kennung.
pub static COMMANDS: LazyLock<&'static [(&'static str, &'static str)]> = LazyLock::new(|| &ALL.0);

/// Deutscher Name eines Befehls
pub fn label_of(id: &str) -> Option<&'static str> {
    static BY_ID: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| COMMANDS.iter().map(|c| (c.1, c.0)).collect());
    BY_ID.get(id).copied()
}

/// Name eines Befehls in der Sprache der Oberfläche; zusammengesetzte Namen („Design: Modern“)
/// werden Teil für Teil übersetzt.
pub fn command_name(label: &str) -> String {
    let t = crate::i18n::tr_dyn(label);
    if ["Zeilenabstand: ", "Stärke der Beziehung: "].iter().any(|p| label.starts_with(p)) { crate::i18n::localized(t) } else { t }
}

/// Befehle ohne Auswahl dahinter: Schalter und Einzelschritte, die bisher nur im Menüband standen.
fn switches(l: &mut List) {
    for (label, id) in [
        ("Befehl suchen", "help.palette"),
        ("Unterpunkte A–Z sortieren", "node.sortChildren"),
        ("Unterpunkte Z–A sortieren", "node.sortChildren.desc"),
        ("Freies Thema anhängen", "node.attach"),
        ("Als freies Thema lösen", "node.detach"),
        ("Farbige Linien ein/aus", "style.coloredLines"),
        ("Regenbogenfarben ein/aus", "style.rainbow"),
        ("Handgezeichnet ein/aus", "style.handDrawn"),
        ("Wasserzeichen entfernen", "style.watermark.none"),
        ("Auf eine Seite einpassen", "page.fitOne"),
        ("Auf Seitenbreite einpassen", "page.fitWidth"),
        ("Farbe drucken", "page.printColor"),
        ("Hilfslinie: Seitenrand", "page.guide.margin"),
        ("Hilfslinie: Umbrüche", "page.guide.breaks"),
        ("Hilfslinie: Blattangabe", "page.guide.info"),
        ("Papierformat schließen", "page.close"),
        ("Raster drucken", "grid.print"),
        ("Raster als Standard für neue Maps", "grid.default"),
        ("Raster zurücksetzen", "grid.reset"),
        ("Design als Standard für neue Maps", "style.default"),
        ("Standarddesign zurücksetzen", "style.defaultReset"),
        ("Punktformat als Standard", "format.default"),
        ("Standard-Punktformat zurücksetzen", "format.defaultReset"),
        ("Raster schließen", "grid.close"),
        ("Heftrand", "titleBlock.filing"),
        ("Feldeinteilung", "titleBlock.zones"),
        ("Schriftkopf ein/aus", "titleBlock.toggle"),
        ("Schriftkopf: Feld hinzufügen", "titleBlock.fieldAdd"),
        ("Schriftkopf: Feld bearbeiten", "titleBlock.fieldEdit"),
        ("Schriftkopf: Feld entfernen", "titleBlock.fieldRemove"),
        ("Schriftkopf: Feld nach vorne", "titleBlock.fieldForward"),
        ("Schriftkopf: Feld nach hinten", "titleBlock.fieldBack"),
        ("Schriftkopf: Feld groß", "titleBlock.fieldBig"),
        ("Schriftkopf: Felder automatisch anordnen", "titleBlock.auto"),
        ("Schriftkopf schließen", "titleBlock.close"),
        ("Verknüpftes Bild einbetten", "image.embed"),
        ("Zelle auswählen", "table.selectCell"),
        ("Spalte auswählen", "table.selectCol"),
        ("Zeile auswählen", "table.selectRow"),
        ("Tabelle auswählen", "table.selectTable"),
        ("Gitternetzlinien anzeigen", "table.gridlines"),
        ("Zellen einfügen …", "table.insertCellsDialog"),
        ("Zellen löschen …", "table.deleteCellsDialog"),
        ("Zellinhalt löschen", "table.clear"),
        ("Inhalt automatisch anpassen", "table.fit.content"),
        ("Fenster automatisch anpassen", "table.fit.window"),
        ("Feste Spaltenbreite", "table.fit.fixed"),
        ("Textrichtung in der Zelle", "table.turn"),
        ("Zellenabstände", "table.margins"),
        ("Formeln neu berechnen", "table.recalc"),
    ] {
        l.add(label, id, Do::Own);
    }
    for (label, m) in [("Links", "left"), ("Mitte", "center"), ("Rechts", "right"), ("Oben", "top"), ("Mittig", "middle"), ("Unten", "bottom"), ("Waagrecht verteilen", "distributeH"), ("Senkrecht verteilen", "distributeV")] {
        l.add(format!("Freie Themen ausrichten: {label}"), format!("node.alignFree.{m}"), Do::Own);
    }
}

fn map_options(l: &mut List) {
    for d in crate::theme::designs() {
        l.add(format!("Design: {}", d.name), format!("design.{}", d.name), Do::Own);
    }
    for p in mindfrei_core::edraw::palettes() {
        l.add(format!("Farben: {}", p.name), format!("palette.{}", p.name), Do::Map("style.palette", json!({"name": p.name})));
    }
    for k in LayoutKind::ALL {
        // die ersten Anordnungen haben eigene Namen in der Befehlssuche
        let known = ["mindmap", "right", "org"].contains(&k.id()) || BASE.iter().any(|c| c.1.strip_prefix("layout.") == Some(k.id()));
        if !known {
            l.add(format!("Anordnung: {}", k.label()), format!("layout.kind.{}", k.id()), Do::Fit("style.set", json!({"layout": k.id()})));
        }
    }
    use crate::model::{LineStyle, Shape};
    for s in [Shape::Underline, Shape::Rounded, Shape::Rect, Shape::Capsule, Shape::Plain] {
        l.add(format!("Form der Map: {}", s.label()), format!("style.shape.{}", s.id()), Do::Map("style.set", json!({"shape": s.id()})));
    }
    for s in [LineStyle::Curve, LineStyle::Taper, LineStyle::Elbow, LineStyle::RoundElbow, LineStyle::Arc, LineStyle::Straight] {
        l.add(format!("Linienführung: {}", s.label()), format!("style.line.{}", s.id()), Do::Map("style.set", json!({"line": s.id()})));
    }
    for (id, label) in [("none", "Keines"), ("design", "Vom Design"), ("dots", "Punkte"), ("lines", "Linien"), ("grid", "Kästchen"), ("paper", "Papier"), ("linen", "Leinen"), ("diagonal", "Schräg"), ("waves", "Wellen"), ("herringbone", "Fischgrät"), ("triangles", "Dreiecke"), ("crosses", "Kreuze")] {
        l.add(format!("Hintergrundmuster: {label}"), format!("style.texture.{id}"), Do::Map("style.canvas", json!({"texture": id})));
    }
    for w in WATERMARKS {
        l.add(format!("Wasserzeichen: {w}"), format!("style.watermark.{w}"), Do::Own);
    }
    for lv in 1..=3 {
        l.add(format!("Nur bis Ebene {lv} zeigen"), format!("view.level.{lv}"), Do::Fit("view.showLevel", json!({"level": lv})));
    }
}

pub const WATERMARKS: [&str; 4] = ["Entwurf", "Vertraulich", "Intern", "Muster"];

fn topic_options(l: &mut List) {
    for (label, id) in [("Abgerundet", "rounded"), ("Rechteck", "rect"), ("Kapsel", "capsule"), ("Zettel", "sticky"), ("Unterstrichen", "underline"), ("Nur Text", "plain")] {
        l.add(format!("Form: {label}"), format!("node.shape.{id}"), Do::Own);
    }
    for v in ["1.0", "1.15", "1.5", "2.0", "2.5", "3.0"] {
        l.add(format!("Zeilenabstand: {v}"), format!("format.lineSpacing.{v}"), Do::Sel("node.lineSpacing", json!({"value": v.parse::<f64>().unwrap_or(1.0)})));
    }
    l.add("Nur Wörter unterstreichen", "node.underline.words", Do::Own);
    for (mode, label) in [("sentence", "Satzanfang groß."), ("lower", "kleinbuchstaben"), ("upper", "GROSSBUCHSTABEN"), ("title", "Ersten Buchstaben Groß"), ("toggle", "gROSS/kLEIN umkehren")] {
        l.add(label, format!("node.case.{mode}"), Do::Sel("node.changeCase", json!({"mode": mode})));
    }
    for s in &mindfrei_core::topic_styles::STYLES {
        l.add(format!("Formatvorlage: {}", s.name), format!("format.style.{}", s.id), Do::Sel("format.style", json!({"style": s.id})));
    }
    for (i, (name, color)) in ribbon::MARKERS.iter().enumerate() {
        l.add(format!("Markierung: {name}"), format!("format.marker.{i}"), Do::Sel("format.marker", json!({"color": color})));
    }
    for p in [0, 25, 50, 75, 100] {
        l.add(format!("Aufgabe: Fortschritt {p}%"), format!("task.progress.{p}"), Do::Sel("node.task", json!({"progress": p})));
    }
}

fn relation_options(l: &mut List) {
    for (label, id, _) in ribbon::LINE_SHAPES {
        l.add(format!("Form der Beziehung: {label}"), format!("arrow.shape.{id}"), Do::Relation(json!({"shape": id})));
    }
    for w in ribbon::LINE_WIDTHS {
        l.add(format!("Stärke der Beziehung: {w:.1}"), format!("arrow.width.{w:.1}"), Do::Relation(json!({"width": w})));
    }
    for (label, d) in ribbon::LINE_DASHES {
        l.add(format!("Strichart der Beziehung: {label}"), format!("arrow.dash.{}", d.id()), Do::Relation(json!({"dash": d.id()})));
    }
    for (label, id) in ribbon::LINE_JUMPS {
        l.add(format!("Liniensprung der Beziehung: {label}"), format!("arrow.jump.{id}"), Do::Relation(json!({"jump": id})));
    }
    for (label, id) in [
        ("Beziehung: Pfeilspitze am Anfang", "arrow.tip.start"),
        ("Beziehung: Pfeilspitze am Ende", "arrow.tip.end"),
        ("Beziehung: Linienform zurücksetzen", "arrow.resetBend"),
        ("Beziehung: Wegpunkt hinzufügen", "arrow.waypoint"),
        ("Beziehung: Wegpunkte entfernen", "arrow.waypointClear"),
        ("Beziehung umkehren", "arrow.reverse"),
        ("Beziehung löschen", "arrow.delete"),
    ] {
        l.add(label, id, Do::Own);
    }
}

fn page_options(l: &mut List) {
    use crate::page::{Corner, TbPages, MARGIN_PRESETS, PAPERS, SCALES};
    for p in PAPERS {
        l.add(format!("Papierformat: {}", p.label.split(" (").next().unwrap_or(p.label)), format!("paper.{}", p.id), Do::Own);
    }
    l.add("Papierformat: Eigenes Format", "paper.custom", Do::Own);
    for (f, name) in SCALES {
        let pct = (f * 100.0).round();
        l.add(format!("Druckmaßstab {name}"), format!("page.scale.{pct}"), Do::Fit("style.paper", json!({"scale": pct})));
    }
    for (id, name, _) in MARGIN_PRESETS {
        l.add(format!("Seitenränder: {name}"), format!("page.margins.{id}"), Do::Map("style.paper", json!({"margins": id})));
    }
    for (slot, label) in [("top.0", "Seitenzahl oben links"), ("top.1", "Seitenzahl oben in der Mitte"), ("top.2", "Seitenzahl oben rechts"), ("bottom.0", "Seitenzahl unten links"), ("bottom.2", "Seitenzahl unten rechts")] {
        l.add(label, format!("page.number.{slot}"), Do::Own);
    }
    for (_, id, name) in Corner::ALL {
        l.add(format!("Schriftkopf: {name}"), format!("titleBlock.corner.{id}"), Do::Map("style.paper", json!({"titleBlock": {"corner": id}})));
    }
    for (_, id, name) in TbPages::ALL {
        l.add(format!("Schriftkopf: {name}"), format!("titleBlock.pages.{id}"), Do::Map("style.paper", json!({"titleBlock": {"pages": id}})));
    }
}

fn grid_options(l: &mut List) {
    use mindfrei_core::grid::{Anchor, PRESETS};
    for (id, name, ..) in PRESETS {
        l.add(format!("Raster: {name}"), format!("grid.preset.{id}"), Do::Map("grid.set", json!({"preset": id})));
    }
    for (label, id) in [("Punktraster", "dots"), ("Linienraster", "lines"), ("Kreuzraster", "crosses")] {
        l.add(label, format!("grid.kind.{id}"), Do::Map("grid.set", json!({"kind": id})));
    }
    for n in ribbon::MAJORS {
        let name = if n == 0 { "Keine".to_string() } else { format!("Jede {n}. Linie") };
        l.add(format!("Hauptlinien: {name}"), format!("grid.major.{n}"), Do::Map("grid.set", json!({"major": n})));
    }
    for (_, id, name) in Anchor::ALL {
        l.add(format!("Ausrichten: {name}"), format!("grid.anchor.{id}"), Do::Map("grid.set", json!({"anchor": id})));
    }
}

/// Name, Befehl, Parameter und seine Werte mit Beschriftung
type Set = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

fn picture_options(l: &mut List) {
    let sets: [Set; 4] = [
        ("Bildfarbe", "image.adjust", "color", &[("none", "Originalfarben"), ("gray", "Graustufen"), ("sepia", "Sepia"), ("blackwhite", "Schwarzweiß"), ("invert", "Umkehren"), ("warm", "Wärmer"), ("cool", "Kühler")]),
        ("Bildeffekt", "image.adjust", "filter", &[("none", "Kein Effekt"), ("blur", "Weichzeichnen"), ("sharpen", "Schärfen"), ("mosaic", "Verpixeln")]),
        ("Bildform", "image.frame", "shape", &[("rect", "Rechteck"), ("rounded", "Abgerundet"), ("ellipse", "Ellipse")]),
        ("Bildposition", "image.position", "at", &[("top", "Über dem Text"), ("bottom", "Unter dem Text"), ("left", "Links vom Text"), ("right", "Rechts vom Text")]),
    ];
    for (title, cmd, key, items) in sets {
        for (id, label) in items {
            l.add(format!("{title}: {label}"), format!("image.{key}.{id}"), Do::Picture(cmd, json!({ key: id })));
        }
    }
    for s in &mindfrei_core::imaging::STYLES {
        l.add(format!("Bildvorlage: {}", s.name), format!("image.style.{}", s.id), Do::Picture("image.style", json!({"name": s.id})));
    }
    l.add("Bild in Standardgröße", "image.size100", Do::Picture("image.scale", json!({"value": null})));
    l.add("Korrekturen zurücksetzen", "image.resetAdjust", Do::Picture("image.adjust", json!({"brightness": null, "contrast": null, "saturation": null})));
}

fn table_options(l: &mut List) {
    for (label, key) in [("Überschrift", "header"), ("Ergebniszeile", "total"), ("Gebänderte Zeilen", "bandRows"), ("Erste Spalte", "firstCol"), ("Letzte Spalte", "lastCol"), ("Gebänderte Spalten", "bandCols")] {
        l.add(format!("Tabelle: {label}"), format!("table.option.{key}"), Do::Own);
    }
    for (label, which) in [
        ("Rahmenlinie unten", "bottom"),
        ("Rahmenlinie oben", "top"),
        ("Rahmenlinie links", "left"),
        ("Rahmenlinie rechts", "right"),
        ("Kein Rahmen", "none"),
        ("Alle Rahmenlinien", "all"),
        ("Rahmenlinien außen", "outside"),
        ("Rahmenlinien innen", "inside"),
        ("Innere horizontale Rahmenlinie", "insideH"),
        ("Innere vertikale Rahmenlinie", "insideV"),
    ] {
        l.add(format!("Zellen: {label}"), format!("table.border.{which}"), Do::Own);
    }
    for (v, vn) in [("top", "oben"), ("middle", "mittig"), ("bottom", "unten")] {
        for (h, hn) in [("left", "links"), ("center", "zentriert"), ("right", "rechts")] {
            l.add(format!("Zellen: Text {vn} {hn}"), format!("table.align.{v}.{h}"), Do::Cells("table.format", json!({"align": h, "valign": v})));
        }
    }
    for (id, name) in mindfrei_core::table::QUICK {
        l.add(format!("Schnelltabelle: {name}"), format!("table.quick.{id}"), Do::Own);
    }
}

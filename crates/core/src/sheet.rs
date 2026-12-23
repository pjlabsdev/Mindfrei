//! Normblätter: Vorlagen für Schriftkopf, Rahmen und (wahlweise) Papier und Kopfzeile.
//! Mitgelieferte Vorlagen stehen in [`crate::page::TITLE_BLOCK_PRESETS`], eigene als JSON-Dateien
//! (`*.normblatt`) in einem Bibliotheksordner. Dieselben Dateien dienen zum Weitergeben
//! (Exportieren/Importieren).

use crate::page::{Corner, Frame, FrameKind, Orientation, PageSetup, TbPages, TbPreset, TbSpan, TitleBlock, PAPERS, TITLE_BLOCK_MAX, TITLE_BLOCK_PRESETS};
use serde_json::{json, Value as Json};

mod library;
mod commands;
pub use commands::{apply_template, paper_params, specs};
pub use library::*;

/// Kennung im Dateiinhalt
pub const FORMAT: &str = "mindfrei-normblatt";
/// Dateiendung eigener Vorlagen
pub const EXT: &str = "normblatt";
/// Vorsilbe der Kennung eigener Vorlagen
pub const USER_PREFIX: &str = "user:";

/// Ein Normblatt: alles, was eine Vorlage auf das Blatt bringt.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetTemplate {
    /// Kennung: `iso7200` für mitgelieferte, `user:<Dateiname>` für eigene
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    /// Papier-ID (oder "custom") mit Ausrichtung und freier Größe; `None` lässt das Papier der Map
    pub paper: Option<(String, Orientation, (f32, f32))>,
    pub margin: Option<f32>,
    /// Ränder je Seite (links, oben, rechts, unten), wenn sie nicht überall gleich sind
    pub sides: Option<[f32; 4]>,
    /// `None` lässt den Rahmen der Map
    pub frame: Option<Frame>,
    pub header: Option<[String; 3]>,
    pub footer: Option<[String; 3]>,
    pub title_block: TitleBlock,
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(200).collect::<String>()
}

/// Bezeichnung oder Inhalt eines Schriftkopf-Felds: eine Zeile, aus einem Umbruch wird ein Leerzeichen.
pub fn clean_field(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\n' | '\t') { ' ' } else { c }).filter(|c| !c.is_control()).take(400).collect()
}

impl SheetTemplate {
    pub fn from_preset(p: &TbPreset) -> Self {
        let tb = TitleBlock { on: true, fields: p.fields_owned(), layout: p.layout_owned(), width_mm: p.width_mm, ..Default::default() };
        SheetTemplate { id: p.id.into(), name: p.name.into(), description: p.tip.into(), builtin: true, paper: None, margin: None, sides: None, frame: p.frame, header: None, footer: None, title_block: tb }
    }

    /// Vorlage aus der Seiteneinrichtung einer Map; `with_paper` nimmt Papier, Rand und Kopfzeile mit.
    pub fn from_setup(name: &str, description: &str, ps: &PageSetup, with_paper: bool) -> Self {
        let mut tb = ps.title_block.clone();
        tb.on = true;
        SheetTemplate {
            id: String::new(),
            name: clean(name.trim()),
            description: clean(description.trim()),
            builtin: false,
            paper: with_paper.then(|| (ps.paper.clone(), ps.orientation, ps.custom)),
            margin: with_paper.then_some(ps.margin_mm),
            sides: ps.sides.filter(|_| with_paper),
            frame: Some(ps.frame),
            header: with_paper.then(|| ps.header.clone()),
            footer: with_paper.then(|| ps.footer.clone()),
            title_block: tb,
        }
    }

    /// Setzt die Vorlage in die Seiteneinrichtung ein. Schon eingetragene Inhalte gleich benannter
    /// Felder bleiben erhalten (z. B. „Erstellt von“ beim Wechsel der Vorlage), bei mitgelieferten
    /// Vorlagen auch die eingestellte Größe.
    pub fn apply(&self, ps: &mut PageSetup) {
        let old = std::mem::take(&mut ps.title_block.fields);
        let t = &mut ps.title_block;
        let src = &self.title_block;
        t.fields = src
            .fields
            .iter()
            .map(|(l, v)| match old.iter().find(|(ol, ov)| ol == l && !ov.is_empty()) {
                Some((_, ov)) => (l.clone(), ov.clone()),
                None => (l.clone(), v.clone()),
            })
            .collect();
        t.layout = if src.custom_layout() { src.layout.clone() } else { Vec::new() };
        let size = if self.builtin && !old.is_empty() { t.size_pct } else { src.size_pct };
        t.width_mm = src.width_mm;
        t.size_pct = size;
        t.on = true;
        if !self.builtin {
            t.corner = src.corner;
            t.pages = src.pages;
        }
        if let Some(f) = self.frame {
            ps.frame = f;
        }
        if let Some((paper, o, custom)) = &self.paper {
            ps.paper = paper.clone();
            ps.orientation = *o;
            ps.custom = *custom;
        }
        if let Some(m) = self.margin {
            ps.margin_mm = m.clamp(0.0, 40.0);
            ps.sides = None;
        }
        if let Some(s) = self.sides {
            ps.set_margins(s);
        }
        if let Some(h) = &self.header {
            ps.header = h.clone();
        }
        if let Some(f) = &self.footer {
            ps.footer = f.clone();
        }
        ps.canvas = true;
    }

    /// Passt die Seiteneinrichtung schon zu dieser Vorlage (gleiche Felder und Aufteilung)?
    pub fn matches(&self, ps: &PageSetup) -> bool {
        let t = &ps.title_block;
        let src = &self.title_block;
        t.on && t.fields.len() == src.fields.len()
            && t.fields.iter().zip(&src.fields).all(|(a, b)| a.0 == b.0)
            && (0..t.fields.len()).all(|i| t.span_of(i) == src.span_of(i))
            && self.frame.is_none_or(|f| f.kind == ps.frame.kind)
    }

    pub fn to_json(&self) -> Json {
        let o = |o: Orientation| match o {
            Orientation::Auto => "auto",
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        };
        let tb = &self.title_block;
        let custom = tb.custom_layout();
        let fields: Vec<Json> = tb
            .fields
            .iter()
            .enumerate()
            .map(|(i, (l, v))| {
                let mut f = json!({"label": l, "value": v});
                if custom {
                    f["span"] = json!(tb.layout[i].span);
                    f["big"] = json!(tb.layout[i].big);
                    f["rows"] = json!(tb.layout[i].rows);
                }
                f
            })
            .collect();
        json!({
            "format": FORMAT,
            "version": 1,
            "name": self.name,
            "description": self.description,
            "paper": self.paper.as_ref().map(|(p, or, c)| json!({"id": p, "orientation": o(*or), "width": c.0, "height": c.1})),
            "margin": self.margin,
            "margins": self.sides,
            "frame": self.frame.map(|f| json!({"kind": f.kind.id(), "filing": f.filing, "zones": f.zones})),
            "header": self.header,
            "footer": self.footer,
            "titleBlock": {"corner": tb.corner.id(), "pages": tb.pages.id(), "width": tb.width_mm, "size": tb.size_pct, "fields": fields},
        })
    }

    /// Liest eine Vorlage aus JSON und prüft sie; ungültige Teile führen zu einer Fehlermeldung.
    pub fn from_json(v: &Json) -> Result<Self, String> {
        if v.get("format").and_then(Json::as_str) != Some(FORMAT) {
            return Err("keine Normblatt-Vorlage (Kennung „mindfrei-normblatt“ fehlt)".into());
        }
        if v.get("version").and_then(Json::as_u64).unwrap_or(1) > 1 {
            return Err("Vorlage aus einer neueren Mindfrei-Version".into());
        }
        let s = |k: &str| v.get(k).and_then(Json::as_str).map(clean).unwrap_or_default();
        let name = s("name").trim().to_string();
        if name.is_empty() {
            return Err("Vorlage ohne Namen".into());
        }
        let tbj = v.get("titleBlock").ok_or("Schriftkopf fehlt")?;
        let arr = tbj.get("fields").and_then(Json::as_array).ok_or("Felder des Schriftkopfs fehlen")?;
        if arr.is_empty() || arr.len() > TITLE_BLOCK_MAX {
            return Err(format!("1 bis {TITLE_BLOCK_MAX} Felder erwartet"));
        }
        let mut tb = TitleBlock { on: true, ..Default::default() };
        let mut layout = Vec::new();
        for f in arr {
            let g = |k: &str| f.get(k).and_then(Json::as_str).map(clean).unwrap_or_default();
            tb.fields.push((g("label"), g("value")));
            if let Some(sp) = f.get("span").and_then(Json::as_u64) {
                let rows = f.get("rows").and_then(Json::as_u64).unwrap_or(1).min(255) as u8;
                layout.push(TbSpan::new(sp.min(255) as u8, f.get("big").and_then(Json::as_bool).unwrap_or(false)).tall(rows).clamp());
            }
        }
        if layout.len() == tb.fields.len() {
            tb.layout = layout;
        }
        if let Some(c) = tbj.get("corner").and_then(Json::as_str) {
            tb.corner = Corner::parse(c).ok_or_else(|| format!("unbekannte Ecke „{c}“"))?;
        }
        if let Some(c) = tbj.get("pages").and_then(Json::as_str) {
            tb.pages = TbPages::parse(c).ok_or_else(|| format!("unbekannte Blattauswahl „{c}“"))?;
        }
        let num = |k: &str| tbj.get(k).and_then(Json::as_f64).map(|v| v as f32);
        tb.set_measures(num("width"), num("size"));
        let frame = match v.get("frame") {
            Some(f) if f.is_object() => {
                let kind = f.get("kind").and_then(Json::as_str).unwrap_or("none");
                Some(Frame {
                    kind: FrameKind::parse(kind).ok_or_else(|| format!("unbekannter Rahmen „{kind}“"))?,
                    filing: f.get("filing").and_then(Json::as_bool).unwrap_or(false),
                    zones: f.get("zones").and_then(Json::as_bool).unwrap_or(true),
                })
            }
            _ => None,
        };
        let paper = match v.get("paper") {
            Some(p) if p.is_object() => {
                let id = p.get("id").and_then(Json::as_str).unwrap_or("A4");
                let id = if id == "custom" { "custom".to_string() } else { PAPERS.iter().find(|x| x.id.eq_ignore_ascii_case(id)).ok_or_else(|| format!("unbekanntes Papierformat „{id}“"))?.id.to_string() };
                let o = match p.get("orientation").and_then(Json::as_str) {
                    Some("portrait") => Orientation::Portrait,
                    Some("landscape") => Orientation::Landscape,
                    _ => Orientation::Auto,
                };
                let num = |k: &str, d: f32| p.get(k).and_then(Json::as_f64).map(|x| x as f32).filter(|x| x.is_finite()).map_or(d, |x| x.clamp(20.0, 5000.0));
                Some((id, o, (num("width", 500.0), num("height", 300.0))))
            }
            _ => None,
        };
        let line = |key: &str| {
            v.get(key).and_then(Json::as_array).map(|h| {
                let mut out: [String; 3] = Default::default();
                for (slot, x) in out.iter_mut().zip(h) {
                    *slot = x.as_str().map(clean).unwrap_or_default();
                }
                out
            })
        };
        let (header, footer) = (line("header"), line("footer"));
        let margin = v.get("margin").and_then(Json::as_f64).filter(|m| m.is_finite()).map(|m| (m as f32).clamp(0.0, 40.0));
        let sides = v.get("margins").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_f64).map(|x| (x as f32).clamp(0.0, crate::page::MARGIN_MAX)).collect::<Vec<_>>()).and_then(|a| <[f32; 4]>::try_from(a).ok());
        Ok(SheetTemplate { id: String::new(), name, description: s("description"), builtin: false, paper, margin, sides, frame, header, footer, title_block: tb })
    }

    /// Kurzinfo für Listen (Befehl `sheet.list`).
    pub fn summary(&self, default: Option<&str>) -> Json {
        json!({
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "builtin": self.builtin,
            "fields": self.title_block.fields.len(),
            "frame": self.frame.map(|f| f.kind.id()),
            "paper": self.paper.as_ref().map(|p| p.0.clone()),
            "default": default == Some(self.id.as_str()),
        })
    }
}

/// Mitgelieferte Vorlagen.
pub fn builtin() -> Vec<SheetTemplate> {
    TITLE_BLOCK_PRESETS.iter().map(SheetTemplate::from_preset).collect()
}

#[cfg(test)]
mod tests;

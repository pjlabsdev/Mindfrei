//! Datenmodell: ein Baum aus Knoten in einer Arena.

use serde::{Deserialize, Serialize};

mod kinds;
mod style;
mod map_ops;
pub(crate) use map_ops::unnamed_page;
mod catalog;
mod dates;
mod nodes;
pub use kinds::*;
pub use style::*;
pub use catalog::*;
pub use dates::*;
pub use nodes::Nodes;

pub type NodeId = usize;

/// Bild eines Punkts: Pfad, Adresse, `clip:` oder das ganze Bild als data:-Adresse. Geteilt, weil jeder
/// Befehl die Map kopiert und vergleicht: mit eingebetteten Fotos wären das sonst viele Megabyte.
pub type Picture = std::sync::Arc<str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub text: String,
    pub note: String,
    pub link: Option<String>,
    /// Hintergrundfarbe als #rrggbb (Markierung)
    pub background: Option<String>,
    /// Astfarbe als #rrggbb (nur sinnvoll ab Ebene 1)
    pub color: Option<String>,
    pub bold: bool,
    pub folded: bool,
    pub side: Side,
    pub icons: Vec<String>,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// Unbekannte Attribute aus der .mm-Datei, damit nichts verloren geht
    pub extra_attrs: Vec<(String, String)>,
    /// Attribute wie in Freeplane (Name, Wert) – auch Aufgaben und Tags liegen hier
    #[serde(default)]
    pub attributes: Vec<(String, String)>,
    /// Umrandung um den Unterbaum (Farbe #rrggbb)
    #[serde(default)]
    pub boundary: Option<String>,
    /// Zusammenfassung rechts neben den Unterpunkten
    #[serde(default)]
    pub summary: Option<String>,
    /// Freies Thema: Lage relativ zur Mitte des zentralen Themas
    #[serde(default)]
    pub free: Option<(f32, f32)>,
    /// Kennung in der Datei (für Beziehungen)
    #[serde(default)]
    pub uid: String,
    /// Bild im Punkt (Dateipfad oder URL)
    #[serde(default)]
    pub image: Option<Picture>,
    /// Schriftgröße relativ (1.0 = Standard)
    #[serde(default)]
    pub font_scale: Option<f32>,
    /// Ausdrücklich nicht fett: gilt für zentrales Thema und Hauptäste, die von sich aus fett sind
    #[serde(default)]
    pub not_bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strike: bool,
    /// Textausrichtung im Punkt: None = automatisch, sonst "left" | "center" | "right"
    #[serde(default)]
    pub align: Option<String>,
    /// frei verschobene Lage relativ zum Platz im Layout (wirkt auf den ganzen Teilbaum)
    #[serde(default)]
    pub offset: Option<(f32, f32)>,
    /// Schriftart (Familienname); None = Schrift des Designs
    #[serde(default)]
    pub font: Option<String>,
    /// unbekannte Kindelemente aus .mm-Dateien, unverändert zurückgeschrieben
    #[serde(default)]
    pub raw_xml: Vec<String>,
    /// Textfarbe #rrggbb
    #[serde(default)]
    pub text_color: Option<String>,
    /// Sprechblase am Punkt
    #[serde(default)]
    pub callout: Option<String>,
    /// Formel in TeX-Schreibweise (z. B. `\\frac{a}{b} + x^2`)
    #[serde(default)]
    pub formula: Option<String>,
    /// Tabelle im Punkt: Zeilen aus Zellen (erste Zeile = Kopf)
    #[serde(default)]
    pub table: Option<Vec<Vec<String>>>,
    /// von Hand gebogener Ast zum Elternpunkt: Ziehpunkte relativ zu Anfang und Ende der Linie
    #[serde(default)]
    pub bend: Option<[(f32, f32); 2]>,
    /// offene Änderungen der Nachverfolgung, älteste zuerst (siehe [`crate::track`])
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<crate::track::Change>,
    pub alive: bool,
}

impl Node {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let text = if text.is_ascii() { text } else { composed(&text).into_owned() };
        Self {
            text,
            note: String::new(),
            link: None,
            background: None,
            color: None,
            bold: false,
            folded: false,
            side: Side::Right,
            icons: Vec::new(),
            parent: None,
            children: Vec::new(),
            extra_attrs: Vec::new(),
            attributes: Vec::new(),
            boundary: None,
            summary: None,
            free: None,
            uid: String::new(),
            image: None,
            font_scale: None,
            not_bold: false,
            italic: false,
            underline: false,
            strike: false,
            align: None,
            offset: None,
            font: None,
            raw_xml: Vec::new(),
            text_color: None,
            callout: None,
            formula: None,
            table: None,
            bend: None,
            changes: Vec::new(),
            alive: true,
        }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    pub fn set_attr(&mut self, name: &str, value: Option<&str>) {
        self.attributes.retain(|(k, _)| k != name);
        if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
            self.attributes.push((name.to_string(), v.to_string()));
        }
    }

    /// Eigene Eigenschaft (in der .mm-Datei als Attribut `MINDFREI_…` am Punkt gespeichert).
    pub fn prop(&self, key: &str) -> Option<&str> {
        self.extra_attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// Setzt oder löscht (`None` bzw. leer) eine eigene Eigenschaft.
    pub fn set_prop(&mut self, key: &str, value: Option<&str>) {
        self.extra_attrs.retain(|(k, _)| k != key);
        if let Some(v) = value.filter(|v| !v.trim().is_empty()) {
            self.extra_attrs.push((key.to_string(), v.to_string()));
        }
    }

    /// Zahl aus einer eigenen Eigenschaft (endlich, sonst `None`).
    pub fn prop_f32(&self, key: &str) -> Option<f32> {
        self.prop(key)?.trim().parse::<f32>().ok().filter(|x| x.is_finite())
    }

    /// Thema gesperrt: Text, Lage und Unterpunkte lassen sich nicht ändern.
    pub fn locked(&self) -> bool {
        self.prop(P_LOCKED) == Some("true")
    }

    /// Alles Geschriebene am Punkt selbst: Text, Zellen, Callout, Zusammenfassung und Notiz.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        let labels = [&self.callout, &self.summary].into_iter().flatten();
        [&self.text].into_iter().chain(self.table.iter().flatten().flatten()).chain(labels).chain([&self.note]).map(String::as_str)
    }

    pub fn tags(&self) -> Vec<String> {
        self.attr(TAGS).map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
    }

    pub fn has_task(&self) -> bool {
        TASK_KEYS.iter().any(|k| self.attr(k).is_some())
    }
}

pub const TAGS: &str = "Tags";
/// Eigene Eigenschaften der Punkte (Attribute in der .mm-Datei)
pub const P_LOCKED: &str = "MINDFREI_LOCKED";
pub const P_WIDTH: &str = "MINDFREI_WIDTH";
pub const P_HEIGHT: &str = "MINDFREI_HEIGHT";
pub const P_PADDING: &str = "MINDFREI_PADDING";
pub const P_SHADOW: &str = "MINDFREI_SHADOW";
/// Aussehen des Schattens und Leuchten (siehe [`crate::effects`])
pub const P_SHADOW_LOOK: &str = "MINDFREI_SHADOW_LOOK";
pub const P_GLOW: &str = "MINDFREI_GLOW";
pub const P_BORDER: &str = "MINDFREI_BORDER";
pub const P_LINE: &str = "MINDFREI_LINE";
pub const P_FILL: &str = "MINDFREI_FILL";
pub const P_ATTACH: &str = "MINDFREI_ATTACH";
pub const P_SHAPE: &str = "MINDFREI_SHAPE";
/// Motiv am Punkt (siehe [`crate::edraw::things`]), „none“ = ohne Bild
pub const P_MOTIF: &str = "MINDFREI_MOTIF";
/// Zeilenabstand (Faktor, 1 = normal)
pub const P_LINE_SPACING: &str = "MINDFREI_LINE_SPACING";
/// Art der Unterstreichung; nur, wenn sie keine einfache Linie ist
pub const P_UNDERLINE: &str = "MINDFREI_UNDERLINE";
/// Art des Durchstreichens; nur, wenn es keine einfache Linie ist
pub const P_STRIKE: &str = "MINDFREI_STRIKE";
/// Kapitälchen oder Großbuchstaben (`small`, `all`); der Text selbst bleibt, wie er ist
pub const P_CAPS: &str = "MINDFREI_CAPS";
/// Zeichenabstand in Punkt
pub const P_LETTER_SPACING: &str = "MINDFREI_LETTER_SPACING";
/// Erinnerung (JJJJ-MM-TT HH:MM)
pub const P_REMIND: &str = "MINDFREI_REMIND";
/// Hintergrundbild der Map (am zentralen Thema; data:-Adresse oder Pfad)
pub const P_BG_IMAGE: &str = "MINDFREI_BGIMAGE";
/// Aufgabe ist ein Meilenstein („true“); „false“ hält eine eintägige Aufgabe als Balken fest
pub const P_MILESTONE: &str = "MINDFREI_MILESTONE";
/// Verschiebung der ganzen Map auf der Arbeitsfläche („x y“, am zentralen Thema)
pub const P_MAP_SHIFT: &str = "MINDFREI_MAP_SHIFT";
/// Vorgänger der Aufgabe: Kennungen mit Leerzeichen getrennt, wahlweise mit `@Arbeitstage` Abstand
pub const P_AFTER: &str = "MINDFREI_AFTER";
/// Ursprünglicher Plan der Aufgabe zum Vergleich: `Start/Ende` als JJJJ-MM-TT
pub const P_BASELINE: &str = "MINDFREI_BASELINE";
pub const COMMENT: &str = "Kommentar";
pub const TASK_START: &str = "Start";
pub const TASK_END: &str = "Ende";
pub const TASK_OWNER: &str = "Verantwortlich";
pub const TASK_PROGRESS: &str = "Fortschritt";
pub const TASK_KEYS: [&str; 4] = [TASK_START, TASK_END, TASK_OWNER, TASK_PROGRESS];

/// Zeilenumbruch in einer Zelle, wie er in der Datei steht (Zeilen der Tabelle trennt `\n`).
const CELL_BREAK: char = '\u{2028}';

/// Tabelle als Text: Zellen durch Tabulator, Zeilen durch Zeilenumbruch getrennt.
pub fn encode_table(t: &[Vec<String>]) -> String {
    t.iter().map(|r| r.iter().map(|c| c.trim().replace(['\t', '\r'], " ").replace('\n', "\u{2028}")).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
}

/// Gemeinsamer Import für Tabelleneditor und Befehl. Trennzeichen in
/// Anführungszeichen sind Zellinhalt, doppelte Anführungszeichen ein Zeichen.
pub fn parse_table(input: &str) -> Result<Vec<Vec<String>>, String> {
    use crate::table::{MAX_COLS, MAX_ROWS};
    let input = input.trim_matches(['\r', '\n']);
    if input.trim().is_empty() {
        return Err("Keine Tabellendaten".into());
    }
    let mut quoted = false;
    let mut sep = ',';
    let mut before = sep;
    for ch in input.chars() {
        match ch {
            // nur am Anfang einer Zelle öffnet es: In „Rohr 5"“ gehört es zum Text
            '"' if quoted || matches!(before, ',' | ';' | '"') => quoted = !quoted,
            '"' => {
                before = ' ';
                continue;
            }
            '\r' | '\n' if !quoted => break,
            '\t' if !quoted => { sep = '\t'; break; }
            ';' if !quoted => sep = ';',
            _ => {}
        }
        before = ch;
    }
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut chars = input.chars().chain(std::iter::once('\n')).peekable();
    quoted = false;
    while let Some(ch) = chars.next() {
        if ch == '\r' && chars.peek() == Some(&'\n') {
            continue;
        }
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted || cell.is_empty() => quoted = !quoted,
            _ if !quoted && (ch == sep || matches!(ch, '\n' | '\r')) => {
                row.push(cell.trim().to_owned());
                cell.clear();
                if row.len() > MAX_COLS || rows.len() >= MAX_ROWS {
                    return Err(format!("höchstens {MAX_ROWS} Zeilen und {MAX_COLS} Spalten"));
                }
                if ch != sep {
                    rows.push(std::mem::take(&mut row));
                }
            }
            '\n' | '\r' => cell.push('\n'),
            '\t' => cell.push(' '),
            _ => cell.push(ch),
        }
    }
    if quoted {
        return Err("Nicht geschlossenes Anführungszeichen".into());
    }
    let cols = rows.iter().map(Vec::len).max().unwrap_or_default();
    for row in &mut rows {
        row.resize(cols, String::new());
    }
    Ok(rows)
}

/// Gegenstück zu [`encode_table`]; alle Zeilen werden auf gleiche Breite gebracht.
pub fn decode_table(s: &str) -> Option<Vec<Vec<String>>> {
    let mut rows: Vec<Vec<String>> = s.split('\n').map(|l| l.split('\t').map(|c| c.trim().replace(CELL_BREAK, "\n")).collect()).collect();
    let cols = rows.iter().map(Vec::len).max()?;
    // Tabellen in Knoten sind klein; riesige Angaben in einer Datei nicht aufblähen
    if cols == 0 || rows.is_empty() || cols > 200 || rows.len() > 2000 {
        return None;
    }
    for r in &mut rows {
        r.resize(cols, String::new());
    }
    Some(rows)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Map {
    pub nodes: Nodes,
    pub root: NodeId,
    #[serde(default)]
    pub arrows: Vec<Arrow>,
    #[serde(default)]
    pub style: MapStyle,
    /// Name dieser Seite (leer = „Seite 1“)
    #[serde(default)]
    pub page_title: String,
    /// weitere Seiten derselben Datei (ohne eigene Unterseiten)
    #[serde(default)]
    pub pages: Vec<Page>,
    /// Platz dieser Seite unter allen Seiten
    #[serde(default)]
    pub page_index: usize,
}

/// Eine weitere Seite einer Datei: eigene Map mit Namen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub title: String,
    pub map: Map,
}

impl Default for Map {
    fn default() -> Self {
        Self::new("Zentrales Thema")
    }
}

#[cfg(test)]
mod tests;

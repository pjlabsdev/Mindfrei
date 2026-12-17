//! Datenmodell: ein Baum aus Knoten in einer Arena.

use serde::{Deserialize, Serialize};

pub type NodeId = usize;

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
    pub image: Option<String>,
    /// Schriftgröße relativ (1.0 = Standard)
    #[serde(default)]
    pub font_scale: Option<f32>,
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
    pub alive: bool,
}

impl Node {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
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

    pub fn tags(&self) -> Vec<String> {
        self.attr(TAGS).map(|t| t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
    }

    /// Kommentare (Autor, Datum, Text) – als Attribute „Kommentar“ gespeichert
    pub fn comments(&self) -> Vec<(String, String, String)> {
        self.attributes
            .iter()
            .filter(|(k, _)| k == COMMENT)
            .map(|(_, v)| {
                let (head, text) = v.split_once(": ").unwrap_or(("", v));
                let (author, date) = head.split_once(" (").map(|(a, d)| (a.to_string(), d.trim_end_matches(')').to_string())).unwrap_or((head.to_string(), String::new()));
                (author, date, text.to_string())
            })
            .collect()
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
pub const P_BORDER: &str = "MINDFREI_BORDER";
pub const P_LINE: &str = "MINDFREI_LINE";
pub const P_FILL: &str = "MINDFREI_FILL";
pub const P_ATTACH: &str = "MINDFREI_ATTACH";
pub const P_SHAPE: &str = "MINDFREI_SHAPE";
/// Zeilenabstand (Faktor, 1 = normal)
pub const P_LINE_SPACING: &str = "MINDFREI_LINE_SPACING";
/// Erinnerung (JJJJ-MM-TT HH:MM)
pub const P_REMIND: &str = "MINDFREI_REMIND";
/// Hintergrundbild der Map (am zentralen Thema; data:-Adresse oder Pfad)
pub const P_BG_IMAGE: &str = "MINDFREI_BGIMAGE";
/// Aufgabe ist ein Meilenstein
pub const P_MILESTONE: &str = "MINDFREI_MILESTONE";
pub const COMMENT: &str = "Kommentar";
pub const TASK_START: &str = "Start";
pub const TASK_END: &str = "Ende";
pub const TASK_OWNER: &str = "Verantwortlich";
pub const TASK_PROGRESS: &str = "Fortschritt";
pub const TASK_KEYS: [&str; 4] = [TASK_START, TASK_END, TASK_OWNER, TASK_PROGRESS];

/// Tabelle als Text: Zellen durch Tabulator, Zeilen durch Zeilenumbruch getrennt.
pub fn encode_table(t: &[Vec<String>]) -> String {
    t.iter().map(|r| r.iter().map(|c| c.replace(['\t', '\n', '\r'], " ")).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
}

/// Gemeinsamer Import für Tabelleneditor und Befehl. Trennzeichen in
/// Anführungszeichen sind Zellinhalt, doppelte Anführungszeichen ein Zeichen.
pub fn parse_table(input: &str) -> Result<Vec<Vec<String>>, String> {
    let input = input.trim_matches(['\r', '\n']);
    if input.trim().is_empty() {
        return Err("Keine Tabellendaten".into());
    }
    let mut quoted = false;
    let mut sep = ',';
    for ch in input.chars() {
        match ch {
            '"' => quoted = !quoted,
            '\r' | '\n' if !quoted => break,
            '\t' if !quoted => { sep = '\t'; break; }
            ';' if !quoted => sep = ';',
            _ => {}
        }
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
                if row.len() > 20 || rows.len() >= 50 {
                    return Err("höchstens 50 Zeilen und 20 Spalten".into());
                }
                if ch != sep {
                    rows.push(std::mem::take(&mut row));
                }
            }
            '\n' | '\r' | '\t' => cell.push(' '),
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
    let mut rows: Vec<Vec<String>> = s.split('\n').map(|l| l.split('\t').map(|c| c.trim().to_string()).collect()).collect();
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

/// Beziehungspfeil zwischen zwei beliebigen Punkten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arrow {
    pub from: NodeId,
    pub to: NodeId,
    pub label: String,
    pub color: Option<String>,
    /// von Hand gebogene Linie: Ziehpunkte relativ zur Mitte von Anfangs- bzw. Zielpunkt
    #[serde(default)]
    pub bend: Option<[(f32, f32); 2]>,
    /// Aussehen der Linie (siehe `look::ArrowLook::encode`); None = Standard
    #[serde(default)]
    pub look: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutKind {
    /// Klassische Mindmap: Äste links und rechts der Mitte
    Mindmap,
    /// Alle Äste nach rechts
    Logic,
    /// Alle Äste nach links
    Left,
    /// Organigramm: von oben nach unten
    OrgChart,
    /// Baumdiagramm: Hauptäste nebeneinander, darunter eingerückte Listen
    Tree,
    /// Zeitachse: Hauptäste auf einer Linie, Unterpunkte abwechselnd oben und unten
    Timeline,
    /// Fischgräte (Ishikawa): Kopf rechts, Gräten nach links
    Fishbone,
    /// Mindmap, Hauptäste der Reihe nach im Uhrzeigersinn verteilt
    Clockwise,
    /// Hauptäste über und unter der Mitte
    UpDown,
    /// Organigramm von unten nach oben
    OrgUp,
    /// Gliederung: alles als eingerückte Liste unter der Mitte
    Outline,
    /// Baum nach oben: Hauptäste über der Mitte, Listen darüber
    TreeUp,
    /// Klammerdiagramm nach rechts
    BracketRight,
    /// Klammerdiagramm nach links
    BracketLeft,
    /// Klammerdiagramm zu beiden Seiten
    Bracket,
    /// Fischgräte mit Kopf links
    FishboneLeft,
    /// Zeitachse von oben nach unten, Hauptäste abwechselnd links und rechts
    TimelineVertical,
    /// Zeitachse in Zeilen (Schlangenlinie)
    TimelineWave,
    /// Zeitachse mit allen Unterpunkten unter der Achse
    TimelineBelow,
    /// Runde Mindmap: Hauptäste auf einem Bogen um die Mitte
    Radial,
    /// Zeilen: Hauptäste untereinander, ihre Unterpunkte nebeneinander
    Rows,
    /// Raster: Hauptäste als Kacheln in Zeilen und Spalten
    Grid,
    /// Matrix: Hauptäste als Zeilen einer Tabelle, ihre Unterpunkte in den Spalten
    Matrix,
    /// Matrix: Hauptäste als Spalten, ihre Unterpunkte in den Zeilen
    MatrixColumns,
    /// Baumtabelle: Mitte als Titel, Hauptäste als Spaltenköpfe, darunter ihre Äste
    TreeTable,
    /// Vier Ecken: Hauptäste reihum nach rechts oben, rechts unten, links unten, links oben
    FourCorners,
    /// Sonnendiagramm: jede Ebene ein Ring, Äste als Abschnitte
    Sunburst,
    /// Blasen: Äste strahlenförmig um ihren Elternpunkt, als Kreise
    Bubble,
    /// Zeitachse nach links
    TimelineLeft,
}

impl LayoutKind {
    /// Achsen dieser Anordnung sind Gitter oder Ringe (feine Linien ohne Pfeil), keine Zeitachse
    pub fn plain_axes(self) -> bool {
        matches!(self, LayoutKind::Matrix | LayoutKind::MatrixColumns | LayoutKind::TreeTable | LayoutKind::Sunburst)
    }

    pub const ALL: [LayoutKind; 29] = [
        LayoutKind::Mindmap,
        LayoutKind::Clockwise,
        LayoutKind::Radial,
        LayoutKind::UpDown,
        LayoutKind::Logic,
        LayoutKind::Left,
        LayoutKind::BracketRight,
        LayoutKind::BracketLeft,
        LayoutKind::Bracket,
        LayoutKind::OrgChart,
        LayoutKind::OrgUp,
        LayoutKind::Tree,
        LayoutKind::TreeUp,
        LayoutKind::Outline,
        LayoutKind::Rows,
        LayoutKind::Grid,
        LayoutKind::Timeline,
        LayoutKind::TimelineBelow,
        LayoutKind::TimelineVertical,
        LayoutKind::TimelineWave,
        LayoutKind::Fishbone,
        LayoutKind::FishboneLeft,
        LayoutKind::TimelineLeft,
        LayoutKind::Matrix,
        LayoutKind::MatrixColumns,
        LayoutKind::TreeTable,
        LayoutKind::FourCorners,
        LayoutKind::Sunburst,
        LayoutKind::Bubble,
    ];
    pub fn label(self) -> &'static str {
        match self {
            LayoutKind::Mindmap => "Mindmap",
            LayoutKind::Logic => "Rechts",
            LayoutKind::Left => "Links",
            LayoutKind::OrgChart => "Organigramm",
            LayoutKind::Tree => "Baum",
            LayoutKind::Timeline => "Zeitachse",
            LayoutKind::Fishbone => "Fischgräte",
            LayoutKind::Clockwise => "Uhrzeigersinn",
            LayoutKind::UpDown => "Oben und unten",
            LayoutKind::OrgUp => "Organigramm nach oben",
            LayoutKind::Outline => "Gliederung",
            LayoutKind::TreeUp => "Baum nach oben",
            LayoutKind::BracketRight => "Klammer rechts",
            LayoutKind::BracketLeft => "Klammer links",
            LayoutKind::Bracket => "Klammer beidseitig",
            LayoutKind::FishboneLeft => "Fischgräte links",
            LayoutKind::TimelineVertical => "Zeitachse senkrecht",
            LayoutKind::TimelineWave => "Zeitachse in Zeilen",
            LayoutKind::TimelineBelow => "Zeitachse einseitig",
            LayoutKind::Radial => "Rund",
            LayoutKind::Rows => "Zeilen",
            LayoutKind::Grid => "Raster",
            LayoutKind::Matrix => "Matrix (Zeilen)",
            LayoutKind::MatrixColumns => "Matrix (Spalten)",
            LayoutKind::TreeTable => "Baumtabelle",
            LayoutKind::FourCorners => "Vier Ecken",
            LayoutKind::Sunburst => "Sonnendiagramm",
            LayoutKind::Bubble => "Blasen",
            LayoutKind::TimelineLeft => "Zeitachse nach links",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            LayoutKind::Mindmap => "mindmap",
            LayoutKind::Logic => "right",
            LayoutKind::Left => "left",
            LayoutKind::OrgChart => "org",
            LayoutKind::Tree => "tree",
            LayoutKind::Timeline => "timeline",
            LayoutKind::Fishbone => "fishbone",
            LayoutKind::Clockwise => "clockwise",
            LayoutKind::UpDown => "updown",
            LayoutKind::OrgUp => "orgUp",
            LayoutKind::Outline => "outline",
            LayoutKind::TreeUp => "treeUp",
            LayoutKind::BracketRight => "bracketRight",
            LayoutKind::BracketLeft => "bracketLeft",
            LayoutKind::Bracket => "bracket",
            LayoutKind::FishboneLeft => "fishboneLeft",
            LayoutKind::TimelineVertical => "timelineVertical",
            LayoutKind::TimelineWave => "timelineWave",
            LayoutKind::TimelineBelow => "timelineBelow",
            LayoutKind::Radial => "radial",
            LayoutKind::Rows => "rows",
            LayoutKind::Grid => "grid",
            LayoutKind::Matrix => "matrix",
            LayoutKind::MatrixColumns => "matrixColumns",
            LayoutKind::TreeTable => "treeTable",
            LayoutKind::FourCorners => "fourCorners",
            LayoutKind::Sunburst => "sunburst",
            LayoutKind::Bubble => "bubble",
            LayoutKind::TimelineLeft => "timelineLeft",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_lowercase();
        Self::ALL.into_iter().find(|k| k.id().to_lowercase() == s || k.label().to_lowercase() == s || (s == "logic" && *k == LayoutKind::Logic))
    }
    /// Klammern statt Linien zu den Unterpunkten
    pub fn brackets(self) -> bool {
        matches!(self, LayoutKind::BracketRight | LayoutKind::BracketLeft | LayoutKind::Bracket)
    }
    /// Hauptäste links und rechts der Mitte frei wählbar (Seite des Punkts zählt)
    pub fn two_sided(self) -> bool {
        matches!(self, LayoutKind::Mindmap | LayoutKind::Bracket)
    }
}

/// Ausrichtung einer Anordnung: wohin die Äste von der Mitte aus wachsen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// links und rechts der Mitte
    Both,
    Right,
    Left,
    /// über und unter der Mitte
    Vertical,
    Down,
    Up,
}

impl Direction {
    pub const ALL: [Direction; 6] = [Direction::Both, Direction::Right, Direction::Left, Direction::Vertical, Direction::Down, Direction::Up];
    pub fn label(self) -> &'static str {
        match self {
            Direction::Both => "Beidseitig",
            Direction::Right => "Rechts",
            Direction::Left => "Links",
            Direction::Vertical => "Oben und unten",
            Direction::Down => "Unten",
            Direction::Up => "Oben",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Direction::Both => "both",
            Direction::Right => "right",
            Direction::Left => "left",
            Direction::Vertical => "vertical",
            Direction::Down => "down",
            Direction::Up => "up",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_lowercase();
        Self::ALL.into_iter().find(|d| d.id() == s || d.label().to_lowercase() == s)
    }
}

impl LayoutKind {
    /// Ausrichtung der Anordnung; `None`, wenn sie keine eindeutige hat (Raster, Zeilen …).
    pub fn direction(self) -> Option<Direction> {
        use LayoutKind as L;
        Some(match self {
            L::Mindmap | L::Clockwise | L::Radial | L::Bracket | L::FourCorners | L::Sunburst | L::Bubble => Direction::Both,
            L::TimelineLeft => Direction::Left,
            L::Logic | L::BracketRight | L::Timeline | L::TimelineBelow | L::TimelineWave | L::FishboneLeft => Direction::Right,
            L::Left | L::BracketLeft | L::Fishbone => Direction::Left,
            L::UpDown => Direction::Vertical,
            L::OrgChart | L::Tree | L::TimelineVertical => Direction::Down,
            L::OrgUp | L::TreeUp => Direction::Up,
            L::Rows | L::Grid | L::Outline | L::Matrix | L::MatrixColumns | L::TreeTable => return None,
        })
    }
    /// Dieselbe Art von Anordnung in der gewünschten Ausrichtung. Hat die Art keine solche
    /// Spielart, wird die Mindmap-Anordnung dieser Ausrichtung gewählt.
    pub fn with_direction(self, dir: Direction) -> LayoutKind {
        use Direction as D;
        use LayoutKind as L;
        let same = match (self, dir) {
            (L::BracketRight | L::BracketLeft | L::Bracket, D::Right) => Some(L::BracketRight),
            (L::BracketRight | L::BracketLeft | L::Bracket, D::Left) => Some(L::BracketLeft),
            (L::BracketRight | L::BracketLeft | L::Bracket, D::Both) => Some(L::Bracket),
            (L::Tree | L::TreeUp, D::Down) => Some(L::Tree),
            (L::Tree | L::TreeUp, D::Up) => Some(L::TreeUp),
            // Fischgräte: Kopf rechts heißt Gräten nach links
            (L::Fishbone | L::FishboneLeft, D::Left) => Some(L::Fishbone),
            (L::Fishbone | L::FishboneLeft, D::Right) => Some(L::FishboneLeft),
            (L::Timeline | L::TimelineBelow | L::TimelineWave | L::TimelineVertical | L::TimelineLeft, D::Right) => Some(if matches!(self, L::TimelineVertical | L::TimelineLeft) { L::Timeline } else { self }),
            (L::Timeline | L::TimelineBelow | L::TimelineWave | L::TimelineVertical | L::TimelineLeft, D::Down) => Some(L::TimelineVertical),
            (L::Timeline | L::TimelineBelow | L::TimelineWave | L::TimelineVertical | L::TimelineLeft, D::Left) => Some(L::TimelineLeft),
            (L::Clockwise | L::Radial | L::FourCorners | L::Sunburst | L::Bubble, D::Both) => Some(self),
            _ => None,
        };
        same.unwrap_or(match dir {
            D::Both => L::Mindmap,
            D::Right => L::Logic,
            D::Left => L::Left,
            D::Vertical => L::UpDown,
            D::Down => L::OrgChart,
            D::Up => L::OrgUp,
        })
    }
}

/// Form der Unterpunkte (ab Ebene 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Underline,
    Rounded,
    Rect,
    Capsule,
    Plain,
}

impl Shape {
    pub const ALL: [Shape; 5] = [Shape::Underline, Shape::Rounded, Shape::Rect, Shape::Capsule, Shape::Plain];
    pub fn label(self) -> &'static str {
        match self {
            Shape::Underline => "Unterstrichen",
            Shape::Rounded => "Abgerundet",
            Shape::Rect => "Rechteck",
            Shape::Capsule => "Kapsel",
            Shape::Plain => "Nur Text",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Shape::Underline => "underline",
            Shape::Rounded => "rounded",
            Shape::Rect => "rect",
            Shape::Capsule => "capsule",
            Shape::Plain => "plain",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == s.trim())
    }
}

/// Linienführung der Kanten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineStyle {
    Curve,
    Straight,
    Elbow,
    Taper,
    /// Winkel mit abgerundeten Ecken
    RoundElbow,
    /// Bogen: verlässt den Elternpunkt quer und läuft in den Unterpunkt ein
    Arc,
}

impl LineStyle {
    pub const ALL: [LineStyle; 6] = [LineStyle::Curve, LineStyle::Taper, LineStyle::Elbow, LineStyle::RoundElbow, LineStyle::Arc, LineStyle::Straight];
    pub fn label(self) -> &'static str {
        match self {
            LineStyle::Curve => "Kurve",
            LineStyle::Straight => "Gerade",
            LineStyle::Elbow => "Winkel",
            LineStyle::Taper => "Spitz zulaufend",
            LineStyle::RoundElbow => "Winkel abgerundet",
            LineStyle::Arc => "Bogen",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            LineStyle::Curve => "curve",
            LineStyle::Straight => "straight",
            LineStyle::Elbow => "elbow",
            LineStyle::Taper => "taper",
            LineStyle::RoundElbow => "roundElbow",
            LineStyle::Arc => "arc",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == s.trim())
    }
}

/// Gestaltung der ganzen Map – wird in der Datei mitgespeichert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapStyle {
    pub layout: LayoutKind,
    pub shape: Shape,
    pub line: LineStyle,
    /// Hauptäste und Unterpunkte durchnummerieren (1., 1.1 …)
    pub numbering: bool,
    /// Jeder Hauptast in eigener Farbe; aus = alle in der ersten Farbe
    pub rainbow: bool,
    /// Kanten in Astfarbe (sonst grau)
    pub colored_lines: bool,
    /// Farbthema der Map (Name); leer = Thema der Oberfläche
    #[serde(default)]
    pub theme: Option<String>,
    /// Seiteneinrichtung (siehe `page::PageSetup::encode`)
    #[serde(default)]
    pub page: Option<String>,
    /// Abstand zwischen Punkten (1.0 = normal)
    #[serde(default = "one")]
    pub spacing: f32,
    /// Punktraster im Hintergrund
    #[serde(default = "yes")]
    pub grid: bool,
    /// eigene Hintergrundfarbe
    #[serde(default)]
    pub background: Option<String>,
    /// Schriftart der ganzen Map (None = Standard)
    #[serde(default)]
    pub font: Option<String>,
    /// Wasserzeichen (z. B. „Entwurf“, „Vertraulich“) über der ganzen Map
    #[serde(default)]
    pub watermark: Option<String>,
    /// handgezeichneter Stil (leicht zittrige Linien und Rahmen)
    #[serde(default)]
    pub hand_drawn: bool,
    /// Hintergrundmuster (siehe `look::TEXTURES`)
    #[serde(default)]
    pub texture: Option<String>,
    /// Füllung im handgezeichneten Stil (siehe `look::SKETCH_FILLS`); None = voll
    #[serde(default)]
    pub sketch_fill: Option<String>,
    /// Farbverlauf der Arbeitsfläche: von der Hintergrundfarbe nach unten zu dieser Farbe (#rrggbb)
    #[serde(default)]
    pub gradient: Option<String>,
    /// Designvorlage wie in EdrawMind (Nummer, siehe `edraw`): Form, Füllung, Rand, Textfarbe
    /// und Linie je Ebene. None = Gestaltung über `shape`/`line`/`theme`.
    #[serde(default)]
    pub design: Option<u16>,
    /// Farbschema wie in EdrawMind (Nummer); None = das des Designs bzw. Farbthemas
    #[serde(default)]
    pub palette: Option<u16>,
}

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}

impl Default for MapStyle {
    fn default() -> Self {
        MapStyle { layout: LayoutKind::Mindmap, shape: Shape::Underline, line: LineStyle::Curve, numbering: false, rainbow: true, colored_lines: true, theme: None, page: None, spacing: 1.0, grid: true, background: None, font: None, watermark: None, hand_drawn: false, texture: None, sketch_fill: None, gradient: None, design: None, palette: None }
    }
}

impl MapStyle {
    pub fn encode(&self) -> String {
        let mut s = format!(
            "layout={};shape={};line={};numbering={};rainbow={};coloredLines={}",
            self.layout.id(),
            self.shape.id(),
            self.line.id(),
            self.numbering,
            self.rainbow,
            self.colored_lines
        );
        if let Some(t) = &self.theme {
            s.push_str(&format!(";theme={}", t.replace([';', '='], "")));
        }
        if let Some(p) = &self.page {
            s.push_str(&format!(";page={}", p.replace([';', '='], "")));
        }
        if (self.spacing - 1.0).abs() > 0.01 {
            s.push_str(&format!(";spacing={}", self.spacing));
        }
        if !self.grid {
            s.push_str(";grid=false");
        }
        if let Some(b) = &self.background {
            s.push_str(&format!(";background={b}"));
        }
        if let Some(f) = &self.font {
            s.push_str(&format!(";font={}", f.replace([';', '='], "")));
        }
        if let Some(w) = &self.watermark {
            s.push_str(&format!(";watermark={}", w.replace([';', '='], " ")));
        }
        if self.hand_drawn {
            s.push_str(";handDrawn=true");
        }
        if let Some(t) = &self.texture {
            s.push_str(&format!(";texture={t}"));
        }
        if let Some(f) = &self.sketch_fill {
            s.push_str(&format!(";sketchFill={f}"));
        }
        if let Some(g) = &self.gradient {
            s.push_str(&format!(";gradient={g}"));
        }
        if let Some(d) = self.design {
            s.push_str(&format!(";design={d}"));
        }
        if let Some(p) = self.palette {
            s.push_str(&format!(";palette={p}"));
        }
        s
    }
    pub fn decode(s: &str) -> Self {
        let mut st = MapStyle::default();
        for part in s.split(';') {
            let Some((k, v)) = part.split_once('=') else { continue };
            match k.trim() {
                "layout" => st.layout = LayoutKind::parse(v).unwrap_or(st.layout),
                "shape" => st.shape = Shape::parse(v).unwrap_or(st.shape),
                "line" => st.line = LineStyle::parse(v).unwrap_or(st.line),
                "numbering" => st.numbering = v.trim() == "true",
                "rainbow" => st.rainbow = v.trim() != "false",
                "coloredLines" => st.colored_lines = v.trim() != "false",
                "theme" => st.theme = Some(v.trim().to_string()).filter(|t| !t.is_empty()),
                "page" => st.page = Some(v.trim().to_string()).filter(|t| !t.is_empty()),
                "spacing" => st.spacing = v.trim().parse::<f32>().ok().filter(|x| x.is_finite()).unwrap_or(1.0).clamp(0.4, 3.0),
                "grid" => st.grid = v.trim() != "false",
                "background" => st.background = crate::theme::valid_color(v),
                "font" => st.font = crate::fonts::canonical(v.trim()).map(String::from),
                "watermark" => st.watermark = Some(v.trim().to_string()).filter(|t| !t.is_empty()),
                "handDrawn" => st.hand_drawn = v.trim() == "true",
                "texture" => st.texture = crate::look::TEXTURES.iter().find(|t| **t == v.trim()).map(|t| t.to_string()),
                "sketchFill" => st.sketch_fill = crate::look::SKETCH_FILLS.iter().find(|t| **t == v.trim()).map(|t| t.to_string()),
                "gradient" => st.gradient = crate::theme::valid_color(v),
                "design" => st.design = crate::edraw::design_named(v).map(|d| d.id),
                "palette" => st.palette = crate::edraw::palette_named(v).map(|p| p.id),
                _ => {}
            }
        }
        st
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Map {
    pub nodes: Vec<Node>,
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

impl Map {
    pub fn new(root_text: &str) -> Self {
        Self { nodes: vec![Node::new(root_text)], root: 0, arrows: Vec::new(), style: MapStyle::default(), page_title: String::new(), pages: Vec::new(), page_index: 0 }
    }

    /// Anzahl der Seiten (diese eingeschlossen).
    pub fn page_count(&self) -> usize {
        self.pages.len() + 1
    }

    /// Name der aktuellen Seite.
    pub fn title_of_page(&self) -> String {
        if self.page_title.trim().is_empty() { format!("Seite {}", self.page_index.min(self.pages.len()) + 1) } else { self.page_title.clone() }
    }

    /// Alle Seitennamen in Reihenfolge (die aktuelle an ihrer Stelle).
    pub fn page_titles(&self) -> Vec<String> {
        let mut v: Vec<String> = self.pages.iter().map(|p| p.title.clone()).collect();
        v.insert(self.page_index.min(v.len()), self.title_of_page());
        for (i, t) in v.iter_mut().enumerate() {
            if t.trim().is_empty() {
                *t = format!("Seite {}", i + 1);
            }
        }
        v
    }

    /// Wechselt zur Seite `j` (0-basiert, in Dateireihenfolge).
    pub fn switch_page(&mut self, j: usize) -> Result<(), String> {
        let n = self.page_count();
        if j >= n {
            return Err(format!("Seite {} gibt es nicht ({n} Seiten)", j.saturating_add(1)));
        }
        let at = self.page_index.min(self.pages.len());
        if j == at {
            return Ok(());
        }
        let title = self.title_of_page();
        let mut pages = std::mem::take(&mut self.pages);
        self.page_title.clear();
        let target = if j < at { j } else { j - 1 };
        let next = pages.remove(target);
        let old = std::mem::replace(self, next.map);
        pages.insert(if j < at { at - 1 } else { at }, Page { title, map: old });
        self.page_title = next.title;
        self.pages = pages;
        self.page_index = j;
        Ok(())
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id]
    }

    /// Tiefste Ebene (ohne Rekursion).
    pub fn max_depth(&self) -> usize {
        let mut best = 0;
        let mut stack = vec![(self.root, 0usize)];
        while let Some((id, d)) = stack.pop() {
            best = best.max(d);
            stack.extend(self.nodes[id].children.iter().map(|&c| (c, d + 1)));
        }
        best
    }

    /// Fehler, wenn die Map tiefer verschachtelt ist, als Layout und Export sicher verarbeiten.
    pub fn check_depth(&self) -> Result<(), String> {
        let d = self.max_depth();
        if d > MAX_DEPTH {
            Err(format!("Die Map ist {d} Ebenen tief verschachtelt – Mindfrei verarbeitet höchstens {MAX_DEPTH} Ebenen."))
        } else {
            Ok(())
        }
    }

    pub fn depth(&self, mut id: NodeId) -> usize {
        let mut d = 0;
        while let Some(p) = self.nodes[id].parent {
            id = p;
            d += 1;
        }
        d
    }

    /// Hauptast (Kind der Wurzel), zu dem ein Knoten gehört.
    pub fn branch_of(&self, mut id: NodeId) -> Option<NodeId> {
        if id == self.root {
            return None;
        }
        while let Some(p) = self.nodes[id].parent {
            if p == self.root {
                return Some(id);
            }
            id = p;
        }
        None
    }

    pub fn side_of(&self, id: NodeId) -> Side {
        self.branch_of(id).map(|b| self.nodes[b].side).unwrap_or(Side::Right)
    }

    /// Fügt ein Kind ans Ende an. Neue Hauptäste kommen auf die schwächer besetzte Seite.
    pub fn add_child(&mut self, parent: NodeId, text: &str) -> NodeId {
        let mut n = Node::new(text);
        n.parent = Some(parent);
        if parent == self.root {
            let (l, r) = self.nodes[self.root]
                .children
                .iter()
                .fold((0, 0), |(l, r), &c| match self.nodes[c].side {
                    Side::Left => (l + 1, r),
                    Side::Right => (l, r + 1),
                });
            n.side = if l < r { Side::Left } else { Side::Right };
        }
        let id = self.nodes.len();
        self.nodes.push(n);
        self.nodes[parent].children.push(id);
        self.nodes[parent].folded = false;
        id
    }

    /// Fügt einen Geschwisterknoten direkt nach `after` ein.
    pub fn add_sibling(&mut self, after: NodeId, text: &str) -> Option<NodeId> {
        let parent = self.nodes[after].parent?;
        let mut n = Node::new(text);
        n.parent = Some(parent);
        n.side = self.nodes[after].side;
        let id = self.nodes.len();
        self.nodes.push(n);
        let pos = self.nodes[parent].children.iter().position(|&c| c == after).unwrap_or(0);
        self.nodes[parent].children.insert(pos + 1, id);
        Some(id)
    }

    /// Entfernt einen Knoten samt Unterbaum. Liefert den Knoten, der danach ausgewählt werden soll.
    pub fn remove(&mut self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes[id].parent?;
        let siblings = &mut self.nodes[parent].children;
        let pos = siblings.iter().position(|&c| c == id)?;
        siblings.remove(pos);
        let next = if siblings.is_empty() {
            parent
        } else {
            siblings[pos.min(siblings.len() - 1)]
        };
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            self.nodes[n].alive = false;
            stack.extend(self.nodes[n].children.iter().copied());
        }
        let nodes = &self.nodes;
        self.arrows.retain(|a| nodes[a.from].alive && nodes[a.to].alive);
        Some(next)
    }

    /// Verschiebt einen Knoten innerhalb seiner Geschwister um `delta`.
    pub fn move_within(&mut self, id: NodeId, delta: i32) {
        let Some(parent) = self.nodes[id].parent else { return };
        let ch = &mut self.nodes[parent].children;
        let Some(pos) = ch.iter().position(|&c| c == id) else { return };
        let new = (pos as i32 + delta).clamp(0, ch.len() as i32 - 1) as usize;
        if new != pos {
            ch.remove(pos);
            ch.insert(new, id);
        }
    }

    /// Hängt einen Knoten an einen neuen Elternknoten (Drag & Drop).
    pub fn reparent(&mut self, id: NodeId, new_parent: NodeId) -> bool {
        let ok = |n: NodeId| n < self.nodes.len() && self.nodes[n].alive;
        if !ok(id) || !ok(new_parent) || id == self.root || id == new_parent || self.is_ancestor(id, new_parent) {
            return false;
        }
        let Some(old) = self.nodes[id].parent else { return false };
        self.nodes[old].children.retain(|&c| c != id);
        self.nodes[id].parent = Some(new_parent);
        self.nodes[new_parent].children.push(id);
        self.nodes[new_parent].folded = false;
        true
    }

    pub fn is_ancestor(&self, anc: NodeId, mut id: NodeId) -> bool {
        while let Some(p) = self.nodes[id].parent {
            if p == anc {
                return true;
            }
            id = p;
        }
        false
    }

    /// Alle lebenden Knoten in Vorordnung.
    pub fn preorder(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![self.root];
        while let Some(n) = stack.pop() {
            out.push(n);
            for &c in self.nodes[n].children.iter().rev() {
                stack.push(c);
            }
        }
        out
    }

    pub fn count(&self) -> usize {
        self.preorder().len()
    }

    /// Kompaktiert die Arena (entfernt gelöschte Knoten). Liefert eine Abbildung alt → neu.
    pub fn compact(&mut self) -> Vec<Option<NodeId>> {
        let order = self.preorder();
        let mut map = vec![None; self.nodes.len()];
        for (new, &old) in order.iter().enumerate() {
            map[old] = Some(new);
        }
        let mut nodes = Vec::with_capacity(order.len());
        for &old in &order {
            let mut n = self.nodes[old].clone();
            n.parent = n.parent.and_then(|p| map[p]);
            n.children = n.children.iter().filter_map(|&c| map[c]).collect();
            nodes.push(n);
        }
        self.nodes = nodes;
        self.root = 0;
        self.arrows = self
            .arrows
            .iter()
            .filter_map(|a| Some(Arrow { from: map.get(a.from).copied().flatten()?, to: map.get(a.to).copied().flatten()?, ..a.clone() }))
            .collect();
        map
    }

    /// Hauptäste, die nicht frei schweben.
    pub fn attached_children(&self, id: NodeId) -> Vec<NodeId> {
        self.nodes[id].children.iter().copied().filter(|&c| self.nodes[c].free.is_none()).collect()
    }

    /// Nummer eines Punkts wie „2.1.3“ (freie Themen und das zentrale Thema haben keine).
    pub fn number(&self, id: NodeId) -> Option<String> {
        let mut parts = Vec::new();
        let mut cur = id;
        while let Some(p) = self.nodes[cur].parent {
            if self.nodes[cur].free.is_some() {
                return None;
            }
            let sibs = if p == self.root { self.attached_children(p) } else { self.nodes[p].children.clone() };
            parts.push(sibs.iter().position(|&c| c == cur)? + 1);
            cur = p;
        }
        if parts.is_empty() {
            return None;
        }
        parts.reverse();
        Some(parts.iter().map(|n| n.to_string()).collect::<Vec<_>>().join("."))
    }

    /// Eindeutige Kennung für die Datei (ID_…), bei Bedarf neu vergeben.
    pub fn ensure_uid(&mut self, id: NodeId) -> String {
        if self.nodes[id].uid.is_empty() {
            let mut n = id + 1;
            loop {
                let cand = format!("ID_{}", 100000 + n);
                if !self.nodes.iter().any(|x| x.uid == cand) {
                    self.nodes[id].uid = cand;
                    break;
                }
                n += 7919;
            }
        }
        self.nodes[id].uid.clone()
    }

    /// Sortiert die Unterpunkte alphabetisch.
    pub fn sort_children(&mut self, id: NodeId) {
        let mut ch = self.nodes[id].children.clone();
        ch.sort_by_key(|&c| self.nodes[c].text.to_lowercase());
        self.nodes[id].children = ch;
    }

    /// Verteilt die Hauptäste gleichmäßig auf beide Seiten.
    pub fn balance(&mut self) {
        let kids = self.attached_children(self.root);
        let half = kids.len().div_ceil(2);
        for (i, c) in kids.into_iter().enumerate() {
            self.nodes[c].side = if i < half { Side::Right } else { Side::Left };
        }
    }

    pub fn find(&self, query: &str) -> Vec<NodeId> {
        let q = query.to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.preorder()
            .into_iter()
            .filter(|&id| {
                let n = &self.nodes[id];
                n.text.to_lowercase().contains(&q)
                    || n.note.to_lowercase().contains(&q)
                    || n.attributes.iter().any(|(_, v)| v.to_lowercase().contains(&q))
            })
            .collect()
    }
}



/// Eine Gruppe der Symbolbibliothek. In einer ausschließenden Gruppe (Skalen wie Priorität,
/// Ampel oder Bewertung) trägt ein Punkt höchstens ein Symbol.
pub struct IconGroup {
    pub title: &'static str,
    pub exclusive: bool,
    /// (Name in der Datei, deutsche Bezeichnung)
    pub icons: &'static [(&'static str, &'static str)],
}

const fn g(title: &'static str, exclusive: bool, icons: &'static [(&'static str, &'static str)]) -> IconGroup {
    IconGroup { title, exclusive, icons }
}

/// Die Symbolbibliothek: alle Symbole, die Mindfrei zeichnen kann. Namen bekannter Symbole folgen
/// Freeplane, die Skalen (Pfeile, Ampeln, Formen, Kennzeichen, Bewertungen) den Symbolsätzen
/// einer Tabellenkalkulation.
pub const ICON_GROUPS: &[IconGroup] = &[
    g("Priorität", true, &[("full-1", "Priorität 1"), ("full-2", "Priorität 2"), ("full-3", "Priorität 3"), ("full-4", "Priorität 4"), ("full-5", "Priorität 5"), ("full-6", "Priorität 6"), ("full-7", "Priorität 7"), ("full-8", "Priorität 8"), ("full-9", "Priorität 9"), ("full-10", "Priorität 10")]),
    g("Fortschritt", true, &[("0%", "Fortschritt 0%"), ("12.5%", "Fortschritt 12,5%"), ("25%", "Fortschritt 25%"), ("37.5%", "Fortschritt 37,5%"), ("50%", "Fortschritt 50%"), ("62.5%", "Fortschritt 62,5%"), ("75%", "Fortschritt 75%"), ("87.5%", "Fortschritt 87,5%"), ("100%", "Fortschritt 100%")]),
    g("Aufgabe", true, &[("todo-open", "Offen"), ("todo-done", "Erledigt (abgehakt)")]),
    g("Monat", true, &[("month-1", "Januar"), ("month-2", "Februar"), ("month-3", "März"), ("month-4", "April"), ("month-5", "Mai"), ("month-6", "Juni"), ("month-7", "Juli"), ("month-8", "August"), ("month-9", "September"), ("month-10", "Oktober"), ("month-11", "November"), ("month-12", "Dezember")]),
    g("Wochentag", true, &[("day-1", "Montag"), ("day-2", "Dienstag"), ("day-3", "Mittwoch"), ("day-4", "Donnerstag"), ("day-5", "Freitag"), ("day-6", "Samstag"), ("day-7", "Sonntag")]),
    g("Beteiligte", true, &[("avatar-1", "Person 1"), ("avatar-2", "Person 2"), ("avatar-3", "Person 3"), ("avatar-4", "Person 4"), ("avatar-5", "Person 5"), ("avatar-6", "Person 6"), ("avatar-7", "Person 7")]),
    g("Flaggen", false, &[("flag", "Flagge rot"), ("flag-orange", "Flagge orange"), ("flag-yellow", "Flagge gelb"), ("flag-green", "Flagge grün"), ("flag-blue", "Flagge blau"), ("flag-pink", "Flagge rosa"), ("flag-purple", "Flagge lila"), ("flag-black", "Flagge schwarz")]),
    g("Pfeile", true, &[("arrow-up", "Pfeil nach oben"), ("arrow-up-right", "Pfeil schräg nach oben"), ("arrow-right", "Pfeil nach rechts"), ("arrow-down-right", "Pfeil schräg nach unten"), ("arrow-down", "Pfeil nach unten")]),
    g("Graue Pfeile", true, &[("arrow-gray-up", "Grauer Pfeil nach oben"), ("arrow-gray-up-right", "Grauer Pfeil schräg nach oben"), ("arrow-gray-right", "Grauer Pfeil nach rechts"), ("arrow-gray-down-right", "Grauer Pfeil schräg nach unten"), ("arrow-gray-down", "Grauer Pfeil nach unten")]),
    g("Tendenz", true, &[("trend-up", "Steigend"), ("trend-flat", "Gleichbleibend"), ("trend-down", "Fallend")]),
    g("Ampel", true, &[("light-green", "Ampel grün"), ("light-yellow", "Ampel gelb"), ("light-red", "Ampel rot"), ("light-black", "Ampel aus")]),
    g("Ampel mit Rahmen", true, &[("lamp-green", "Ampel grün mit Rahmen"), ("lamp-yellow", "Ampel gelb mit Rahmen"), ("lamp-red", "Ampel rot mit Rahmen")]),
    g("Formen", true, &[("sign-green", "Kreis grün"), ("sign-yellow", "Dreieck gelb"), ("sign-red", "Raute rot")]),
    g("Rot bis Schwarz", true, &[("dot-red", "Punkt rot"), ("dot-pink", "Punkt rosa"), ("dot-gray", "Punkt grau"), ("dot-black", "Punkt schwarz")]),
    g("Kennzeichen", true, &[("button_ok", "Erledigt"), ("circle-exclaim", "Achtung"), ("button_cancel", "Abgelehnt")]),
    g("Kennzeichen ohne Kreis", true, &[("mark-check", "Häkchen"), ("mark-exclaim", "Ausrufezeichen"), ("mark-cross", "Kreuz")]),
    g("Bewertung", true, &[("star-empty", "Stern leer"), ("star-half", "Stern halb"), ("star-full", "Stern voll")]),
    g("Balken", true, &[("bars-0", "Balken 0 von 4"), ("bars-1", "Balken 1 von 4"), ("bars-2", "Balken 2 von 4"), ("bars-3", "Balken 3 von 4"), ("bars-4", "Balken 4 von 4")]),
    g("Viertel", true, &[("quarter-0", "Viertel 0 von 4"), ("quarter-1", "Viertel 1 von 4"), ("quarter-2", "Viertel 2 von 4"), ("quarter-3", "Viertel 3 von 4"), ("quarter-4", "Viertel 4 von 4")]),
    g("Kästchen", true, &[("boxes-0", "Kästchen 0 von 4"), ("boxes-1", "Kästchen 1 von 4"), ("boxes-2", "Kästchen 2 von 4"), ("boxes-3", "Kästchen 3 von 4"), ("boxes-4", "Kästchen 4 von 4")]),
    g("Zeichen", false, &[("yes", "Wichtig"), ("help", "Frage"), ("info", "Information"), ("idea", "Idee"), ("messagebox_warning", "Warnung"), ("stop-sign", "Stopp"), ("bookmark", "Stern"), ("heart", "Herz"), ("lightning", "Blitz"), ("thumb-up", "Daumen hoch"), ("thumb-down", "Daumen runter")]),
    g("Farbige Sterne", false, &[("star-red", "Stern rot"), ("star-orange", "Stern orange"), ("star-green", "Stern grün"), ("star-blue", "Stern blau"), ("star-purple", "Stern lila")]),
    g("Gesichter", false, &[("smiley-good", "Gut"), ("smiley-neutral", "Neutral"), ("smily_bad", "Schlecht"), ("smiley-laugh", "Lachend"), ("smiley-surprise", "Überrascht"), ("smiley-angry", "Verärgert")]),
    g("Personen", false, &[("male1", "Person"), ("female1", "Frau"), ("group", "Gruppe")]),
    g("Industrie", false, &[("ind-gear", "Zahnrad"), ("ind-factory", "Fabrik"), ("ind-wrench", "Schraubenschlüssel"), ("ind-hammer", "Hammer"), ("ind-robot", "Roboter"), ("ind-conveyor", "Förderband"), ("ind-forklift", "Stapler"), ("ind-truck", "Lkw"), ("ind-package", "Paket"), ("ind-crane", "Kran"), ("ind-valve", "Ventil"), ("ind-gauge", "Manometer"), ("ind-thermometer", "Temperatur"), ("ind-oil", "Öl"), ("ind-plug", "Stecker"), ("ind-battery", "Batterie"), ("ind-sensor", "Sensor"), ("ind-magnet", "Magnet"), ("ind-lab", "Labor"), ("ind-recycle", "Kreislauf"), ("ind-quality", "Qualität"), ("ind-chart", "Kennzahl")]),
    g("Arbeitssicherheit", false, &[("safe-electric", "Warnung vor elektrischer Spannung"), ("safe-fire", "Warnung vor Brandgefahr"), ("safe-toxic", "Warnung vor giftigen Stoffen"), ("safe-hot", "Warnung vor heißer Oberfläche"), ("safe-radiation", "Warnung vor Strahlung"), ("safe-helmet", "Schutzhelm tragen"), ("safe-goggles", "Schutzbrille tragen"), ("safe-gloves", "Schutzhandschuhe tragen"), ("safe-ear", "Gehörschutz tragen"), ("safe-no-entry", "Zutritt verboten"), ("safe-no-fire", "Feuer verboten"), ("safe-no-smoking", "Rauchen verboten"), ("safe-first-aid", "Erste Hilfe"), ("safe-exit", "Notausgang"), ("safe-fire-extinguisher", "Feuerlöscher"), ("safe-stop", "Not-Halt")]),
    g("Sonstiges", false, &[("calendar", "Termin"), ("clock", "Zeit"), ("attach", "Anhang"), ("Mail", "E-Mail"), ("list", "Liste"), ("phone", "Telefon"), ("home", "Haus"), ("pencil", "Stift"), ("password", "Schlüssel"), ("encrypted", "Schloss"), ("money", "Geld"), ("bell", "Glocke"), ("pin", "Ort"), ("target", "Ziel"), ("trophy", "Pokal"), ("launch", "Rakete")]),
];

/// Alle Symbolnamen der Bibliothek.
pub fn icons() -> impl Iterator<Item = &'static str> {
    ICON_GROUPS.iter().flat_map(|g| g.icons.iter().map(|(n, _)| *n))
}

/// Gruppe eines Symbols.
pub fn icon_group(name: &str) -> Option<&'static IconGroup> {
    ICON_GROUPS.iter().find(|g| g.icons.iter().any(|(n, _)| *n == name))
}

/// Deutsche Bezeichnung eines Symbols.
pub fn icon_label(name: &str) -> Option<&'static str> {
    ICON_GROUPS.iter().flat_map(|g| g.icons.iter()).find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Datum als JJJJ-MM-TT oder TT.MM.JJJJ prüfen und als JJJJ-MM-TT zurückgeben.
pub fn normalize_date(s: &str) -> Option<String> {
    let s = s.trim();
    let (y, m, d): (i32, u32, u32) = if let Some((y, rest)) = s.split_once('-') {
        let (m, d) = rest.split_once('-')?;
        (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
    } else {
        let mut it = s.split('.').filter(|x| !x.is_empty());
        let d = it.next()?.parse().ok()?;
        let m = it.next()?.parse().ok()?;
        let y = it.next()?.parse().ok()?;
        (y, m, d)
    };
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => return None,
    };
    ((1900..=2200).contains(&y) && (1..=days).contains(&d)).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Höchste Verschachtelungstiefe. Layout, Dateiformate und Exporte arbeiten rekursiv und holen sich
/// über [`deep`] bei Bedarf mehr Stapel – die Grenze schützt nur vor unsinnig tiefen Dateien.
pub const MAX_DEPTH: usize = 10_000;

/// Führt einen rekursiven Schritt aus und vergrößert vorher den Stapel, wenn er knapp wird
/// (Hauptthread unter Windows: 1 MB). So bleiben Maps mit Tausenden Ebenen ohne Absturz.
/// Führt eine Arbeit, deren Rekursion nicht in eigener Hand liegt (JSON-Bäume), auf einem eigenen
/// großen Stapel aus – nur bei tiefen Maps; der Speicher wird lediglich reserviert.
pub fn deep_stack<R>(f: impl FnOnce() -> R) -> R {
    stacker::grow(512 * 1024 * 1024, f)
}

#[inline]
pub fn deep<R>(f: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, f)
}

/// Grundschriftgröße je Ebene (Bildschirmpunkte); `font_scale` multipliziert sie.
pub fn base_font_size(depth: usize) -> f32 {
    match depth {
        0 => 22.0,
        1 => 16.0,
        _ => 14.0,
    }
}

/// Schriftgrößen der Auswahlliste (wie im Menüband von GridCraft/Excel).
/// Nächste Größe der Liste (`delta` > 0 größer, sonst kleiner), wie „Schrift vergrößern“ in
/// Office; jenseits der Liste 96 bzw. 6 pt.
pub fn font_step(cur: f32, delta: i64) -> f32 {
    let mut v = cur;
    for _ in 0..delta.unsigned_abs().min(20) {
        v = if delta > 0 {
            FONT_SIZES.iter().copied().find(|&x| x > v + 0.25).unwrap_or(v.max(96.0))
        } else {
            FONT_SIZES.iter().rev().copied().find(|&x| x < v - 0.25).unwrap_or(v.min(6.0))
        };
    }
    v
}

/// Bereich des Schriftfaktors: alles, was 6–96 pt auf irgendeiner Ebene ergeben (6 pt am
/// zentralen Thema bis 96 pt an einem Unterpunkt). Lesen und Setzen nutzen denselben Bereich,
/// sonst änderte Speichern und Öffnen die Größe.
pub const FONT_SCALE_MIN: f32 = 6.0 / 22.0;
pub const FONT_SCALE_MAX: f32 = 96.0 / 14.0;

pub const FONT_SIZES: [f32; 16] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// Entfernt Steuerzeichen, die in XML nicht erlaubt sind (aus Word/PowerPoint eingefügt).
/// Weicher Zeilenumbruch (U+000B) wird zum Zeilenumbruch, Tab bleibt.
pub fn clean_text(s: &str) -> String {
    if !s.chars().any(|c| (c as u32) < 0x20 && c != '\n' && c != '\t') {
        return s.to_string();
    }
    s.chars()
        .filter_map(|c| match c {
            '\u{b}' | '\u{c}' => Some('\n'),
            '\r' => None,
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => None,
            c => Some(c),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direction_reaches_its_direction() {
        for kind in LayoutKind::ALL {
            for dir in Direction::ALL {
                assert_eq!(kind.with_direction(dir).direction(), Some(dir), "{kind:?} → {dir:?}");
            }
            if let Some(d) = kind.direction() {
                assert_eq!(kind.with_direction(d), kind, "{kind:?} bleibt");
            }
        }
        assert_eq!(LayoutKind::TreeUp.with_direction(Direction::Down), LayoutKind::Tree);
        assert_eq!(LayoutKind::Mindmap.with_direction(Direction::Up), LayoutKind::OrgUp);
    }

    #[test]
    fn add_remove_and_compact() {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "A");
        let b = m.add_child(m.root, "B");
        assert_ne!(m.nodes[a].side, m.nodes[b].side);
        let a1 = m.add_child(a, "A1");
        let _a2 = m.add_sibling(a1, "A2").unwrap();
        assert_eq!(m.count(), 5);
        m.remove(a);
        assert_eq!(m.count(), 2);
        m.compact();
        assert_eq!(m.nodes.len(), 2);
        assert_eq!(m.nodes[1].text, "B");
    }

    #[test]
    fn reparent_rejects_cycles() {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "A");
        let a1 = m.add_child(a, "A1");
        assert!(!m.reparent(a, a1));
        let b = m.add_child(m.root, "B");
        assert!(m.reparent(a1, b));
        assert_eq!(m.nodes[b].children, vec![a1]);
    }
}

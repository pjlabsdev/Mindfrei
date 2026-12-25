//! Gemeinsame Hilfen der Befehle: Prüfungen, Parameter, Textersetzung.

use super::*;

/// Meldung aller Befehle, die ein gesperrtes Thema unverändert lassen
pub const LOCKED: &str = "das Thema ist gesperrt (Überprüfen › Schützen hebt es auf)";

/// Überträgt das Aussehen von `from` auf `to` (Pinsel „Format übertragen“). Die Schriftgröße wird
/// in Punkt übernommen, weil die Grundgröße je Ebene verschieden ist; die Astfarbe so, wie sie an
/// der Quelle sichtbar ist (eigene oder die des Hauptasts).
/// `auto`: Ausrichtung ohne eigene Angabe an Quelle und Ziel ("left" | "center"); sie hängt an der
/// Anordnung und kommt deshalb von der Oberfläche.
pub(super) fn copy_format(map: &mut Map, from: NodeId, to: NodeId, palette: &[String], auto: [Option<&str>; 2]) {
    if from == to {
        return;
    }
    let (fd, td) = (map.depth(from), map.depth(to));
    let src = &map.nodes[from];
    let pt = crate::model::base_font_size(fd) * src.font_scale.unwrap_or(1.0);
    // derselbe Bereich wie bei „Schrift“; im Bereich, den die Datei kennt, damit Speichern nichts ändert
    let scale = (pt.clamp(crate::model::FONT_PT_MIN, crate::model::FONT_PT_MAX) / crate::model::base_font_size(td)).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX);
    // sichtbare Ausrichtung der Quelle; fest gesetzt nur, wo das Ziel sie nicht ohnehin hätte.
    // Ohne Angabe der automatischen Ausrichtungen bleibt die gespeicherte Angabe unverändert.
    let align = match (src.align.clone(), auto[0], auto[1]) {
        (Some(a), _, Some(t)) if a == t => None,
        (Some(a), _, _) => Some(a),
        (None, Some(f), Some(t)) if f != t => Some(f.to_string()),
        (None, _, _) => None,
    };
    // sichtbar fett: Hauptthemen sind es von sich aus
    let bold_src = map.is_bold(from, fd);
    let (font, bold, italic, underline, strike, text_color, background) =
        (src.font.clone(), bold_src, src.italic, src.underline, src.strike, src.text_color.clone(), src.background.clone());
    // automatische Farbe eines Hauptasts aus der Farbreihe des Designs
    let auto = |m: &Map, b: NodeId| -> Option<String> {
        let idx = if m.style.rainbow { m.nodes[m.root].children.iter().position(|&c| c == b).unwrap_or(0) } else { 0 };
        palette.get(idx % palette.len().max(1)).cloned()
    };
    // Farbe des Hauptasts: gespeichert oder automatisch
    let branch = |m: &Map, id: NodeId| -> Option<String> {
        let b = m.branch_of(id)?;
        m.nodes[b].color.clone().or_else(|| auto(m, b))
    };
    let color = (fd >= 1 && td >= 1).then(|| {
        // sichtbare Astfarbe der Quelle (eigene, sonst die ihres Hauptasts)
        let want = map.nodes[from].color.clone().or_else(|| branch(map, from));
        // was das Ziel ohne eigene Farbe zeigen würde
        let inherited = if td >= 2 { branch(map, to) } else { auto(map, to) };
        let same = want.as_deref().map(str::to_ascii_lowercase) == inherited.as_deref().map(str::to_ascii_lowercase);
        if same { None } else { want }
    });
    let n = &mut map.nodes[to];
    n.font = font;
    n.font_scale = ((scale - 1.0).abs() > 1e-3).then_some(scale);
    n.bold = bold;
    n.not_bold = !bold && td <= 1;
    n.italic = italic;
    n.underline = underline;
    n.strike = strike;
    n.align = align;
    n.text_color = text_color;
    n.background = background;
    if let Some(c) = color {
        n.color = c;
    }
}

pub fn always(_: &Session, _: NodeId) -> Result<()> {
    Ok(())
}

pub(crate) fn not_root(s: &Session, t: NodeId) -> Result<()> {
    if t == s.map.root { Err("das zentrale Thema ist ausgewählt".into()) } else { Ok(()) }
}

/// Befehle, die Punkte umhängen, die Seite wechseln oder die Anordnung ändern.
pub(super) const STRUCTURE_CMDS: &[&str] = &["node.reparent", "node.indent", "node.outdent", "node.makeMain", "node.set", "node.float", "layout.balance", "style.set", "style.design", "style.apply", "layout.direction"];

/// Wo ein Punkt hängt: Elternpunkt, frei gestellt oder nicht, Seite des Hauptasts.
type Place = (Option<NodeId>, bool, Side);

fn place(map: &Map, id: NodeId) -> Option<Place> {
    map.nodes.get(id).filter(|n| n.alive).map(|n| (n.parent, n.free.is_some(), map.side_of(id)))
}

/// Was `drop_stale_bends` vom Stand vor dem Befehl braucht; viel kleiner als eine Kopie der Map.
pub(super) struct Places {
    layout: LayoutKind,
    nodes: Vec<Option<Place>>,
}

impl Places {
    pub(super) fn of(map: &Map) -> Self {
        Places { layout: map.style.layout, nodes: (0..map.nodes.len()).map(|i| place(map, i)).collect() }
    }
}

/// Von Hand gebogene Äste sind als Versatz zu Anfang und Ende der Linie gespeichert. Hängt ein
/// Punkt woanders, wechselt er die Seite oder ändert sich die Anordnung, zeigte die alte Biegung
/// in die falsche Richtung (Schleife über den Elternpunkt): dann führt die Linie wieder automatisch.
pub(super) fn drop_stale_bends(before: &Places, after: &mut Map) {
    let relayout = before.layout != after.style.layout;
    if relayout {
        // Freie Lagen gelten für die alte Anordnung: in der neuen lägen Punkte aufeinander.
        // Freie Themen (ohne Elternlinie) bleiben an ihrer Stelle.
        for n in after.nodes.iter_mut() {
            n.offset = None;
        }
    }
    let stale: Vec<NodeId> = (0..after.nodes.len())
        .filter(|&i| after.nodes[i].alive && after.nodes[i].bend.is_some())
        // umgehängt, gelöst/eingefügt oder auf der anderen Seite
        .filter(|&i| relayout || before.nodes.get(i).copied().flatten() != place(after, i))
        .collect();
    for i in stale {
        after.nodes[i].bend = None;
    }
}

/// Nachbar davor, wie man ihn sieht: in der Zeichnung der vorige in der Reihe, mit `list` die
/// Zeile davor in der Gliederung (dort stehen linke und rechte Äste gemischt).
pub(super) fn prev_sibling(s: &Session, id: NodeId, list: bool) -> Option<NodeId> {
    let row = if list { s.map.nodes[s.map.nodes[id].parent?].children.clone() } else { s.map.row_of(id) };
    let pos = row.iter().position(|&c| c == id)?;
    pos.checked_sub(1).map(|p| row[p])
}

pub(super) fn has_prev_sibling(s: &Session, t: NodeId) -> Result<()> {
    if prev_sibling(s, t, true).is_some() { Ok(()) } else { Err("kein Nachbarpunkt davor".into()) }
}

pub(super) fn deep(s: &Session, t: NodeId) -> Result<()> {
    if s.map.depth(t) >= 2 { Ok(()) } else { Err("nur für Unterpunkte ab Ebene 2".into()) }
}

/// Unterpunkte und freie Themen können Hauptast werden, das zentrale Thema und Hauptäste nicht.
pub(super) fn can_be_main(s: &Session, t: NodeId) -> Result<()> {
    if t == s.map.root {
        Err("das zentrale Thema kann kein Hauptast werden".into())
    } else if s.map.nodes[t].parent == Some(s.map.root) && s.map.nodes[t].free.is_none() {
        Err("ist schon ein Hauptast".into())
    } else {
        Ok(())
    }
}

/// Farbparameter: `#rrggbb`, `"none"` (keine Farbe) oder fehlend/null (automatisch).
pub(crate) fn color_param(p: &Json, key: &str) -> Result<Option<String>> {
    match p.get(key).and_then(Json::as_str) {
        None => Ok(None),
        Some(c) => crate::theme::valid_color(c).map(Some).ok_or_else(|| "Farbe als #rrggbb oder none".into()),
    }
}

pub(crate) fn has_branch(s: &Session, t: NodeId) -> Result<()> {
    if s.map.depth(t) >= 1 { Ok(()) } else { Err("kein Ast ausgewählt".into()) }
}

pub(super) fn foldable(s: &Session, t: NodeId) -> Result<()> {
    not_root(s, t)?;
    if s.map.nodes[t].children.is_empty() { Err("keine Unterpunkte".into()) } else { Ok(()) }
}

pub fn can_undo(s: &Session, _: NodeId) -> Result<()> {
    if s.undo.is_empty() { Err("nichts rückgängig zu machen".into()) } else { Ok(()) }
}

pub fn can_redo(s: &Session, _: NodeId) -> Result<()> {
    if s.redo.is_empty() { Err("nichts zu wiederholen".into()) } else { Ok(()) }
}

/// Hauptast (Spalte/Gruppe) per id oder Name; fehlt er, wird er unter der Mitte angelegt.
pub(super) fn column_ref(s: &mut Session, v: Option<&Json>, default: &str) -> Result<NodeId> {
    let root = s.map.root;
    let name = match v {
        Some(Json::Number(_)) => {
            let id = s.node_ref(v)?;
            if s.map.nodes[id].parent != Some(root) {
                return Err("die Spalte muss ein Hauptast sein".into());
            }
            return Ok(id);
        }
        Some(Json::String(t)) if !t.trim().is_empty() => t.trim().to_string(),
        _ => default.to_string(),
    };
    if let Some(&c) = s.map.nodes[root].children.iter().find(|&&c| s.map.nodes[c].text.trim() == name) {
        return Ok(c);
    }
    Ok(s.map.add_child(root, &name))
}

/// Bilddatei einlesen (relativ zur Map-Datei) und als data:-Adresse zurückgeben.
pub(crate) fn embed_image(s: &Session, file: &str) -> Result<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = std::path::Path::new(file.trim_start_matches("file:"));
        let path = match (path.is_relative(), s.path.as_ref().and_then(|p| p.parent())) {
            (true, Some(dir)) if dir.join(path).exists() => dir.join(path),
            _ => path.to_path_buf(),
        };
        crate::media::embed_file(&path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (s, file);
        Err("Bilder einbetten geht hier nicht".into())
    }
}

/// Größte erlaubte Lage auf der Arbeitsfläche (verhindert inf/NaN aus riesigen Werten).
pub(super) const COORD_MAX: f32 = 1.0e6;

/// Ohne Punkte, die mit einem anderen aus `ids` ohnehin mitgehen; die Mitte nimmt niemanden mit.
pub(super) fn topmost(map: &Map, ids: &[NodeId]) -> Vec<NodeId> {
    ids.iter().copied().filter(|&i| !ids.iter().any(|&a| a != map.root && a != i && map.is_ancestor(a, i))).collect()
}

/// Koordinate aus den Parametern: endlich und begrenzt, sonst der Vorgabewert.
/// Kollisionsschutz ohne Oberfläche: Anordnung mit geschätzten Größen (wie die
/// Kommandozeile) und derselben Prüfung wie beim Ziehen in der App.
pub(super) fn avoid_move(map: &Map, ids: &[NodeId], delta: (f32, f32)) -> (f32, f32) {
    let measure = |n: NodeId, depth: usize| {
        let size = crate::model::base_font_size(depth) * map.nodes[n].font_scale.unwrap_or(1.0);
        let lines = map.nodes[n].text.lines().count().max(1) as f32;
        let width = map.nodes[n].text.lines().map(crate::layout::estimate_text_width).fold(0.0, f32::max) * size / 13.0;
        (width + 24.0, lines * size * 1.3 + 14.0)
    };
    // gebraucht werden nur die Plätze der Themen, keine Umwege der Linien
    let was = crate::route::set_quick(true);
    let layout = crate::layout::compute(map, map.style.layout, &measure);
    crate::route::set_quick(was);
    crate::layout::drag_delta(map, &layout, ids, delta, std::iter::empty(), 0.0).map_or((0.0, 0.0), |h| (h.zug.versatz.0 as f32, h.zug.versatz.1 as f32))
}

pub(crate) fn coord(p: &Json, key: &str, default: f64) -> f32 {
    p.get(key).and_then(Json::as_f64).filter(|v| v.is_finite()).unwrap_or(default).clamp(-COORD_MAX as f64, COORD_MAX as f64) as f32
}

/// Ziehpunkte `[[x1, y1], [x2, y2]]`; `null` hebt die eigene Form auf.
pub(super) fn bend_param(p: &Json, key: &str) -> std::result::Result<Option<[(f32, f32); 2]>, String> {
    let v = p.get(key).ok_or(format!("`{key}` fehlt"))?;
    if v.is_null() {
        return Ok(None);
    }
    let pt = |q: Option<&Json>| -> Option<(f32, f32)> {
        let a = q?.as_array()?;
        let f = |i: usize| a.get(i)?.as_f64().filter(|x| x.is_finite()).map(|x| x.clamp(-COORD_MAX as f64, COORD_MAX as f64) as f32);
        Some((f(0)?, f(1)?))
    };
    let arr = v.as_array().ok_or(format!("`{key}` muss [[x, y], [x, y]] oder null sein"))?;
    match (arr.len(), pt(arr.first()), pt(arr.get(1))) {
        (2, Some(a), Some(b)) => Ok(Some([a, b])),
        _ => Err(format!("`{key}` muss [[x, y], [x, y]] oder null sein")),
    }
}

pub(crate) fn str_param<'a>(p: &'a Json, k: &str) -> Option<&'a str> {
    p.get(k).and_then(Json::as_str)
}

pub(super) fn set_extras(s: &mut Session, id: NodeId, p: &Json) {
    if let Some(n) = str_param(p, "note") {
        s.map.nodes[id].note = n.into();
    }
    if let Some(l) = str_param(p, "link").filter(|l| !l.is_empty()) {
        s.map.nodes[id].link = Some(l.into());
    }
}

pub(super) fn set_text(s: &mut Session, id: NodeId, p: &Json) {
    if let Some(t) = str_param(p, "text") {
        s.map.nodes[id].text = crate::model::clean_text(t);
    }
}

/// Ersetzt `find` durch `rep` – ohne Groß-/Kleinschreibung über eine Zeichen-Zuordnung,
/// damit Zeichen, die sich beim Kleinschreiben in der Länge ändern (İ, ẞ, K), nichts zerschneiden.
/// Groß-/Kleinschreibung wie in Textverarbeitungen: Satzanfang groß, klein, GROSS, Wortanfänge groß, umkehren.
pub fn change_case(t: &str, mode: &str) -> Option<String> {
    Some(match mode {
        "lower" => t.to_lowercase(),
        "upper" => t.to_uppercase(),
        "toggle" => t.chars().flat_map(|c| if c.is_lowercase() { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() }).collect(),
        "title" | "sentence" => {
            let mut out = String::with_capacity(t.len());
            let mut start = true;
            for c in t.chars() {
                if start && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    start = false;
                } else {
                    if c.is_alphabetic() {
                        out.extend(c.to_lowercase());
                    } else {
                        out.push(c);
                    }
                    if mode == "title" && c.is_whitespace() || matches!(c, '.' | '!' | '?' | '\n') {
                        start = true;
                    }
                }
            }
            out
        }
        _ => return None,
    })
}

/// Wie „Suchen und Ersetzen“ vergleicht.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Matching {
    /// Groß- und Kleinschreibung beachten
    pub case: bool,
    /// nur ganze Wörter
    pub word: bool,
}

pub fn replace_text(t: &str, find: &str, rep: &str, all: bool, how: Matching) -> Option<String> {
    replace_counted(t, find, rep, all, how).map(|(text, _)| text)
}

/// Steht `t[start..end]` für sich, ohne Buchstaben oder Ziffern daneben? Beginnt oder endet die Stelle
/// selbst mit einem anderen Zeichen („C++“), gibt es auf dieser Seite kein Wort, zu dem sie gehören könnte.
fn whole_word(t: &str, start: usize, end: usize) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let hit = &t[start..end];
    !(word(t[..start].chars().next_back()) && word(hit.chars().next())) && !(word(hit.chars().next_back()) && word(t[end..].chars().next()))
}

pub(super) fn replace_counted(t: &str, find: &str, rep: &str, all: bool, how: Matching) -> Option<(String, usize)> {
    if find.is_empty() {
        return None;
    }
    // Suchtext und Text in gleicher Schreibweise; `back` führt jedes Byte auf seine Stelle im Original zurück
    let fold = |c: char| -> Vec<char> { if how.case { vec![c] } else { c.to_lowercase().collect() } };
    let needle: String = find.chars().flat_map(fold).collect();
    let mut hay = String::new();
    let mut back: Vec<usize> = Vec::new();
    for (i, c) in t.char_indices() {
        for x in fold(c) {
            back.extend(std::iter::repeat_n(i, x.len_utf8()));
            hay.push(x);
        }
    }
    let mut out = String::new();
    let mut pos = 0usize; // Byte im Original
    let mut search = 0usize; // Byte in `hay`
    let mut count = 0;
    while let Some(rel) = hay[search..].find(&needle) {
        let j = search + rel;
        let start = back[j];
        let last = back[j + needle.len() - 1];
        let end = last + t[last..].chars().next().map_or(0, char::len_utf8);
        if start < pos {
            search = j + needle.len();
            continue;
        }
        if how.word && !whole_word(t, start, end) {
            // die nächste Fundstelle kann schon ein Zeichen weiter beginnen
            search = j + hay[j..].chars().next().map_or(1, char::len_utf8);
            continue;
        }
        out.push_str(&t[pos..start]);
        out.push_str(rep);
        pos = end;
        count += 1;
        search = j + needle.len();
        if !all {
            break;
        }
    }
    if count == 0 {
        return None;
    }
    out.push_str(&t[pos..]);
    Some((out, count))
}

/// Heutiges Datum als TT.MM.JJJJ.
pub fn today_string() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        format!("{d:02}.{m:02}.{y}")
    }
    #[cfg(target_arch = "wasm32")]
    {
        String::new()
    }
}

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    command_specs().iter().find(|c| c.id == id)
}

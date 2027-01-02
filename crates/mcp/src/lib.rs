//! MCP-Server (Model Context Protocol, JSON-RPC 2.0 über stdio), damit KI-Agenten Mindmaps
//! lesen und bearbeiten können. Aufbau nach GridCraft (`crates/mcp`, MIT/Apache-2.0): wenige
//! bequeme Werkzeuge plus `execute_command`, das jeden Engine-Befehl ausführt, und Ressourcen
//! für Map und Befehlsliste.

mod maps;

use mindfrei_core::engine::Session;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub const PROTOCOL_VERSION: &str = "2025-06-18";
const SUPPORTED: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
pub const MAP_URI: &str = "mindfrei://map";
pub const COMMANDS_URI: &str = "mindfrei://commands";

const INSTRUCTIONS: &str = "Mindfrei ist ein Mindmap-Editor (Freeplane/FreeMind-.mm-Dateien). Punkte werden über \
`id` (Zahl), `path` (\"2/0\" = 3. Hauptast, dessen 1. Unterpunkt; \"\" = zentrales Thema) oder `find` (exakter Text) \
angesprochen. Jede Aktion ist ein Befehl: list_commands zeigt alle, execute_command führt jeden aus. Bequeme Werkzeuge: \
open_map / new_map / save_map, read_map (ganzer Baum als JSON), add_node, update_node, delete_node, move_node, \
paste_outline (eingerückter Text oder Markdown wird zu Punkten), find_nodes, export_map, undo / redo. Mehrere Mindmaps zugleich: open_map und new_map mit \
`keep: true` lassen die bisherige offen, list_maps zeigt alle, switch_map wechselt, close_map schließt; alle anderen \
Werkzeuge gelten der gerade gewählten. Beziehungen, Gestaltung, Vorlagen und Symbole lesen: Befehle inspect.arrows, \
inspect.style, inspect.templates, inspect.icons. Weitere Bereiche über execute_command: Aufgaben und Zeitplan (node.task, \
task.*, inspect.tasks), Tabellen (table.*), Bilder (image.*), Seiten (page.*), Folien (slide.*), Papier, Rahmen und Schriftkopf \
(style.paper, sheet.*, inspect.page), Raster (grid.*), eigener Standard für neue Maps und Punkte (style.setDefault, format.setDefault, inspect.defaults), \
eigene Designs (style.save, inspect.ownDesigns, style.apply, style.delete; als Datei weitergeben mit style.export und style.import), \
welche Gruppen von Designvorlagen die App zeigt oder zugeklappt hat (inspect.designGroups, style.designGroups), welche drei Designs als Favoriten vorne im Menüband stehen (inspect.designFavorites, style.designFavorite), welche Farbschemata im Fenster „Farben“ ganz oben stehen (inspect.colorFavorites, style.colorFavorite), \
kopierte Zellen als Tabelle (edit.paste mit `text` und `as: \"table\"`), Kommentare mit Antworten (inspect.comments; schreiben und antworten \
node.comment, ändern node.commentSet, auflösen node.commentResolve, löschen node.commentRemove und comment.clear), \
Änderungen nachverfolgen wie in Word (track.set schaltet die Aufzeichnung und nennt den `author`, inspect.changes liest die offenen \
Änderungen, track.accept, track.reject, track.acceptAll und track.rejectAll entscheiden sie; Gelöschtes trägt bis dahin `changed: [\"delete\"]`), \
Fundstellen und Wortzahl (inspect.matches, inspect.words; allPages für alle Seiten, auch bei edit.replace und spell.*), \
Rechtschreibung (spell.*), Makros für wiederkehrende Schritte (macro.*). Auswerten: Filter (filter.set, inspect.filter liefert die Treffer), \
Regeln fürs Aussehen (rules.*), Zahlen am Ast hochrechnen (sums.set, inspect.sums, inspect.selection für einzelne Punkte), Reihen fortsetzen (edit.series), \
doppelte Punkte (inspect.duplicates, node.mergeDuplicates), Verweise auf einen Punkt (inspect.backlinks), gespeicherte Ansichten (view.save, view.apply, inspect.views), \
eigene Vorlagen (template.save, öffnen mit file.new und `own`), Dokumenteigenschaften (file.properties), Kennwort nur zum Ändern (file.protectChanges, file.unlock), \
Quellen und Literaturverzeichnis (source.*, node.cite, inspect.sources). Fehler der App nachgehen: read_log. Änderungen \
landen erst mit save_map in der Datei. Arbeiten mehrere an derselben Datei (Cloud-Ordner), führt save_map mit `merge: true` die Fassungen zusammen; \
inspect.nearby nennt Konfliktkopien und wer die Datei offen hat, file.mergeVersions übernimmt eine Kopie mit `path`, file.putAwayCopy räumt sie nach dem Speichern in den Versionsverlauf. Beginnt der zweite Teil einer Antwort mit „Nichts geändert“, lief der Befehl \
ohne Wirkung; dahinter steht, warum.";

pub struct Server {
    /// die gewählte Mindmap, der alle Werkzeuge gelten
    pub session: Session,
    maps: maps::Maps,
    initialized: bool,
}

fn s(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}
fn n(desc: &str) -> Value {
    json!({"type": "integer", "description": desc})
}
fn target_props() -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), n("Punkt-id"));
    m.insert("path".into(), s("Pfad wie \"2/0\"; \"\" = zentrales Thema"));
    m.insert("find".into(), s("Exakter Text des Punkts"));
    m
}

fn tool(name: &str, title: &str, desc: &str, props: serde_json::Map<String, Value>, required: &[&str], read_only: bool) -> Value {
    // verwirft Daten: löschen, oder ungespeicherte Änderungen beim Öffnen/Neu
    let destructive = matches!(name, "delete_node" | "open_map" | "new_map" | "close_map" | "execute_command");
    // export_map schreibt mit `path` eine Datei
    let read_only = read_only && name != "export_map";
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props, "required": required},
        "annotations": {"readOnlyHint": read_only, "destructiveHint": destructive},
    })
}

pub fn tool_definitions() -> Vec<Value> {
    let mut v = Vec::new();
    let mut p = serde_json::Map::new();
    p.insert("path".into(), s("Pfad zur .mm-Datei"));
    p.insert("password".into(), s("Kennwort, falls die Datei geschützt ist"));
    p.insert("keep".into(), json!({"type": "boolean", "description": maps::KEEP}));
    v.push(tool("open_map", "Mindmap öffnen", "Öffnet eine .mm-Datei (Freeplane, FreeMind, Mindfrei). Ohne `keep` ersetzt sie die gewählte Mindmap.", p, &["path"], false));
    let mut p = serde_json::Map::new();
    p.insert("title".into(), s("Text des zentralen Themas"));
    p.insert("template".into(), n(&format!("Nummer der Vorlage 0–{} (0 leer, 1 Projekt, 2 Besprechung, 3 SWOT, 4 Entscheidung …; alle: Befehl inspect.templates)", mindfrei_core::templates::TEMPLATES.len() - 1)));
    p.insert("keep".into(), json!({"type": "boolean", "description": maps::KEEP}));
    v.push(tool("new_map", "Neue Mindmap", "Beginnt eine neue Mindmap, optional aus einer Vorlage. Ohne `keep` ersetzt sie die gewählte Mindmap.", p, &[], false));
    v.extend(maps::tools());
    let mut p = serde_json::Map::new();
    p.insert("path".into(), s("Zielpfad; ohne Angabe die geöffnete Datei"));
    p.insert("merge".into(), json!({"type": "boolean", "description": "Hat inzwischen jemand anders die geöffnete Datei geändert: beide Fassungen zusammenführen und speichern (nur ohne `path`)"}));
    p.insert("overwrite".into(), json!({"type": "boolean", "description": "Auch speichern, wenn ein anderes Programm die Datei seit dem Öffnen geändert hat oder am Zielpfad schon eine andere Datei liegt – deren Inhalt geht verloren"}));
    v.push(tool("save_map", "Speichern", "Speichert die Mindmap als .mm. Wurde die Datei inzwischen anderswo geändert (z. B. im geöffneten Programm), kommt ein Fehler statt sie zu überschreiben; mit `merge: true` werden beide Fassungen zusammengeführt.", p, &[], false));
    let mut p = target_props();
    p.remove("find");
    v.push(tool("read_map", "Map lesen", "Gibt den Baum (oder einen Teilbaum) als JSON zurück: Texte, Notizen, Links, Pfade und alle gesetzten Eigenschaften (Symbole, Tags, Kommentare, Aufgabe, Schrift, Form …).", p, &[], true));
    let mut p = target_props();
    p.insert("text".into(), s("Text des neuen Punkts"));
    p.insert("as".into(), json!({"type": "string", "enum": ["child", "sibling"], "description": "Unterpunkt (Standard) oder Nachbarpunkt"}));
    p.insert("note".into(), s("Notiz"));
    p.insert("link".into(), s("Link"));
    v.push(tool("add_node", "Punkt anlegen", "Legt einen Punkt unter oder neben dem Zielpunkt an. Ohne Ziel: Unterpunkt des zentralen Themas bzw. Nachbar des zuletzt angelegten Punkts.", p, &["text"], false));
    let mut p = target_props();
    for (k, d) in [("newText", "Neuer Text"), ("note", "Notiz"), ("link", "Link (\"\" entfernt)"), ("background", "Markierung #rrggbb"), ("color", "Astfarbe #rrggbb")] {
        p.insert(k.into(), s(d));
    }
    p.insert("bold".into(), json!({"type": "boolean"}));
    p.insert("folded".into(), json!({"type": "boolean"}));
    v.push(tool("update_node", "Punkt ändern", "Ändert Text, Notiz, Link, Format oder Einklappen eines Punkts.", p, &[], false));
    v.push(tool("delete_node", "Punkt löschen", "Löscht einen Punkt samt Unterpunkten.", target_props(), &[], false));
    let mut p = target_props();
    p.insert("parent".into(), s("Neuer Elternpunkt als Pfad"));
    p.insert("direction".into(), json!({"type": "string", "enum": ["up", "down"]}));
    v.push(tool("move_node", "Punkt verschieben", "Hängt einen Punkt um (parent) oder verschiebt ihn unter Geschwistern (direction).", p, &[], false));
    let mut p = target_props();
    p.insert("text".into(), s("Eingerückte Gliederung oder Markdown"));
    v.push(tool("paste_outline", "Gliederung einfügen", "Fügt eingerückten Text oder Markdown als Punkte unter dem Zielpunkt ein.", p, &["text"], false));
    let mut p = serde_json::Map::new();
    p.insert("query".into(), s("Suchtext (Teilwort, ohne Groß-/Kleinschreibung)"));
    v.push(tool("find_nodes", "Suchen", "Findet Punkte nach Text oder Notiz.", p, &["query"], true));
    let mut p = serde_json::Map::new();
    p.insert("format".into(), json!({"type": "string", "enum": ["md", "opml", "mm", "txt", "html", "docx", "xlsx", "pptx", "xmind", "mmap", "json", "km", "ics", "csv", "enex", "png", "jpg", "bmp", "tiff", "webp", "gif", "svg", "pdf", "eps", "ps"]}));
    p.insert("path".into(), s("Zieldatei; ohne Angabe kommt der Inhalt zurück (nur Textformate und SVG)"));
    p.insert("pages".into(), json!({"description": "\"current\" (Standard), \"all\" oder Seitennummern wie [1, 3]; Bilder und SVG: eine Datei je Seite", "anyOf": [{"type": "string", "enum": ["current", "all"]}, {"type": "array", "items": {"type": "integer", "minimum": 1}}]}));
    let one_of = |all: Vec<&str>, desc: &str| json!({"type": "array", "items": {"type": "string", "enum": all}, "description": desc});
    p.insert("overwrite".into(), json!({"type": "boolean", "description": "Vorhandene nummerierte Dateien ersetzen"}));
    let views = mindfrei_core::export::View::ALL.map(|v| v.1);
    p.insert("view".into(), json!({"anyOf": [{"type": "string", "enum": views}, {"type": "array", "items": {"type": "string", "enum": views}}], "description": "Gezeichnete Ansicht (Standard map) oder eine Liste davon; all = alle Ansichten mit allen Seiten und aufgeklappten Ästen, details = Notizen, Kommentare, Links und Anhänge im Wortlaut; bei Textformaten beschränkt gantt auf Aufgaben mit Datum"}));
    p.insert("branches".into(), json!({"type": "array", "items": {"type": ["integer", "string"]}, "description": "Nur diese Äste (id oder Pfad)"}));
    p.insert("levels".into(), n("Zahl der Ebenen unter dem zentralen Thema"));
    p.insert("unfold".into(), json!({"type": "boolean", "description": "Eingeklappte Äste aufklappen"}));
    p.insert("omit".into(), one_of(mindfrei_core::export::Part::ALL.iter().map(|x| x.1).collect(), "Weglassen"));
    p.insert("from".into(), s("Gantt: Beginn des Zeitraums (JJJJ-MM-TT, auch 30.12)"));
    p.insert("to".into(), s("Gantt: Ende des Zeitraums (JJJJ-MM-TT, auch 30.12)"));
    p.insert("timeline".into(), one_of(vec!["today", "year", "weeks"], "Gantt: Zusätze der Zeitachse (Standard alle)"));
    let names = |v: Vec<&str>, d: &str| json!({"type": "string", "enum": v, "description": d});
    let flag = |d: &str| json!({"type": "boolean", "description": d});
    p.insert("gantt".into(), json!({"type": "object", "additionalProperties": false, "description": "Gantt: Darstellung des gezeichneten Diagramms", "properties": {
        "scale": names(mindfrei_core::export::GanttScale::ALL.iter().map(|x| x.1).collect(), "Zeitskala; fit = ganzer Plan (Standard)"),
        "critical": flag("Kritischen Pfad hervorheben"),
        "baseline": flag("Basisplan zeigen: die mit task.keepPlan festgehaltenen Termine unter den Balken (Standard an)"),
        "overdue": flag("Überfällige Aufgaben rot"),
        "weekLabel": flag("„KW“ vor der Wochenzahl"),
        "summary": names(mindfrei_core::export::GanttSummary::ALL.iter().map(|x| x.1).collect(), "Sammelbalken über zusammengehörigen Aufgaben"),
        "summaryGrey": flag("Sammelbalken grau statt in der Astfarbe"),
        "summaryProgress": flag("Erledigten Teil der Sammelbalken dunkler zeigen"),
    }}));
    p.insert("onSheet".into(), json!({"type": "boolean", "description": "Bilder und SVG als ganzes Blatt mit Papierformat, Rahmen und Schriftkopf (style.paper); PDF immer"}));
    p.insert("sheets".into(), s("Nur diese Blätter: all, odd, even oder z. B. 1-3, 5"));
    p.insert("markup".into(), names(vec!["all", "simple", "none", "original"], "Offene Änderungen der Nachverfolgung: all = Mindmap mit Markierungen, simple = Ergebnis mit einem Strich an geänderten Punkten, none = Ergebnis, als wäre alles angenommen (Standard), original = Stand vor den Änderungen; .mm behält sie immer"));
    p.insert("perSheet".into(), json!({"type": "integer", "enum": mindfrei_core::export::PER_SHEET, "description": "So viele Seiten verkleinert auf ein Blatt"}));
    p.insert("sameSetup".into(), json!({"type": "boolean", "description": "Seiteneinrichtung der aktuellen Seite für alle Seiten"}));
    p.insert("paper".into(), json!({"type": "string", "enum": ["light", "dark"], "description": "Mindmap ohne Designvorlage auf hellem oder dunklem Papier (Standard: wie die Arbeitsfläche, ohne App hell); Designvorlagen sehen immer gleich aus"}));
    v.push(tool("export_map", "Exportieren", "Exportiert als Text, Office-Datei, Bild, SVG oder PDF (Bilder und PDF nur, wenn der Server aus mindfrei-cli läuft).", p, &["format"], true));
    v.push(tool("undo", "Rückgängig", "Macht den letzten Schritt rückgängig.", serde_json::Map::new(), &[], false));
    v.push(tool("redo", "Wiederholen", "Wiederholt einen rückgängig gemachten Schritt.", serde_json::Map::new(), &[], false));
    let mut p = serde_json::Map::new();
    p.insert("level".into(), json!({"type": "string", "enum": ["error", "warn", "info", "debug"], "description": "Diese Stufe und schlimmere; warn: nur Fehler und nicht Ausgelöstes"}));
    p.insert("summary".into(), json!({"type": "boolean", "description": "Zuerst nehmen: Überblick statt Zeilen, gleiche Probleme zusammengefasst mit Stelle im Quelltext und Nummern der Handlungen, langsame Stellen, Tempo und Speicher je Minute"}));
    p.insert("action".into(), n("Nur diese Handlung: Alles, was ein Klick ausgelöst hat, trägt dieselbe Nummer #n"));
    p.insert("before".into(), n("Mit action: auch so viele Handlungen davor, der Weg zum Fehler"));
    p.insert("context".into(), n("So viele Zeilen rund um jeden Treffer"));
    p.insert("since".into(), s("Ab diesem Zeitpunkt, geschrieben wie in den Zeilen, z. B. 2026-12-27T14:05"));
    p.insert("query".into(), s("Suchtext"));
    p.insert("limit".into(), n("Höchstens so viele der letzten Zeilen (Standard 200)"));
    p.insert("file".into(), s("Name einer älteren Logdatei; ohne Angabe die neueste"));
    v.push(tool("read_log", "Protokoll lesen", "Liest das Protokoll des Entwicklermodus der App: Klicks, was sie ausgelöst haben, was nicht und warum, alle Fehler, Dauer der großen Schritte und Speicher. Mit summary beginnen. Eingeschaltet wird es in der App unter Datei › Einstellungen › Entwickler.", p, &[], true));
    v.push(tool("list_commands", "Befehle", "Alle Engine-Befehle mit id, Bezeichnung, Menüplatz, Tastenkürzel und Parametern. `enabled`: ob ein Befehl für den angegebenen Punkt gerade geht (ohne Angabe: für den zuletzt bearbeiteten), `disabled_reason`: warum nicht.", target_props(), &[], true));
    let mut p = serde_json::Map::new();
    p.insert("command".into(), s("Befehls-id, z. B. node.addChild"));
    p.insert("params".into(), json!({"type": "object", "description": "Parameter des Befehls"}));
    v.push(tool("execute_command", "Befehl ausführen", "Führt einen beliebigen Engine-Befehl aus. Geht er nicht, nennt der Fehler den Grund.", p, &["command"], false));
    v
}

fn pick(a: &Value, keys: &[&str]) -> Value {
    let mut m = serde_json::Map::new();
    for k in keys {
        if let Some(v) = a.get(*k) {
            m.insert((*k).into(), v.clone());
        }
    }
    Value::Object(m)
}

impl Server {
    pub fn new(session: Session) -> Self {
        Server { session, maps: Default::default(), initialized: false }
    }

    fn exec(&mut self, id: &str, p: Value) -> Result<Value, String> {
        self.session.execute_headless(id, p)
    }

    pub fn call_tool(&mut self, name: &str, a: &Value) -> Result<Value, String> {
        const T: [&str; 3] = ["id", "path", "find"];
        match name {
            "open_map" => self.begin("file.open", pick(a, &["path", "password"]), a),
            "new_map" => self.begin("file.new", pick(a, &["title", "template"]), a),
            "list_maps" => Ok(self.list_maps()),
            "switch_map" => self.switch_map(a),
            "close_map" => self.close_map(a),
            "save_map" => match a.get("path") {
                Some(_) => self.exec("file.saveAs", pick(a, &["path", "overwrite"])),
                None => self.exec("file.save", pick(a, &["merge", "overwrite"])),
            },
            "read_map" => self.exec("inspect.map", pick(a, &["id", "path"])),
            "add_node" => {
                let cmd = if a.get("as").and_then(Value::as_str) == Some("sibling") { "node.addSibling" } else { "node.addChild" };
                let mut p = pick(a, &T);
                if a.get("id").is_none() && a.get("path").is_none() && a.get("find").is_none() && cmd == "node.addChild" {
                    p["path"] = json!("");
                }
                p["text"] = a.get("text").cloned().unwrap_or(json!(""));
                // Notiz und Link im selben Schritt – ein Rückgängig nimmt alles zurück
                for k in ["note", "link"] {
                    if let Some(v) = a.get(k) {
                        p[k] = v.clone();
                    }
                }
                self.exec(cmd, p)
            }
            "update_node" => self.exec("node.set", pick(a, &["id", "path", "find", "newText", "note", "link", "background", "color", "bold", "folded"])),
            "delete_node" => self.exec("node.delete", pick(a, &T)),
            "move_node" => {
                if a.get("parent").is_some() {
                    self.exec("node.reparent", pick(a, &["id", "path", "find", "parent"]))
                } else {
                    let cmd = match a.get("direction").and_then(Value::as_str) {
                        Some("up") => "node.moveUp",
                        Some("down") => "node.moveDown",
                        _ => return Err("`direction` (\"up\"/\"down\") oder `parent` fehlt".into()),
                    };
                    // wie in `read_map`: die Reihenfolge der Gliederung, nicht die der Zeichnung
                    let mut p = pick(a, &T);
                    p["list"] = json!(true);
                    self.exec(cmd, p)
                }
            }
            "paste_outline" => {
                let mut p = pick(a, &T);
                if p.as_object().is_some_and(|o| o.is_empty()) {
                    p["path"] = json!("");
                }
                p["text"] = a.get("text").cloned().unwrap_or_default();
                self.exec("edit.paste", p)
            }
            "find_nodes" => self.exec("inspect.find", pick(a, &["query"])),
            "export_map" => {
                let keys: Vec<&str> = ["format", "path", "overwrite"].into_iter().chain(mindfrei_core::export::SELECTION_KEYS).collect();
                self.exec("file.export", pick(a, &keys))
            }
            "undo" => self.exec("edit.undo", json!({})),
            "redo" => self.exec("edit.redo", json!({})),
            "read_log" => self.exec("inspect.log", pick(a, &["summary", "level", "action", "before", "query", "context", "since", "limit", "file"])),
            "list_commands" => self.exec("inspect.commands", pick(a, &T)),
            "execute_command" => {
                let cmd = a.get("command").and_then(Value::as_str).ok_or("`command` fehlt")?;
                self.exec(cmd, a.get("params").cloned().unwrap_or(json!({})))
            }
            other => Err(format!("unbekanntes Werkzeug `{other}`")),
        }
    }

    /// Bearbeitet eine JSON-RPC-Nachricht; Benachrichtigungen bekommen keine Antwort.
    pub fn handle(&mut self, msg: Value) -> Option<Value> {
        let invalid = |id: Value| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32600, "message": "ungültige Anfrage"}}));
        if !msg.is_object() {
            return invalid(Value::Null);
        }
        let id = msg.get("id").cloned();
        if msg.get("method").and_then(Value::as_str).is_none() {
            return invalid(id.unwrap_or(Value::Null));
        }
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(json!({}));
        let id = id?; // Benachrichtigung
        let ok = |r: Value| Some(json!({"jsonrpc": "2.0", "id": id, "result": r}));
        let err = |code: i64, m: String| Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": m}}));
        match method {
            "initialize" => {
                self.initialized = true;
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION);
                let version = if SUPPORTED.contains(&asked) { asked } else { PROTOCOL_VERSION };
                ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}, "resources": {"listChanged": false}},
                    "serverInfo": {"name": "mindfrei", "title": "Mindfrei", "version": mindfrei_core::build::full()},
                    "instructions": INSTRUCTIONS,
                }))
            }
            "ping" => ok(json!({})),
            "tools/list" => ok(json!({"tools": tool_definitions()})),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                if !tool_definitions().iter().any(|t| t["name"] == name) {
                    return err(-32602, format!("unbekanntes Werkzeug `{name}`"));
                }
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                // eine Panik darf den Server nicht beenden
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.call_tool(name, &args)));
                let (text, is_error) = match res {
                    Ok(Ok(v)) => (serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                    Ok(Err(e)) => (e, true),
                    Err(_) => return err(-32603, "interner Fehler im Befehl".into()),
                };
                let mut content = vec![json!({"type": "text", "text": text})];
                // sonst hielte der Assistent einen Befehl ohne Wirkung für gelungen
                if let Some(why) = self.session.why_unchanged().filter(|_| !is_error && !maps::is_tool(name)) {
                    content.push(json!({"type": "text", "text": format!("Nichts geändert: {why}")}));
                }
                ok(json!({"content": content, "isError": is_error}))
            }
            "resources/list" => ok(json!({"resources": [
                {"uri": MAP_URI, "name": "map", "title": "Geöffnete Mindmap", "description": "Ganzer Baum als JSON (inspect.map)", "mimeType": "application/json"},
                {"uri": COMMANDS_URI, "name": "commands", "title": "Befehle", "description": "Alle Befehle (inspect.commands)", "mimeType": "application/json"},
            ]})),
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                let cmd = match uri {
                    MAP_URI => "inspect.map",
                    COMMANDS_URI => "inspect.commands",
                    _ => return err(-32002, format!("unbekannte Ressource {uri}")),
                };
                match self.exec(cmd, json!({})) {
                    Ok(v) => ok(json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": serde_json::to_string_pretty(&v).unwrap_or_default()}]})),
                    Err(e) => err(-32603, e),
                }
            }
            _ => err(-32601, format!("unbekannte Methode {method}")),
        }
    }

    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        let mut input = input;
        let mut raw = Vec::new();
        loop {
            raw.clear();
            if input.read_until(b'\n', &mut raw)? == 0 {
                break;
            }
            // ungültiges UTF-8 beendet den Server nicht, sondern ergibt einen Parse-Fehler
            let line = String::from_utf8_lossy(&raw).into_owned();
            if line.trim().is_empty() {
                continue;
            }
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(Value::Array(batch)) if batch.is_empty() => {
                    Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": "leerer Stapel"}}))
                }
                Ok(Value::Array(batch)) => {
                    let r: Vec<Value> = batch.into_iter().filter_map(|m| self.handle(m)).collect();
                    (!r.is_empty()).then_some(Value::Array(r))
                }
                Ok(m) => self.handle(m),
                Err(e) => Some(json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": e.to_string()}})),
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_build_a_map() {
        let mut srv = Server::new(Session::default());
        let init = srv.handle(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}})).unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "mindfrei");
        srv.call_tool("add_node", &json!({"text": "Ziele"})).unwrap();
        srv.call_tool("paste_outline", &json!({"path": "0", "text": "Umsatz\n  +10 %\nKunden"})).unwrap();
        srv.call_tool("update_node", &json!({"find": "Kunden", "note": "Bestandskunden zuerst"})).unwrap();
        let m = srv.call_tool("read_map", &json!({})).unwrap();
        assert_eq!(m["children"][0]["children"].as_array().unwrap().len(), 2);
        let r = srv.handle(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "save_map", "arguments": {}}})).unwrap();
        assert_eq!(r["result"]["isError"], true, "ohne Pfad kein Dialog");
        assert_eq!(tool_definitions().len(), 19);
    }

    /// Was `file.export` kennt, bietet auch das Werkzeug an, und umgekehrt.
    #[test]
    fn export_tool_offers_every_choice() {
        let tools = tool_definitions();
        let t = tools.iter().find(|t| t["name"] == "export_map").unwrap();
        let mut offered: Vec<&str> = t["inputSchema"]["properties"].as_object().unwrap().keys().map(String::as_str).collect();
        let mut known: Vec<&str> = ["format", "path", "overwrite"].into_iter().chain(mindfrei_core::export::SELECTION_KEYS).collect();
        offered.sort_unstable();
        known.sort_unstable();
        assert_eq!(offered, known);
        let mut srv = Server::new(Session::default());
        assert!(srv.call_tool("export_map", &json!({"format": "md", "gantt": {"critical": 1}})).is_err(), "`gantt` kommt am Befehl an");
    }

    /// Befehle, auf die die Einleitung verweist, gibt es wirklich.
    #[test]
    fn instructions_name_real_commands() {
        let ids: Vec<&str> = mindfrei_core::engine::command_specs().iter().map(|c| c.id).collect();
        let words = INSTRUCTIONS.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '*')).map(|w| w.trim_matches('.'));
        let mut n = 0;
        for w in words.filter(|w| w.contains('.')) {
            let ok = w.strip_suffix('*').map_or_else(|| ids.contains(&w), |p| ids.iter().any(|i| i.starts_with(p)));
            assert!(ok, "{w}");
            n += 1;
        }
        assert!(n > 15);
    }

    #[test]
    fn an_answer_says_why_nothing_happened() {
        let mut srv = Server::new(Session::default());
        let mut call = |name: &str, args: Value| {
            let r = srv.handle(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).unwrap()["result"].take();
            let parts: Vec<String> = r["content"].as_array().unwrap().iter().map(|c| c["text"].as_str().unwrap().to_string()).collect();
            (r["isError"] == true, parts)
        };
        for t in ["A", "B"] {
            assert_eq!(call("add_node", json!({"text": t})).1.len(), 1);
        }
        // Reihenfolge wie in read_map, auch wenn die Äste auf verschiedenen Seiten liegen
        assert_eq!(call("move_node", json!({"find": "A", "direction": "down"})).1.len(), 1);
        let (error, parts) = call("move_node", json!({"find": "A", "direction": "down"}));
        assert!(!error);
        assert_eq!(parts[1], "Nichts geändert: der Punkt steht schon an letzter Stelle");
        let (_, parts) = call("execute_command", json!({"command": "node.shape", "params": {"find": "A", "form": "oval"}}));
        assert!(parts[1].contains("Parameter: {"), "{parts:?}");
        // ein Fehler nennt seinen Grund selbst, Lesen ändert nie etwas
        let (error, parts) = call("delete_node", json!({"path": ""}));
        assert!(error && parts.len() == 1);
        assert_eq!(call("read_map", json!({})).1.len(), 1);
        let list: Value = serde_json::from_str(&call("list_commands", json!({"path": ""})).1[0]).unwrap();
        let delete = list.as_array().unwrap().iter().find(|c| c["id"] == "node.delete").unwrap();
        assert!(delete["enabled"] == false && delete["disabled_reason"].is_string(), "{delete}");
    }
}

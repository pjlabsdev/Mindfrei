<p align="center">
  <img src="assets/app-icon/mindfrei-1024.png" width="128" alt="Mindfrei-App-Icon">
</p>

<h1 align="center">Mindfrei</h1>

<p align="center">
Ein schneller, nativer Mindmap-Editor in Rust – eine Datei, kein Electron, kein Konto.<br>
Läuft auf macOS, Windows und Linux und öffnet <code>.mm</code>-Dateien von Freeplane und FreeMind direkt.
Oberfläche auf Deutsch, Englisch, Spanisch, Portugiesisch und Französisch (<a href="assets/i18n/README.md">weitere Sprachen hinzufügen</a>).
</p>

![Mindfrei mit heller Oberfläche: Mindmap „Mindfrei 1.0 Launch“ mit Menüband, Aufgaben, Callout, Zusammenfassung und Beziehung](docs/screenshots/mindmap-hell.png)

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/mindmap-dunkel.png" alt="Dunkle Oberfläche mit dem Design „Neon“"></td>
    <td width="50%"><img src="docs/screenshots/kanban.png" alt="Dieselbe Map als Kanban-Tafel mit Fortschrittsbalken"></td>
  </tr>
  <tr>
    <td align="center"><b>Dunkel</b> – helle und dunkle Oberfläche, 27 Designvorlagen</td>
    <td align="center"><b>Kanban</b> – Hauptäste als Spalten, Karten ziehen</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/gliederung.png" alt="Gliederungsansicht mit Symbolen, Aufgaben und Tags"></td>
    <td width="50%" align="center"><img src="assets/app-icon/mindfrei-dark-1024.png" width="160" alt="Dunkle Icon-Variante"><br><br>Eine Map, viele Ansichten: Mindmap, Gliederung, Gantt, Kanban, Brainstorming, Präsentation</td>
  </tr>
  <tr>
    <td align="center"><b>Gliederung</b> – Aufgaben, Symbole und Tags im Überblick</td>
    <td></td>
  </tr>
</table>

## Funktionen

- **Oberfläche wie Office:** Titelleiste mit AutoSave, Schnellzugriff und Rückgängig-Liste, Menüband
  (Start, Einfügen, Gestalten, Ansicht, Hilfe), Backstage unter „Datei“, KeyTips (Alt oder F10),
  Befehlssuche (Alt+Q), Statusleiste mit Zoom, helle und dunkle Oberfläche
- **29 Anordnungen:** Mindmap, rechts, links, Organigramm, Baum, Zeitachse (auch nach links), Fischgräte,
  Matrix in Zeilen oder Spalten, Baumtabelle, vier Ecken, Sonnendiagramm, Blasen und weitere
- **Frei positionieren:** jeden Punkt samt Ast mit Umschalt+Ziehen (oder „Freie Lage“) verschieben,
  Strg+Alt+Pfeile in 10-px-Schritten, „Lage zurücksetzen“; freie Themen per Doppelklick ins Leere
- **27 Designvorlagen** in sechs Gruppen (Klassisch, Bunt, Sanft, Business, Handschrift, Dunkel),
  24 Farbthemen, 5 Formen, 4 Linienstile, Regenbogen, Nummerierung, Hintergrund, Raster
- **20 Schriftarten** (Serifenlos, Serif, Festbreite, Handschrift) je Punkt oder für die ganze Map
- **Inhalte:** Notizen, Links (auch auf Punkte), Bilder, Symbolbibliothek mit über 150 Symbolen (Priorität, Fortschritt, Pfeile, Ampeln, Industrie, Arbeitssicherheit,
  Bewertungen, Balken, Kennzeichen …), Markierungen, Tags, Aufgaben mit
  Start/Ende/Verantwortlich/Fortschritt, Kommentare, Callouts, Umrandungen, Zusammenfassungen,
  Beziehungen mit Beschriftung, Anhänge (in der Datei), Klebezettel, Links in beide Richtungen,
  hoch- und tiefgestellter Text
- **Themen-Werkzeuge:** Auswählen nach Ebene, Typ oder Ast, Auswahl umkehren; an den Anfang/an das Ende,
  in Unterthema kopieren, teilen, zusammenführen, sperren, freie Themen ausrichten und verteilen,
  mehrere Themen auf einmal, Inhalte einfügen (als Gliederung, Tabelle, ein Thema oder Text)
- **Aussehen je Thema:** Form (Ellipse, Raute, Sechseck, Wolke, Zettel …), Rahmen, Füllung mit Verlauf
  oder Muster, Schatten, feste Textbreite, Mindesthöhe, Innenrand, Astlinie mit Stärke, Strichart und
  Pfeil; eigene Designs speichern
- **Versionen:** bei jedem Speichern eine Sicherung, frühere Fassungen ansehen und wiederherstellen;
  Dateien zusammenführen, einen Ast allein exportieren, Stapelexport als PDF
- **Ansichten:** Gliederung, Gantt (Meilensteine, Arbeitstage, CSV-Export), Kanban (filtern, sortieren),
  Präsentation (F5, ab aktueller Folie Umschalt+F5) mit Laserpointer, Stift, Marker und Radierer,
  Fokus auf einen Ast, Zen-Modus, Übersichtskarte
- **Folienmodus:** Folien aus Themen oder automatisch (Übersicht, je Hauptast eine), Folienleiste zum
  Ordnen, Umbenennen und Wählen der Tiefe; Präsentation und PowerPoint-Export folgen den Folien
- **Tabellen im Punkt:** Zeilen und Spalten einfügen und löschen, Zellen verbinden und teilen,
  Zeilen und Spalten tauschen, Rechnen (Summe, Mittelwert, Anzahl, Größter und Kleinster Wert),
  Zellfarbe, Spaltenbreite
- **Eigene Tastenkürzel** für jeden Befehl der Befehlssuche (Hilfe › Tastenkürzel)
- **Seiten:** A0–A5, B0–B5, Letter, Legal, Tabloid, Executive, ANSI C–E oder frei, hoch/quer
- **Export:** PNG, JPG, BMP, TIFF, WebP, PDF, SVG, HTML, Word, Excel, PowerPoint, XMind,
  MindManager, Freeplane, Markdown, OPML, Text, JSON, KityMinder (.km), Kalender (.ics), Aufgaben (.csv)
- **Import:** EdrawMind (.emmx, XML-Variante), XMind (neu und alt), MindManager, Freeplane/FreeMind,
  iThoughts, SimpleMind, MindNode, MindMup, KityMinder (.km), OPML, Markdown, Text, Word (.docx), HTML,
  JSON, Ordnerstrukturen
- **Sicher:** atomisches Speichern, Absturzsicherung je Fenster, Freeplane-Inhalte (Stilvorlagen,
  unbekannte Elemente) bleiben beim Speichern erhalten
- **Aktualisierung:** Hilfe › Nach Updates suchen (GitHub-Releases), auf Wunsch einmal täglich beim Start

## Engine, Kommandozeile und MCP

Jede Aktion ist ein benannter Befehl (`node.addChild`, `edit.paste`, `format.bold`, `file.export` …)
mit JSON-Parametern. Menüband, Tastenkürzel, KeyTips, Befehlssuche, Kommandozeile und MCP-Server
rufen dieselbe Engine auf.

```sh
mindfrei-cli commands                                   # alle Befehle
mindfrei-cli new plan.mm "Projekt" 1                    # aus Vorlage „Projekt“
mindfrei-cli run plan.mm node.addChild '{"path":"1","text":"Gap-Analyse"}'
mindfrei-cli run plan.mm edit.paste '{"path":"4","text":"Lieferkette\n  Fernwartung"}'
mindfrei-cli show plan.mm                               # Gliederung
mindfrei-cli export plan.mm md plan.md
mindfrei-cli mcp plan.mm                                # MCP-Server über stdio
```

Punkte werden mit `id`, `path` (`"2/0"` = 3. Hauptast, dessen 1. Unterpunkt) oder `find`
(exakter Text) angesprochen. Für Claude Desktop o. Ä.:

```json
{ "mcpServers": { "mindfrei": { "command": "mindfrei-cli", "args": ["mcp", "/pfad/zur/map.mm"] } } }
```

## Installieren

Fertige Programme für macOS, Windows und Linux gibt es unter
[Releases](../../releases). Oder selbst bauen:

```sh
cargo run --release              # leere Begrüßungs-Mindmap
cargo run --release -- datei.mm  # Datei direkt öffnen
```

Unter Linux werden `libxkbcommon-dev` und `libgtk-3-dev` benötigt.

Bis Version 0.4.0 hieß die App **PJmind**. Mindfrei übernimmt beim ersten Start Einstellungen und
Wiederherstellungsdateien aus dem alten Ordner, und installierte PJmind-Versionen finden das Update
weiterhin. Mit PJmind gespeicherte Dateien öffnen sich unverändert.

## Aufbau

Aufgebaut wie die Crafting Apps (GridCraft): ein Cargo-Workspace mit Kern ohne Oberfläche,
eigenem MCP-Crate, egui-Oberfläche und schlanken Programmen.

| Pfad | Inhalt |
|---|---|
| `crates/core` | Datenmodell, Layout, Befehls-Engine (`engine.rs`), Dateiformate (`mm`, `import`, `export`, `office`), Seiten, Themen, Vorlagen, Schriften |
| `crates/mcp` | MCP-Server (JSON-RPC über stdio) auf der Engine |
| `crates/ui-egui` | Oberfläche: Menüband, Titelleiste, Backstage, KeyTips, Zeichenfläche, Ansichten, Updates |
| `apps/mindfrei` | Programm (Fenster, App-Icon) |
| `apps/mindfrei-cli` | Kommandozeile und MCP-Einstieg |
| `assets/app-icon` | App-Icons hell/dunkel (SVG, ICO, ICNS, hicolor) – `packaging/icons.py` |
| `assets/fonts` | mitgelieferte Schriften mit Lizenzen |

```sh
cargo test                                   # alle Tests
cargo clippy --all-targets -- -D warnings    # wie die CI
python3 packaging/icons.py                   # App-Icons neu erzeugen
```

## Lizenz

Code: MIT oder Apache-2.0, nach Wahl.
Oberfläche, Engine-Aufbau, KeyTips, MCP-Server und Farbpalette folgen
[GridCraft](https://github.com/storytold/gridcraft) von ArtCraft (MIT/Apache-2.0);
übernommene Teile sind im Quelltext gekennzeichnet.
Schriften: alle SIL Open Font License 1.1 (`assets/fonts/licenses`), siehe `ATTRIBUTION.md`.
App-Icon: eigene Gestaltung nach den Icon-Regeln der Crafting Apps (Kachel, drei Farben, gedrehtes Blatt).

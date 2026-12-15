# PJmind

Ein schneller, nativer Mindmap-Editor in Rust – eine Datei, kein Electron, kein Konto.
Läuft auf macOS, Windows und Linux und öffnet `.mm`-Dateien von Freeplane und FreeMind direkt.

## Funktionen

- **Oberfläche wie Office:** Titelleiste mit AutoSave, Schnellzugriff und Rückgängig-Liste, Menüband
  mit Registern (Start, Einfügen, Gestalten, Ansicht, Hilfe), Backstage-Ansicht unter „Datei“
  (Start, Neu mit Vorlagen, Öffnen, Informationen, Speichern unter, Exportieren),
  KeyTips (Alt oder F10), Befehlssuche (Alt+Q), Statusleiste mit Zoom-Regler, Hell/Dunkel
- **Drei Anordnungen:** Mindmap (beidseitig), logisches Diagramm, Organigramm
- **Tastatur zuerst:** Tab = Unterpunkt, Enter = Nachbarpunkt, einfach lostippen zum Umbenennen,
  Pfeiltasten navigieren, Leertaste klappt ein und aus, Strg/Cmd+↑/↓ verschiebt
- **Zwischenablage:** Kopieren, Ausschneiden, Einfügen, Duplizieren – Text aus anderen Programmen
  (eingerückt oder Markdown) wird beim Einfügen zu Punkten
- **Inhalte:** Notizen, Links, farbige Markierungen, Astfarben, Fett, Vorlagen
- **Export:** Markdown, OPML, SVG, Gliederungstext
- **Kompatibel:** liest und schreibt das Freeplane/FreeMind-Format; unbekannte Attribute bleiben erhalten

## Engine, Kommandozeile und MCP

Jede Aktion ist ein benannter Befehl (`node.addChild`, `edit.paste`, `format.bold`, `file.export` …)
mit JSON-Parametern. Menüband, Tastenkürzel, KeyTips, Befehlssuche, Kommandozeile und MCP-Server
rufen dieselbe Engine auf.

```sh
pjmind-cli commands                                   # alle Befehle
pjmind-cli new plan.mm "Projekt" 1                    # aus Vorlage „Projekt“
pjmind-cli run plan.mm node.addChild '{"path":"1","text":"Gap-Analyse"}'
pjmind-cli run plan.mm edit.paste '{"path":"4","text":"Lieferkette\n  Fernwartung"}'
pjmind-cli show plan.mm                               # Gliederung
pjmind-cli export plan.mm md plan.md
pjmind-cli mcp plan.mm                                # MCP-Server über stdio
```

Punkte werden mit `id`, `path` (`"2/0"` = 3. Hauptast, dessen 1. Unterpunkt) oder `find`
(exakter Text) angesprochen. Für Claude Desktop o. Ä.:

```json
{ "mcpServers": { "pjmind": { "command": "pjmind-cli", "args": ["mcp", "/pfad/zur/map.mm"] } } }
```

## Installieren

Fertige Programme für macOS, Windows und Linux gibt es unter
[Releases](../../releases). Oder selbst bauen:

```sh
cargo run --release              # leere Begrüßungs-Mindmap
cargo run --release -- datei.mm  # Datei direkt öffnen
```

Unter Linux werden `libxkbcommon-dev` und `libgtk-3-dev` benötigt.

## Aufbau

| Datei | Inhalt |
|---|---|
| `src/model.rs` | Baum der Knoten |
| `src/engine.rs` | Sitzung, Befehls-Registry, Verlauf, Zwischenablage |
| `src/mcp.rs` | MCP-Server |
| `src/bin/pjmind-cli.rs` | Kommandozeile |
| `src/app/ribbon.rs`, `chrome.rs`, `backstage.rs`, `keytips.rs`, `icons.rs` | Office-Oberfläche |
| `src/mm.rs` | Lesen und Schreiben von `.mm` |
| `src/layout.rs` | Anordnung ohne Überlappungen |
| `src/app.rs` | Oberfläche (egui) |
| `src/theme.rs` | Farbthemen |
| `src/export.rs` | Markdown, OPML, SVG |

## Lizenz

Code: MIT oder Apache-2.0, nach Wahl.
Oberfläche, Engine-Aufbau, KeyTips, MCP-Server und Farbpalette folgen
[GridCraft](https://github.com/storytold/gridcraft) von ArtCraft (MIT/Apache-2.0);
übernommene Teile sind im Quelltext gekennzeichnet.
Schrift: Fira Sans, SIL Open Font License 1.1 (`assets/fonts/OFL-FiraSans.txt`).

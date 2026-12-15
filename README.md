# PJmind

Ein schneller, nativer Mindmap-Editor in Rust – eine Datei, kein Electron, kein Konto.
Läuft auf macOS, Windows und Linux und öffnet `.mm`-Dateien von Freeplane und FreeMind direkt.

## Funktionen

- **Drei Anordnungen:** Mindmap (beidseitig), logisches Diagramm, Organigramm
- **Tastatur zuerst:** Tab = Unterpunkt, Enter = Nachbarpunkt, einfach lostippen zum Umbenennen,
  Pfeiltasten navigieren, Leertaste klappt ein und aus, ⌘↑/⌘↓ verschiebt
- **Maus:** Punkte per Ziehen umhängen oder die Seite wechseln, Fläche ziehen, ⌘ + Mausrad zoomen
- **Inhalte:** Notizen, Links (⌘-Klick öffnet), farbige Markierungen, Astfarben, Fett
- **Suche** mit Trefferhervorhebung (⌘F, Enter springt weiter)
- **Rückgängig/Wiederholen** über 200 Schritte
- **Themen:** Papier, Nacht, Klar
- **Export:** Markdown, OPML, SVG
- **Kompatibel:** liest und schreibt das Freeplane/FreeMind-Format; unbekannte Attribute bleiben erhalten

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
| `src/mm.rs` | Lesen und Schreiben von `.mm` |
| `src/layout.rs` | Anordnung ohne Überlappungen |
| `src/app.rs` | Oberfläche (egui) |
| `src/theme.rs` | Farbthemen |
| `src/export.rs` | Markdown, OPML, SVG |

## Lizenz

Code: MIT oder Apache-2.0, nach Wahl.
Schrift: Fira Sans, SIL Open Font License 1.1 (`assets/fonts/OFL-FiraSans.txt`).

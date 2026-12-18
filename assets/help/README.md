# Bedienungshilfe

Die Hilfe unter **Hilfe › Bedienungshilfe** (Taste F1) steht hier, eine Datei je Sprache der Oberfläche
(`de.md`, `en.md`, `es.md`, `fr.md`, `pt.md`). Sie wird in das Programm eingebunden
(`crates/ui-egui/src/app/manual/content.rs`, Liste `FILES`); fehlt eine Sprache, zeigt die App die englische Hilfe.

## Aufbau

```
# Kapiteltitel {#kennung}
Absatz, Zeilen dürfen umbrochen werden.

## Abschnitt
### Unterabschnitt
- Aufzählung
  - eingerückt
1. Schritt
> Tipp im Kasten
{{tastenkuerzel}}
```

- Die Kennung in `{#…}` ist in allen Sprachen gleich (deutsche Wörter ohne Umlaute). F1 öffnet das Kapitel zum
  aktuellen Register (`chapter_for` in `crates/ui-egui/src/app/manual.rs`).
- Im Text: `**fett**` für Namen von Knöpfen und Registern (so, wie sie in der Oberfläche heißen), `` `Taste` `` für Tasten.
  `⌘` wird unter Windows und Linux zu Strg, `⇧` zu Umschalt, `⌥` zu Alt.
- `{{tastenkuerzel}}` setzt die Liste aller Tastenkürzel aus der App ein.
- Zeilen mit `<!-- … -->` sind Kommentare.

## Regeln

- Deutsch ist die Vorlage. Jede Übersetzung hat dieselben Kapitel, Abschnitte, Absätze, Aufzählungen und Tipps in derselben
  Reihenfolge; der Test `every_language_has_the_whole_manual` prüft das.
- Neue Funktion: im passenden Kapitel in **allen** Sprachen beschreiben.
- Keine Produkt- oder Markennamen anderer Hersteller außer bei Dateiformaten (Import/Export).

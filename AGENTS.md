# Regeln für Agenten in diesem Repository

- Jede Funktion ist ein registrierter Befehl (Liste `command_specs` in `crates/core/src/engine.rs`,
  Befehle in `engine/cmd_*.rs` und den `specs()` der anderen Module); Menüband, Tasten,
  KeyTips, Befehlssuche, CLI und MCP rufen dieselben Befehle. Neue Funktionen zuerst als Befehl,
  dann in der Oberfläche.
- Der Kern (`crates/core`) hat keine Oberfläche und kein egui; Farben über `ecolor`.
- Vor jedem Commit: `cargo test` und `cargo clippy --all-targets -- -D warnings`.
- Keine Grafiken, Vorlagen oder Schriften anderer Hersteller; neue Dateien in `ATTRIBUTION.md`.
  Symbole der Oberfläche (`assets/ui-icons`) sind eigene Zeichnungen im Stil von Word, nichts aus Office
  kopieren. Raster 20×20, Umriss `currentColor`, Strichstärke 1, Akzente nur in den Farben aus
  `icons/svg.rs` (`ON_DARK`); neues Symbol in `ui_svgs.rs` und `icons::svg_name` eintragen, je Befehl eins.
- Funktionsnamen in eigenen Worten, keine Produkt- oder Markennamen anderer Hersteller.
- Kein Code ohne Grund mit `panic`, `unwrap` auf Benutzerdaten oder Index ohne Prüfung;
  Punkt-Kennungen aus Parametern immer über `Session::node_ref` bzw. `target`.
- Texte der Oberfläche auf Deutsch schreiben und mit `i18n::tr`/`trf` ausgeben; der deutsche Text ist der Schlüssel. Jeder neue Text braucht eine Zeile in jeder Datei unter `assets/i18n/` (Test `catalogs_complete` und `everything_visible_is_translated` prüfen das). Neue Sprache: siehe `assets/i18n/README.md`.
- Dateien klein halten: etwa 200–400 Zeilen je Datei, nach Themen. Wird eine Datei `x.rs` zu groß,
  Teile in Untermodule `x/<thema>.rs` legen (mit `use super::*;`), Tests in `x/tests.rs`.
- Bereiche am Rand der Arbeitsfläche nur über `app/side.rs` (`Side`) anlegen: Ihre Breite ändert allein, wer am Rand
  zieht. Der Inhalt passt sich an; der Test `side::tests` meldet jede Zeile, die übersteht.
- Keine Zuschreibungen an KI-Werkzeuge in Commits, PR-Texten, Merge-Nachrichten, Release-Texten,
  Kommentaren oder Dateien: keine `Co-Authored-By`-Zeilen für Agenten, keine Sitzungs-Links,
  kein „Generated with …“. Einzige Ausnahme ist der Satz im Abschnitt „Development“ der README.

# Sprachen der Oberfläche

Eine Datei pro Sprache: `<code>.tsv`, der Code nach ISO 639-1 (`en`, `es`, `pt`, `fr`, …).
Deutsch ist die Ausgangssprache und braucht keine Datei: die deutschen Texte im Code sind die Schlüssel.

## Aufbau

```
# Deutsch	Français
# Spalten: deutscher Text, Übersetzung …
Abbrechen	Annuler
{} Treffer	{} résultats
Info|Links	Liens
```

- Erste Zeile: `# Deutsch` TAB Name der Sprache in ihr selbst. Dieser Name steht in den Einstellungen.
- Jede weitere Zeile: deutscher Text TAB Übersetzung. Zeilen mit `#` sind Kommentare.
- `\n` steht für einen Zeilenumbruch, `{}` und `{0}`, `{1}` für eingesetzte Werte; die Übersetzung muss dieselben Platzhalter enthalten.
- `Kontext|Text` unterscheidet gleiche deutsche Wörter mit verschiedener Bedeutung.

## Neue Sprache hinzufügen

1. `en.tsv` kopieren, z. B. nach `it.tsv`, die erste Zeile auf `# Deutsch	Italiano` setzen und die zweite Spalte übersetzen.
2. `cargo test -p mindfrei-ui-egui i18n` ausführen: der Test meldet fehlende Zeilen und falsche Platzhalter.
3. Bedienungshilfe übersetzen: `assets/help/en.md` nach `assets/help/it.md` kopieren, übersetzen und in `crates/ui-egui/src/app/manual/content.rs` (`FILES`) eintragen; siehe `assets/help/README.md`.

Mehr braucht es nicht: `crates/ui-egui/build.rs` bindet jede Datei hier automatisch ein, die Sprache erscheint
in den Einstellungen und wird gewählt, wenn das System auf sie eingestellt ist. Fehlt ein Text,
zeigt die App ihn auf Englisch, sonst auf Deutsch.

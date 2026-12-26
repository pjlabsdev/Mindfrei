//! Lernen: lesen, behalten, vortragen.

use super::*;

pub const BOOK: Template = t("Buchzusammenfassung", "Kernaussagen, Zitate, Umsetzung", "Lernen", L::Mindmap, "Herbarium", "
Buchtitel
! Das Buch in einem Satz
Über das Buch {info}
  Autorin oder Autor
  Erschienen
  Thema und Zielgruppe
Kernaussagen {idea}
  Erste These
    Begründung
    Beispiel aus dem Buch
  Zweite These
    Begründung
    Beispiel aus dem Buch
  Dritte These
Zitate {pencil}
  „Der wichtigste Satz“
  > Seitenzahl hier in der Notiz festhalten.
  „Ein Satz zum Nachdenken“
Kritik {help}
  Was überzeugt?
  Was fehlt?
  Was sehe ich anders?
Was ich umsetze {target}
  Sofort {todo-open}
  In diesem Monat {todo-open}
Bewertung {star-full}
  Inhalt {bars-4}
  Lesbarkeit {bars-3}
  Nutzen {bars-3}
");

pub const READING_NOTES: Template = t("Lesenotizen", "Stichworte, Notizen, Fragen, Fazit", "Lernen", L::Bracket, "Papierbogen", "
Lesenotizen
> Links stehen Stichworte und Fragen, rechts die Notizen. Am Ende den Text mit eigenen Worten zusammenfassen.
Notizen {pencil}
  Kapitel 1
    Hauptgedanke
    Belege und Zahlen
  Kapitel 2
    Hauptgedanke
    Belege und Zahlen
  Kapitel 3
    Hauptgedanke
    Belege und Zahlen
Zusammenfassung {star-full}
  In drei Sätzen
  Was hat mich überrascht?
Stichworte {bookmark}
  Begriff 1
    Bedeutung
  Begriff 2
    Bedeutung
  Wichtige Namen
Fragen {help}
  Was habe ich nicht verstanden?
  Was könnte geprüft werden?
  Wo lese ich weiter?
");

pub const EXAM: Template = t("Prüfungsvorbereitung", "Stoff, Lernplan, Übungen", "Lernen", L::Mindmap, "Wissen", "
Prüfungsvorbereitung
> Der Lernplan hat Termine ab dem nächsten Montag. Die Balken zeigen, wie sicher ein Thema schon sitzt.
Stoff {list}
  Grundbegriffe {bars-3}
  Formeln und Regeln {bars-2}
  Rechenaufgaben {bars-1}
  Textaufgaben {bars-0}
Lernplan {calendar}
  Überblick verschaffen
  @ 0 1
  Grundlagen lernen
  @ 2 6
  Aufgaben üben
  @ 7 11
  Probeprüfung
  @@ 12
  Lücken schließen
  @ 13 15
Methoden {idea}
  Karteikarten
  Jemandem erklären
  Alte Prüfungen
  25 Minuten lernen, 5 Minuten Pause
Schwachstellen {circle-exclaim}
  Was geht noch schief?
  Wer kann helfen?
Prüfungstag {flag}
  Mitnehmen
    Ausweis {todo-open}
    Stifte und Taschenrechner {todo-open}
    Wasser {todo-open}
  Anfahrt
  Früh schlafen gehen
");

pub const TALK: Template = t("Referat", "Gliederung eines Vortrags", "Lernen", L::TimelineBelow, "Faltpapier", "
Referat
> Der Ablauf von links nach rechts, geplant für 15 Minuten. Die Präsentation führt Thema für Thema durch den Vortrag.
Einstieg (1 Min.)
  Frage an die Klasse
  Bild oder kurze Geschichte
Überblick (1 Min.)
  Worum geht es?
  Warum ist es wichtig?
Hauptteil (9 Min.)
  Vorwissen
    Begriffe erklären
  Kernfrage
    Zwei Argumente
    Ein Gegenargument
  Beispiel
    Zahlen als Diagramm
Schluss (2 Min.)
  Fazit in einem Satz
  Ausblick
Fragerunde (2 Min.)
  Mögliche Fragen vorbereiten
Quellen
  Bücher
  Webseiten mit Datum
  Bildnachweise
");

pub const VOCABULARY: Template = t("Wortschatz", "Neue Wörter nach Wortart", "Lernen", L::Tree, "Zuckerwatte", "
Wortschatz: Reisen
> Unter jedes Wort die Übersetzung schreiben und zuklappen: So wird die Mindmap zur Karteikarte.
Nomen {bookmark}
  der Bahnhof
    Übersetzung
  der Koffer
    Übersetzung
  die Fahrkarte
    Übersetzung
Verben {arrow-right}
  ankommen
    Übersetzung
  umsteigen
    Übersetzung
  buchen
    Übersetzung
Adjektive {star-full}
  pünktlich
    Übersetzung
  günstig
    Übersetzung
Redewendungen {smiley-laugh}
  Wo fährt der Zug ab?
  Ich hätte gern ein Zimmer.
Schwierige Wörter {circle-exclaim}
  Eselsbrücke
  Falsche Freunde
");

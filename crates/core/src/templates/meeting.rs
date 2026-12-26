//! Besprechung: Tagesordnung, Protokoll, Workshop, Rückblick.

use super::*;

pub const MEETING: Template = t("Besprechung", "Tagesordnung, Beschlüsse, To-dos", "Besprechung", L::Mindmap, "Lenkungsausschuss", "
Besprechung
! Ziel: Was soll am Ende entschieden sein?
Eckdaten {calendar}
  Datum und Uhrzeit
  Raum oder Link
  Moderation
Teilnehmende {group}
  Pflicht
  Optional
  Entschuldigt
Tagesordnung {clock}
  Rückblick auf offene Aufgaben (5 Min.)
  Thema 1: Stand der Dinge (15 Min.)
  Thema 2: Entscheidung (20 Min.)
  Verschiedenes (5 Min.)
Beschlüsse {button_ok}
  Was wurde entschieden?
  Mit welcher Begründung?
To-dos {list}
  Protokoll verschicken {todo-open}
  @ 0 1
  Angebot einholen {todo-open}
  @ 0 4
  Entwurf überarbeiten {todo-open}
  @ 2 7
Geparkt {pin}
  Themen für später
Nächster Termin {arrow-right}
  Vorschlag in zwei Wochen
");

pub const MINUTES: Template = t("Sitzungsprotokoll", "Anwesende, Themen, Beschlüsse, Aufgaben", "Besprechung", L::Outline, "Aktenregister", "
Sitzungsprotokoll
# nummeriert
> Zum Mitschreiben von oben nach unten. Beschlüsse im Wortlaut festhalten, Aufgaben immer mit Name und Termin.
Angaben zur Sitzung
  Datum, Beginn, Ende
  Leitung und Protokoll
  Anwesend und entschuldigt
Genehmigung des letzten Protokolls
Themen
  Thema 1
    Bericht
    Diskussion
    Beschluss: angenommen {button_ok}
  Thema 2
    Bericht
    Diskussion
    Beschluss: vertagt {circle-exclaim}
Abstimmungen
  Ergebnis
  | Antrag | Ja | Nein | Enthaltung
  | Budget erhöhen | 7 | 2 | 1
  | Neuer Termin | 10 | 0 | 0
Aufgaben
  Wer – was – bis wann {todo-open}
  Unterlagen verteilen {todo-open}
Nächste Sitzung
");

pub const WORKSHOP: Template = t("Workshop", "Ziel, Ablauf, Methoden, Ergebnisse", "Besprechung", L::TimelineWave, "Pinnwand", "
Workshop
> Ein Tag von 9 bis 16 Uhr. Nach jeder Phase steht ein greifbares Ergebnis an der Wand.
9:00 Ankommen {smiley-good}
  Begrüßung
  Ziel des Tages
  Vorstellungsrunde
9:45 Verstehen {help}
  Ausgangslage
  Erwartungen auf Karten
  Themen ordnen
11:00 Ideen sammeln {idea}
  Stilles Schreiben
  Kleine Gruppen
  Ideen vorstellen
12:30 Mittagspause {heart}
  Gemeinsames Essen
  Kurzer Spaziergang
13:30 Auswählen {star-full}
  Punkte kleben
  Drei Favoriten
14:15 Ausarbeiten {pencil}
  Skizze
  Aufwand schätzen
  Hindernisse
15:30 Abschluss {flag-green}
  Nächste Schritte
  Wer macht was?
  Feedback
");

pub const RETROSPECTIVE: Template = t("Rückblick im Team", "Gut, schlecht, gelernt, Maßnahmen", "Besprechung", L::Grid, "Risodruck", "
Rückblick im Team
> Zuerst sammelt jede Person still für sich, dann wird gemeinsam geordnet. Höchstens drei Maßnahmen mitnehmen.
Was lief gut {smiley-laugh}
  Schnelle Hilfe untereinander
  Früh getestet
  Klare Aufgaben
Was lief schlecht {smily_bad}
  Zu viele Unterbrechungen
  Späte Änderungen
Was wir lernen {idea}
  Kleine Schritte sind schneller fertig
  Fragen sofort stellen
Danke an {trophy}
  Wer hat geholfen?
  Was hat positiv überrascht?
Maßnahmen {target}
  Zwei Stunden am Tag ohne Termine {todo-open}
  Änderungen nur bis Mittwoch {todo-open}
Stimmung {ind-gauge}
  Energie {bars-3}
  Zusammenarbeit {bars-4}
  Tempo {bars-2}
");

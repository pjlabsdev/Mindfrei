//! Projekt: Auftrag, Plan, Stand und Ziele. Termine zählen in Arbeitstagen ab dem nächsten Montag.

use super::*;

pub const PROJECT: Template = t("Projekt", "Ziele, Aufgaben, Termine, Risiken", "Projekt", L::Mindmap, "Geschäftsbericht", "
Projekt
> Der Projektauftrag auf einen Blick. Die Aufgaben haben schon Termine: Ansicht › Gantt zeigt sie als Zeitplan.
Ziele {target}
  Welches Problem wird gelöst?
  Woran messen wir den Erfolg?
  Nicht Teil des Projekts
Aufgaben {list}
  Anforderungen aufnehmen
  @ 0 4
  Lösung entwerfen
  @ 5 12
  Umsetzen
  @ 13 32
  Testen und verbessern
  @ 33 39
  Übergeben
  @ 40 42
Meilensteine {flag}
  Auftrag freigegeben
  @@ 4
  Entwurf abgenommen
  @@ 12
  Fertig
  @@ 42
Beteiligte {group}
  Auftraggeber {avatar-1}
  Projektleitung {avatar-2}
  Fachbereich {avatar-3}
  Externe Partner {avatar-4}
Budget {money}
  Kosten
  | Posten | Geplant | Ausgegeben
  | Personal | 20.000 | 0
  | Material | 8.000 | 0
  | Reserve | 2.000 | 0
Risiken {messagebox_warning}
  Schlüsselperson fällt aus {light-yellow}
    Vertretung benennen
  Lieferung kommt zu spät {light-red}
    Zweiten Anbieter anfragen
Offene Fragen {help}
  Wer nimmt das Ergebnis ab?
  Welche Vorgaben gelten?
");

pub const SCHEDULE: Template = t("Projektzeitplan", "Phasen auf einer Zeitachse", "Projekt", L::Timeline, "Meilensteine", "
Projektzeitplan
> Alle Punkte haben Start und Ende, gerechnet ab dem nächsten Montag. Ansicht › Gantt zeigt denselben Plan als Balken.
Auftakt
  Auftrag klären
  @ 0 2
  Team zusammenstellen
  @ 1 3
  Auftakttreffen
  @@ 4
Konzept
  Anforderungen
  @ 5 9
  Entwurf
  @ 10 17
  Konzept freigegeben
  @@ 18
Umsetzung
  Erster Abschnitt
  @ 19 28
  Zwischenstand zeigen
  @@ 29
  Zweiter Abschnitt
  @ 30 39
Test
  Prüfen
  @ 40 44
  Fehler beheben
  @ 43 47
Abnahme
  Übergabe vorbereiten
  @ 48 50
  Abnahme unterschrieben
  @@ 51
Abschluss
  Schulung
  @ 52 53
  Rückblick
  @@ 54
");

pub const STATUS: Template = t("Projektstatus", "Erledigt, in Arbeit, blockiert", "Projekt", L::TreeTable, "Leitstand", "
Projektstatus
> Einmal in der Woche aktualisieren. Was blockiert ist, braucht immer einen Namen und einen nächsten Schritt.
Gesamtlage {ind-gauge}
  Termine {light-green}
  Kosten {light-yellow}
  Qualität {light-green}
  Stimmung im Team {light-green}
Erledigt {button_ok}
  Anforderungen {100%}
  Entwurf {100%}
In Arbeit {ind-gear}
  Umsetzung {50%}
  Dokumentation {25%}
  Schulungsunterlagen {12.5%}
Blockiert {stop-sign}
  Freigabe fehlt
    Wer kann entscheiden?
  Warten auf Lieferung
    Neuen Termin anfragen
Nächste Schritte {arrow-right}
  Testfälle schreiben {todo-open}
  Abnahme planen {todo-open}
  Bericht verschicken {todo-open}
");

pub const PACKAGES: Template = t("Arbeitspakete", "Projekt in Phasen und Pakete zerlegt", "Projekt", L::OrgChart, "Projektstrukturplan", "
Arbeitspakete
# nummeriert
> Jedes Paket so klein schneiden, dass eine Person es verantworten und in höchstens zwei Wochen abschließen kann.
Planung
  Anforderungen
    Gespräche führen
    Lastenheft
  Zeitplan
  Kostenplan
Entwicklung
  Konstruktion
    Entwurf
    Zeichnungen
  Muster bauen
  Zukaufteile
Test
  Prüfplan
  Dauerlauf
  Prüfbericht
Einführung
  Serienfertigung
    Werkzeuge
    Arbeitsanweisungen
  Schulung
  Übergabe
Projektleitung
  Steuerung
  Berichte
  Risiken
");

pub const EVENT: Template = t("Veranstaltung", "Termin, Gäste, Programm, Budget", "Projekt", L::Clockwise, "Leuchtreklame", "
Veranstaltung
! Datum, Ort und Motto
Eckdaten {calendar}
  Anlass und Ziel
  Termin und Ausweichtermin
  Raum
    Größe
    Ton und Licht
    Barrierefrei
Gäste {group}
  Gästeliste {todo-open}
  Einladungen {Mail}
  Zusagen
  Namensschilder
Programm {clock}
  Einlass
  Begrüßung
  Vorträge
  Pause
  Ausklang
Verpflegung {heart}
  Getränke
  Essen
    Vegetarisch und vegan
    Unverträglichkeiten
Budget {money}
  Kosten
  | Posten | Geplant | Bezahlt
  | Raum | 1.200 | 0
  | Verpflegung | 1.800 | 0
  | Ton und Licht | 600 | 0
Werbung {bell}
  Website
  Plakate
  Soziale Medien
Am Tag selbst {star-full}
  Aufbau
  Ansprechpersonen
  Erste Hilfe {safe-first-aid}
  Abbau
");

pub const OBJECTIVES: Template = t("Ziele und Kennzahlen", "Ein Leitbild, daraus Ziele mit messbaren Ergebnissen", "Projekt", L::Logic, "Kennzahlen", "
Ziele für das Quartal
> Drei Ziele genügen. Jedes Ergebnis ist eine Zahl mit Ausgangswert und Zielwert.
Kunden begeistern {heart}
  Zufriedenheit von 7,8 auf 9,0 {bars-2}
  Antwort in unter 4 Stunden {bars-3}
  Weniger als 2 % Kündigungen {bars-1}
Schneller liefern {launch}
  Durchlaufzeit von 12 auf 7 Tage {bars-1}
  95 % pünktliche Lieferungen {bars-3}
  Halb so viele Rückfragen {bars-2}
Als Team wachsen {group}
  Zwei neue Fachkräfte {bars-2}
  Vier Schulungstage je Person {bars-1}
  Jede Aufgabe hat eine Vertretung {bars-3}
Vorgehen {clock}
  Jeden Montag: Stand eintragen
  Monatsmitte: Ziele prüfen
  Quartalsende: auswerten und neu setzen
");

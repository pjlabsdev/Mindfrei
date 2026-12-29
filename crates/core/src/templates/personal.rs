//! Persönlich: Woche, Reise, Ziele, Geld, Umzug.

use super::*;

pub const WEEK: Template = t("Wochenplan", "Montag bis Sonntag", "Persönlich", L::MatrixColumns, "Bauprojekt", "
Wochenplan
Tageszeit {clock}
  Vormittag
  Nachmittag
  Abend
Montag
  Woche planen
  Einkaufen
  Sport
Dienstag
  Konzentriert arbeiten
  Termine
  Kochen mit Freunden
Mittwoch
  Termine
  Anrufe erledigen
  Lesen
Donnerstag
  Konzentriert arbeiten
  Arzttermin
  Sport
Freitag
  Offenes abschließen
  Ablage und Post
  Kino
Samstag
  Wocheneinkauf
  Haushalt
  Freunde treffen
Sonntag
  Ausschlafen
  Ausflug
  Woche vorbereiten
");

pub const TRAVEL: Template = t("Reiseplanung", "Anreise, Unterkunft, Ausflüge, Packliste", "Persönlich", L::Clockwise, "Höhenlinien", "
Unsere Reise
! Wohin, wann, mit wem?
Anreise {ind-truck}
  Hinfahrt
  Rückfahrt
  Vor Ort unterwegs
    Tageskarte
    Leihräder
Unterkunft {home}
  Adresse und Telefon
  Ankunft ab 15 Uhr
  Frühstück inbegriffen?
Ausflüge {pin}
  Tag 1: Altstadt
  Tag 2: Wanderung
  Tag 3: Museum bei Regen
  Restaurants
Packliste {ind-package}
  Papiere
    Ausweis {todo-open}
    Fahrkarten {todo-open}
    Versicherungskarte {todo-open}
  Kleidung
    Regenjacke {todo-open}
    Feste Schuhe {todo-open}
  Elektronik
    Ladegerät {todo-open}
    Kopfhörer {todo-open}
Kosten {money}
  Überblick
  | Posten | Geplant | Bezahlt
  | Fahrt | 180 € | 0 €
  | Unterkunft | 420 € | 0 €
  | Essen | 250 € | 0 €
Vor der Abreise {clock}
  Blumen gießen lassen {todo-open}
  Post abbestellen {todo-open}
");

pub const GOALS: Template = t("Jahresziele", "Ziele nach Lebensbereichen", "Persönlich", L::Clockwise, "Sternbild", "
Mein Jahr
! Ein Wort als Motto
Gesundheit {heart}
  Dreimal in der Woche bewegen
  Sieben Stunden Schlaf
  Vorsorgetermin
Beruf {trend-up}
  Eine neue Aufgabe übernehmen
  Ein Zertifikat machen
Finanzen {money}
  Notgroschen aufbauen
  Verträge prüfen
Familie und Freunde {group}
  Ein gemeinsamer Abend je Woche
  Alte Freunde anrufen
Lernen {bookmark}
  Zwölf Bücher
  Eine Sprache auffrischen
Freizeit {star-full}
  Ein Wochenende in den Bergen
  Ein Instrument spielen
");

pub const RESUME: Template = t("Lebenslauf", "Stationen und Fähigkeiten", "Persönlich", L::Logic, "Nadelstreifen", "
Vorname Nachname
! Beruf und Schwerpunkt in einem Satz
Berufserfahrung {ind-factory}
  Seit 2022: Teamleitung
    Verantwortung für acht Personen
    Größter Erfolg
  2017 bis 2022: Fachkraft
    Wichtigste Aufgabe
    Größter Erfolg
Ausbildung {bookmark}
  2014 bis 2017: Studium
  2011 bis 2014: Lehre
  Weiterbildungen
Persönliches {male1}
  Geburtsdatum und Ort
  Adresse
  Telefon und E-Mail
Fähigkeiten {star-full}
  Projektleitung {bars-4}
  Tabellenkalkulation {bars-3}
  Programmieren {bars-2}
Sprachen {flag-blue}
  Muttersprache {bars-4}
  Englisch {bars-3}
  Spanisch {bars-1}
Interessen {heart}
  Ehrenamt
  Sport
  Musik
");

pub const BUDGET: Template = t("Haushaltsbudget", "Monatliche Ausgaben als Ringe", "Persönlich", L::Sunburst, "Glanz", "
Budget im Monat
> Innen die Bereiche, außen die Posten. Beträge anpassen, neue Posten als Unterpunkt anlegen.
Wohnen
  Miete 850 €
  Strom 60 €
  Internet 35 €
Leben
  Essen 380 €
  Drogerie 45 €
  Kleidung 60 €
Unterwegs
  Monatskarte 49 €
  Fahrrad 15 €
Vorsorge
  Versicherung 90 €
  Sparen 250 €
Freizeit
  Sport 30 €
  Ausgehen 80 €
  Urlaub 100 €
");

pub const MOVING: Template = t("Umzug", "Checkliste von der Kündigung bis zum Einzug", "Persönlich", L::TimelineVertical, "Kaki", "
Umzug
> Die Hauptäste folgen dem Kalender. Erledigtes abhaken: ein Klick auf das Kästchen genügt.
Drei Monate vorher {calendar}
  Wohnung kündigen {todo-open}
  Umzugsfirma anfragen {todo-open}
  Urlaub eintragen {todo-open}
Ein Monat vorher {ind-package}
  Kartons besorgen {todo-open}
  Aussortieren {todo-open}
  Strom und Internet ummelden {todo-open}
Eine Woche vorher {clock}
  Nachsendeauftrag {todo-open}
  Kisten beschriften {todo-open}
  Kühlschrank abtauen {todo-open}
Am Umzugstag {ind-truck}
  Zählerstände notieren {todo-open}
  Schlüssel übergeben {todo-open}
  Essen für alle Helfenden {todo-open}
Danach {home}
  Wohnsitz ummelden {todo-open}
  Namen an die Klingel {todo-open}
  Einweihung feiern {smiley-laugh}
");

/// Die Äste stehen in der Reihenfolge der Tiere im Design „Bauernhof“.
pub const FARM: Template = t("Bauernhof", "Tiere, Futter und tägliche Arbeiten", "Persönlich", L::Clockwise, "Bauernhof", "
Unser Bauernhof
> Tiere, Mengen und Namen anpassen. Tägliche Arbeiten abhaken, für neue Tiere einen Hauptast anlegen.
Hühner
  Legemehl, Körner und Kalk
  Tägliche Arbeiten
    Klappe am Morgen öffnen {todo-open}
    Eier einsammeln {todo-open}
    Klappe am Abend schließen {todo-open}
  Eier und Verkauf
  | Woche | Eier | Verkauft
  | 1 | 84 | 60
  | 2 | 91 | 72
Schweine
  Getreideschrot und Gemüse
  Tägliche Arbeiten
    Frisches Stroh einstreuen {todo-open}
    Tränke prüfen {todo-open}
  Auslauf und Suhle
Kühe
  Heu, Gras und Silage
  Tägliche Arbeiten
    Am Morgen melken {todo-open}
    Am Abend melken {todo-open}
  Milch an die Molkerei
  Klauen pflegen
Schafe
  Weide und Heu
  Weidezaun kontrollieren {todo-open}
  Schur im Frühjahr
  Wolle und Käse
Enten
  Körner und Grünfutter
  Badewasser wechseln {todo-open}
  Nachts in den Stall
Pferde
  Heu, Hafer und Möhren
  Tägliche Arbeiten
    Auf die Koppel bringen {todo-open}
    Box ausmisten {todo-open}
  Hufschmied alle acht Wochen
");

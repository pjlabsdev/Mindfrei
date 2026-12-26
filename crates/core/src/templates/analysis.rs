//! Analyse: bewerten, vergleichen, Ursachen finden.

use super::*;

pub const SWOT: Template = t("SWOT-Analyse", "Stärken, Schwächen, Chancen, Risiken", "Analyse", L::FourCorners, "Vielfarbig", "
SWOT-Analyse
> Stärken und Schwächen liegen im eigenen Haus, Chancen und Risiken kommen von außen. Danach verbinden: Welche Stärke nutzt welche Chance?
Schwächen
% #f6cf9c
  Wo verlieren wir Zeit oder Geld?
  Abhängig von einem Lieferanten
  Wenig bekannt
Risiken
% #f3b3ab
  Was könnte uns schaden?
  Steigende Preise
  Neue Vorschriften
Chancen
% #aacdf0
  Was ändert sich zu unseren Gunsten?
  Neue Märkte
  Förderprogramme
Stärken
% #a8dbb9
  Was können wir besser als andere?
  Erfahrenes Team
  Treue Stammkunden
  -> Neue Märkte
");

pub const DECISION: Template = t("Entscheidung", "Optionen mit Für und Wider", "Analyse", L::Mindmap, "Dreifarbig", "
Welche Option wählen wir?
Ausgangslage
  Was ist zu entscheiden?
  Bis wann?
  Wer entscheidet?
Kriterien
  Bewertung (1 bis 5)
  | Kriterium | Gewicht | Option A | Option B
  | Kosten | 3 | 4 | 2
  | Qualität | 3 | 3 | 5
  | Zeit | 2 | 4 | 3
  | Risiko | 1 | 3 | 4
Option A
  Dafür {mark-check}
    Günstiger
    Sofort verfügbar
  Dagegen {mark-cross}
    Weniger Spielraum
Option B
  Dafür {mark-check}
    Hält länger
    Lässt sich erweitern
  Dagegen {mark-cross}
    Längere Einführung
Nichts tun {stop-sign}
  Was passiert dann?
Entscheidung
  Gewählte Option
  Begründung in einem Satz
  Wann prüfen wir nach?
");

pub const FISHBONE: Template = t("Ursachenanalyse", "Ishikawa: 6 M", "Analyse", L::Fishbone, "Fertigung", "
Zu viel Ausschuss
> Rechts steht das Problem, an den Gräten die möglichen Ursachen. Bei jeder Ursache weiterfragen: Warum ist das so?
Mensch {male1}
  Einarbeitung zu kurz
  Wechselnde Schichten
Maschine {ind-gear}
  Werkzeug abgenutzt
  Wartung überfällig
Methode {list}
  Anweisung veraltet
  Prüfschritt fehlt
Material {ind-package}
  Schwankende Qualität
  Falsch gelagert
Messung {ind-gauge}
  Messgerät nicht kalibriert
  Zu kleine Stichprobe
Mitwelt {ind-thermometer}
  Temperatur in der Halle
  Schlechtes Licht
");

pub const EISENHOWER: Template = t("Eisenhower-Matrix", "Aufgaben nach Wichtigkeit und Dringlichkeit", "Analyse", L::FourCorners, "Plakatraster", "
Was zuerst?
> Oben das Wichtige, links das Dringende. Aufgaben mit der Maus von einem Feld ins andere ziehen.
Wichtig, nicht dringend {calendar}
  Einplanen
  Weiterbildung {todo-open}
  Jahresplanung {todo-open}
Weder noch {button_cancel}
  Streichen
  Alte Rundmails lesen
Dringend, nicht wichtig {arrow-right}
  Abgeben
  Raum buchen {todo-open}
  Statistik zusammenstellen {todo-open}
Wichtig und dringend {lightning}
  Sofort erledigen
  Kundenbeschwerde klären {todo-open}
  Angebot heute abgeben {todo-open}
");

pub const PEST: Template = t("PEST-Analyse", "Umfeld: Politik, Wirtschaft, Gesellschaft, Technik", "Analyse", L::UpDown, "Welthandel", "
Unser Umfeld
> Nur eintragen, was sich in den nächsten drei bis fünf Jahren ändert. Der Pfeil zeigt, ob es uns hilft oder schadet.
Politisch
  Neue Gesetze {trend-down}
  Förderungen {trend-up}
  Handelsabkommen {trend-flat}
Wirtschaftlich
  Zinsen und Inflation {trend-down}
  Kaufkraft {trend-flat}
  Löhne {trend-down}
Gesellschaftlich
  Alternde Bevölkerung {trend-flat}
  Mehr Umweltbewusstsein {trend-up}
  Arbeiten von überall {trend-up}
Technologisch
  Künstliche Intelligenz {trend-up}
  Automatisierung {trend-up}
  Datensicherheit {trend-down}
");

pub const HATS: Template = t("Sechs Denkhüte", "Ein Thema aus sechs Blickwinkeln", "Analyse", L::Radial, "Skyline", "
Unser Thema
> Alle setzen gleichzeitig denselben Hut auf, etwa fünf Minuten je Farbe. Blau eröffnet und schließt die Runde.
Weiß: Fakten
% #8a94a3
  Was wissen wir sicher?
  Welche Zahlen fehlen?
Rot: Gefühle
% #d64545
  Was sagt das Bauchgefühl?
  Was macht Freude oder Angst?
Schwarz: Risiken
% #2f3640
  Was kann schiefgehen?
  Was spricht dagegen?
Gelb: Chancen
% #d9a300
  Was ist der beste Fall?
  Wem nützt es?
Grün: Ideen
% #3a9a5b
  Was wäre ganz anders?
  Was lässt sich verbinden?
Blau: Vorgehen
% #2f74c0
  Was ist unsere Frage?
  Was nehmen wir mit?
");

pub const FIVE_WHYS: Template = t("Fünfmal Warum", "Der Ursache Schritt für Schritt auf den Grund gehen", "Analyse", L::Outline, "Konstruktionsplan", "
Die Maschine steht still
> Jede Antwort wird zur nächsten Frage. Aufhören, sobald eine Ursache gefunden ist, die sich dauerhaft abstellen lässt.
Ursache suchen {help}
  Warum? Die Sicherung ist durchgebrannt.
    Warum? Das Lager war überlastet.
      Warum? Es wurde nicht geschmiert.
        Warum? Die Ölpumpe fördert zu wenig.
          Warum? Im Ansaugrohr fehlt ein Sieb. {target}
Sofort helfen {ind-wrench}
  Sicherung tauschen {todo-open}
  Lager schmieren {todo-open}
Dauerhaft lösen {button_ok}
  Sieb einbauen {todo-open}
  Ölpumpe in den Wartungsplan aufnehmen {todo-open}
Wirkung prüfen {clock}
  Vier Wochen ohne Stillstand
");

pub const COMPETITORS: Template = t("Wettbewerbsvergleich", "Angebote im Vergleich", "Analyse", L::MatrixColumns, "Börsenkurs", "
Wettbewerbsvergleich
Merkmal
  Preis im Monat
  Zielgruppe
  Einfachheit
  Kundendienst
  Größte Stärke
  Größte Schwäche
Wir {star-full}
  29 €
  Kleine Betriebe
  Sehr einfach {bars-4}
  Telefon und E-Mail {bars-4}
  Persönliche Beratung
  Wenig bekannt
Anbieter A
  19 €
  Privatleute
  Einfach {bars-3}
  Nur E-Mail {bars-1}
  Niedriger Preis
  Wenige Funktionen
Anbieter B
  59 €
  Konzerne
  Schwierig {bars-1}
  Rund um die Uhr {bars-4}
  Großer Umfang
  Lange Einführung
");

pub const BUSINESS_MODEL: Template = t("Geschäftsmodell", "Kunden, Nutzen, Einnahmen und Kosten auf einer Seite", "Analyse", L::Grid, "Phasenplan", "
Geschäftsmodell
> Mit den Kunden und ihrem Nutzen beginnen, die Kosten kommen zuletzt. Je Feld genügen wenige Stichworte.
Kunden
  Für wen arbeiten wir?
  Wer bezahlt?
Kundennutzen
  Welches Problem lösen wir?
  Was macht uns einzigartig?
Wege zum Kunden
  Onlineshop
  Fachhandel
  Empfehlungen
Kundenbeziehung
  Persönliche Beratung
  Kundenkonto
Tätigkeiten
  Entwickeln
  Herstellen
  Verkaufen
Ressourcen
  Team und Wissen
  Werkstatt
  Marke
Partner
  Lieferanten
  Versanddienst
Einnahmen
  Verkauf
  Wartungsvertrag
Kosten
  Löhne
  Material
  Miete
");

pub const JOURNEY: Template = t("Kundenreise", "Vom ersten Kontakt bis zur Empfehlung", "Analyse", L::TimelineBelow, "Liniennetz", "
Kundenreise
> Aus Sicht einer echten Person beschreiben, nicht aus Sicht der Abteilungen. Schlechte Stationen zuerst verbessern.
Aufmerksam werden {smiley-neutral}
  Anzeige oder Empfehlung
  „Das könnte mir helfen.“
Vergleichen {help}
  Website und Bewertungen
  Fragen zum Preis
Kaufen {money}
  Bestellung in drei Schritten
  Unklare Versandkosten {smily_bad}
  ! Hier brechen viele ab
Erhalten {ind-package}
  Nachricht zur Lieferung
  Gute Verpackung {smiley-good}
Benutzen {ind-wrench}
  Kurze Anleitung
  Hilfe am Telefon
Weitersagen {heart}
  Bewertung schreiben
  Gutschein für Freunde
");

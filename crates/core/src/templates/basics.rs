//! Grundlagen: je Grundform ein kurzes, echtes Beispiel, das zeigt, wofür sie taugt.

use super::*;

pub const BLANK: Template = t("Leere Mindmap", "Nur das zentrale Thema", "Grundlagen", L::Mindmap, "", "Zentrales Thema");

pub const ORG_CHART: Template = t("Organigramm", "Leitung und Bereiche", "Grundlagen", L::OrgChart, "Organigramm", "
Geschäftsführung {avatar-1}
> Je Kasten eine Stelle: oben die Funktion, darunter der Name. Unbesetzte Stellen mit der roten Flagge kennzeichnen.
Assistenz {phone}
  Termine und Reisen
  Empfang
Technik {ind-gear}
  Entwicklung
  Fertigung
  Qualität
Vertrieb {trend-up}
  Innendienst
  Außendienst
  Kundendienst
Verwaltung {money}
  Buchhaltung
  Personal
  Einkauf
IT {ind-plug}
  Betrieb
  Anwendungen
  Stelle offen {flag}
");

pub const LOGIC: Template = t("Logische Karte", "Alle Äste nach rechts", "Grundlagen", L::Logic, "Modern", "
Homeoffice einführen
> Von links nach rechts lesen: vom Thema über die Gründe bis zu den Folgen.
Warum
  Weniger Pendelzeit
  Ruhiges Arbeiten
  Mehr Bewerbungen
Was es braucht
  Ausstattung
    Notebook und Bildschirm
    Sicherer Zugang
  Regeln
    Kernzeit von 10 bis 15 Uhr
    Zwei feste Bürotage
Was schwierig wird
  Einarbeitung neuer Leute
  Vertrauliche Unterlagen
Erster Schritt
= Danach entscheiden
  Drei Monate testen
  Mit einem Team beginnen
");

pub const TREE: Template = t("Baumdiagramm", "Hauptäste nebeneinander, darunter Listen", "Grundlagen", L::Tree, "Energie und Umwelt", "
Energiequellen
> Gut für Einteilungen: oben der Oberbegriff, darunter die Gruppen mit ihren Beispielen.
Erneuerbar
  Sonne
    Strom
    Wärme
  Wind
    An Land
    Auf See
  Wasserkraft
  Erdwärme
Fossil
  Kohle
  Erdöl
  Erdgas
Kernkraft
  Kernspaltung
  Kernfusion
    Noch in der Forschung
Speicher
  Batterien
  Pumpspeicher
  Wasserstoff
");

pub const BRACE: Template = t("Klammerdiagramm", "Gliedern mit geschweiften Klammern", "Grundlagen", L::BracketRight, "Minimalismus", "
Fahrrad
> Zerlegt ein Ganzes in seine Teile, von der Baugruppe bis zum Einzelteil.
Rahmen und Gabel
  Hauptrahmen
  Gabel
  Sattelstütze
Antrieb
  Kurbel
  Kette
  Schaltung
    Schalthebel
    Schaltwerk
Laufräder
  Felge
  Speichen
  Reifen
Bremsen
  Bremshebel
  Bremsscheibe
Sicherheit
  Beleuchtung
  Klingel
  Reflektoren
");

pub const TIMELINE: Template = t("Zeitachse", "Ereignisse der Reihe nach", "Grundlagen", L::TimelineVertical, "Zeitachse", "
Unsere Firmengeschichte
> Jeder Hauptast ist ein Zeitpunkt, die Unterpunkte erzählen, was geschah.
1998 {home}
  Gründung in einer Garage
  Zwei Leute, ein Auftrag
2004 {ind-factory}
  Erste eigene Halle
  25 Beschäftigte
2011 {pin}
  Standort in Spanien
  Erste Kunden in Übersee
2019 {trophy}
  Preis für gutes Design
  Umstellung auf Ökostrom
Heute {star-full}
  180 Beschäftigte
  Drei Standorte
Ausblick {launch}
  Neues Werk
  Klimaneutral
");

pub const MATRIX: Template = t("Matrix", "Zeilen und Spalten", "Grundlagen", L::Matrix, "Kontobuch", "
Wer macht was
> Zeilen sind Aufgaben, Spalten sind Rollen. Je Aufgabe genau eine Person, die entscheidet.
Aufgabe
  Leitung
  Fachbereich
  IT
  Einkauf
Bedarf klären
  Entscheidet
  Führt aus
  Berät
  Wird informiert
Angebote einholen
  Wird informiert
  Berät
  Berät
  Führt aus
Auswahl treffen
  Entscheidet
  Berät
  Berät
  Führt aus
Einführung
  Wird informiert
  Berät
  Führt aus
  Wird informiert
");

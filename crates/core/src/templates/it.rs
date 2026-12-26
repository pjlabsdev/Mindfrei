//! IT: Systeme, Fehler, Anforderungen, Veröffentlichung.

use super::*;

pub const ARCHITECTURE: Template = t("Software-Architektur", "Bausteine eines Systems", "IT", L::UpDown, "Platine", "
Software-Architektur
> Die gestrichelten Linien zeigen, wer mit wem spricht. Je Baustein eine Aufgabe und eine zuständige Person festhalten.
Oberfläche {home}
  Web-App
  -> Schnittstelle | HTTPS
  Mobile App
  Verwaltung
Dienste {ind-gear}
  Schnittstelle
  Anmeldung
  Bestellungen
  -> Datenbank | liest und schreibt
  Benachrichtigungen
Daten {ind-package}
  Datenbank
  Zwischenspeicher
  Dateiablage
Externe Systeme {ind-plug}
  Zahlungsanbieter
  E-Mail-Versand
  Buchhaltung
Betrieb {ind-gauge}
  Testumgebung
  Überwachung
  Sicherung jede Nacht
Sicherheit {encrypted}
  Rollen und Rechte
  Verschlüsselung
  Protokollierung
");

pub const BUG: Template = t("Fehleranalyse", "Vom Fehlerbild zur Vorbeugung", "IT", L::Rows, "Cyber", "
Fehleranalyse
> Von oben nach unten vorgehen. Erst beheben, wenn der Fehler sich zuverlässig nachstellen lässt.
1. Beobachten {info}
  Was ist passiert?
  Seit wann und wie oft?
  Wer ist betroffen?
2. Nachstellen {ind-lab}
  Schritte aufschreiben
  Version und System
  Protokoll sichern
3. Eingrenzen {target}
  Was wurde zuletzt geändert?
  Kleinstes Beispiel
  Vermutung prüfen
4. Beheben {ind-wrench}
  Test schreiben, der fehlschlägt
  Ursache ändern
  Zweites Paar Augen
5. Vorbeugen {safe-helmet}
  Ähnliche Stellen suchen
  Überwachung ergänzen
  Wissen teilen
");

pub const REQUIREMENTS: Template = t("Anforderungen", "Zielgruppe, Probleme, Funktionen, Messgrößen", "IT", L::BracketRight, "Konzern", "
Anforderungen
> Jede Anforderung aus Sicht der Nutzenden schreiben: Als … möchte ich …, damit …
Zielgruppe
  Neue Nutzende
  Tägliche Nutzende
  Verwaltung
Probleme
  Daten werden doppelt erfasst
  Suche findet zu wenig
Funktionen
  Muss {full-1}
    Anmelden
    Suchen und filtern
    Als PDF ausgeben
  Soll {full-2}
    Dunkle Ansicht
    Tastenkürzel
  Kann {full-3}
    Eigene Farben
Qualität
  Antwort in unter einer Sekunde
  Bedienbar ohne Maus
  Datenschutz
Nicht-Ziele
  Eigene App fürs Telefon
Messgrößen
  80 % finden es ohne Hilfe
  Halb so viele Anfragen
");

pub const RELEASE: Template = t("Software-Veröffentlichung", "Checkliste vom letzten Test bis zur Nachlese", "IT", L::Tree, "Pixelwelt", "
Version 2.0
> Von links nach rechts abhaken. Ohne geprüften Rückweg geht nichts live.
Vorbereiten
  Umfang einfrieren {todo-open}
  Änderungen beschreiben {todo-open}
  Versionsnummer setzen {todo-open}
Prüfen
  Automatische Tests {todo-open}
  Auf jedem System starten {todo-open}
  Alte Dateien öffnen {todo-open}
Absichern
  Datensicherung {todo-open}
  Rückweg testen {todo-open}
Ausliefern
  Erst für 10 % freigeben {todo-open}
  Für alle freigeben {todo-open}
  Ankündigung verschicken {todo-open}
Beobachten
  Fehlermeldungen {todo-open}
  Rückmeldungen sammeln {todo-open}
  Nachlese im Team {todo-open}
");

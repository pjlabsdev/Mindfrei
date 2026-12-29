//! Seite „Bearbeiten“: Maus, Kopieren und Einfügen, Bilder und Links, Rückgängig.

use super::rows::check;
use super::*;
use crate::app::behaviour::{CopyWhat, EmptyDoubleClick, PasteCells, PasteImage, PasteOwn, PasteText, RootDrag};
use crate::app::syslook;

pub(super) fn editing(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Mausaktionen");
    Row::new("Auf leerer Fläche ziehen:")
        .info("Die Arbeitsfläche verschieben Sie immer auch mit der rechten oder mittleren Maustaste, mit Leertaste + Ziehen oder durch Scrollen.")
        .select(ui, k, &mut app.marquee_select, &[(true, "Punkte mit Rahmen auswählen"), (false, "Arbeitsfläche verschieben")]);
    Row::new("Auf leere Fläche doppelklicken:").select(
        ui,
        k,
        &mut app.beh.empty_dblclick,
        &[(EmptyDoubleClick::Topic, "Freies Thema anlegen"), (EmptyDoubleClick::Fit, "Map einpassen"), (EmptyDoubleClick::Nothing, "Nichts tun")],
    );
    Row::new("Einen Punkt ziehen:")
        .info("Bei „Frei verschieben“ hängt Alt beim Loslassen den Punkt um. Bei „An anderen Punkt hängen“ verschiebt Umschalt + Ziehen ihn frei.")
        .select(ui, k, &mut app.free_move, &[(true, "Frei verschieben"), (false, "An anderen Punkt hängen")]);
    Row::new("Zentrales Thema ziehen:")
        .info("Mit Umschalt gilt das jeweils andere: Thema oder ganze Map. Blatt und Raster bleiben dabei liegen. Bei Zeitachse, Fischgräte, Tabelle und Ringen bewegt sich immer die ganze Map. Hängt Ziehen Punkte um, statt sie frei zu verschieben, bleibt das Thema fest und nur Umschalt + Ziehen verschiebt es.")
        .select(ui, k, &mut app.beh.root_drag, &[(RootDrag::Topic, "Nur das Thema verschieben"), (RootDrag::Map, "Ganze Map verschieben"), (RootDrag::Canvas, "Arbeitsfläche verschieben")]);

    check(ui, k, &mut app.beh.finger_pans, "Auf dem Touchscreen mit einem Finger schieben", Some("Ein Finger verschiebt die Arbeitsfläche, statt einen Auswahlrahmen zu ziehen. Ein ausgewählter Punkt geht weiter mit dem Finger mit, zwei Finger zoomen."));
    for (label, v, about) in [
        ("Scrollgeschwindigkeit der Maus:", &mut app.beh.scroll_wheel, "Gilt für das Mausrad auf der Arbeitsfläche und in allen Listen. 100 % ist die Geschwindigkeit des Systems."),
        ("Scrollgeschwindigkeit des Trackpads:", &mut app.beh.scroll_pad, "Gilt für zwei Finger auf dem Trackpad, auch auf der Magic Mouse. 100 % ist die Geschwindigkeit des Systems."),
    ] {
        Row::new(label).info(about).show(ui, k, |ui| syslook::spin(ui, v, crate::app::scrolling::RANGE, 25.0, 78.0, |d| d.suffix(" %")));
    }

    band(ui, k, "Kopieren und Einfügen");
    Row::new("Beim Kopieren übernehmen:")
        .info("Gilt für ⌘C. Für einen einzelnen Vorgang: „Kopieren als“ im Kontextmenü oder unter Start › Zwischenablage.")
        .select(ui, k, &mut app.beh.copy_what, &[(CopyWhat::Branch, "Thema mit Unterpunkten"), (CopyWhat::Topic, "Nur das Thema"), (CopyWhat::Text, "Nur Text")]);
    Row::new("Kopierte Themen einfügen:")
        .info("Gilt für ⌘V. Für einen einzelnen Vorgang: „Einfügen als“ im Kontextmenü oder unter Start › Zwischenablage.")
        .select(ui, k, &mut app.beh.paste_own, &[(PasteOwn::All, "Alles beibehalten"), (PasteOwn::Target, "Format des Ziels"), (PasteOwn::Text, "Nur Text")]);
    Row::new("Text aus anderen Programmen einfügen:")
        .info("Als Gliederung wird jede Zeile ein Punkt, eingerückte Zeilen werden Unterpunkte. Text aus Mindfrei selbst behält immer seine Punkte.")
        .select(ui, k, &mut app.beh.paste_text, &[(PasteText::Outline, "Als Gliederung"), (PasteText::One, "Als ein Punkt"), (PasteText::Ask, "Jedes Mal fragen")]);
    Row::new("Zellen aus einer Tabelle einfügen:")
        .info("Gilt für Zellen aus Excel und anderen Tabellenprogrammen. Ist eine Tabelle im Punkt ausgewählt, kommen sie immer in deren Zellen.")
        .select(ui, k, &mut app.beh.paste_cells, &[(PasteCells::Table, "Als Tabelle"), (PasteCells::Outline, "Als Gliederung"), (PasteCells::Ask, "Jedes Mal fragen")]);
    Row::new("Bild aus der Zwischenablage einfügen:").select(ui, k, &mut app.beh.paste_image, &[(PasteImage::Topic, "In das gewählte Thema"), (PasteImage::Child, "Als neuer Unterpunkt")]);
    check(ui, k, &mut app.beh.paste_button, "Nach dem Einfügen die Einfügeoptionen anbieten", Some("Ein kleiner Knopf am eingefügten Punkt wechselt nachträglich zwischen „Nur Text“ und „Mit Format“."));
    check(
        ui,
        k,
        &mut app.beh.paste_spacing,
        "Beim Einfügen fehlendes Leerzeichen nach einem Satz ergänzen",
        Some("Gilt beim Schreiben in einem Punkt, wenn Text direkt hinter einen Punkt, ein Ausrufezeichen oder ein Fragezeichen kommt. Adressen und Zahlen bleiben unverändert."),
    );

    band(ui, k, "Bilder und Links");
    let mut shrink = app.beh.image_edge > 0;
    let about = "Bilder werden in der Map-Datei gespeichert. Verkleinern hält die Datei klein; ohne bleibt die volle Auflösung erhalten.";
    if check(ui, k, &mut shrink, "Große Bilder beim Einfügen verkleinern", Some(about)).changed() {
        app.beh.image_edge = if shrink { crate::media::MAX_EMBED_EDGE } else { 0 };
    }
    Row::new("Längste Seite höchstens:").under(shrink).show(ui, k, |ui| {
        // ausgeschaltet steht hier grau der Wert, der beim Einschalten gilt
        let mut edge = if shrink { app.beh.image_edge } else { crate::media::MAX_EMBED_EDGE };
        if syslook::spin(ui, &mut edge, 200..=8000, 100.0, 78.0, |d| d).changed() && shrink {
            app.beh.image_edge = edge;
        }
        ui.label(crate::i18n::tr("Pixel"));
    });
    check(ui, k, &mut app.beh.paste_format, "Formatierung aus anderen Programmen behalten", Some("Fett, Kursiv, Unterstreichung, Farbe, Schrift und Größe gelten für den Punkt, wenn die ganze Zeile so formatiert ist."));
    check(ui, k, &mut app.beh.paste_links, "Eingefügte Webadressen als Link übernehmen", Some("Gilt auch für E-Mail-Adressen, wenn ein Punkt sonst nichts enthält. Der Text bleibt stehen."));
    check(ui, k, &mut app.beh.link_mark_opens, "Klick auf das Link-Zeichen öffnet den Link", Some("Alt-Klick auf den Punkt öffnet den Link immer."));

    band(ui, k, "Rückgängig");
    Row::new("Schritte für Rückgängig:")
        .info("Mehr Schritte für Rückgängig brauchen bei großen Maps mehr Arbeitsspeicher.")
        .show(ui, k, |ui| syslook::spin(ui, &mut app.beh.undo_max, 10..=1000, 10.0, 78.0, |d| d));
}

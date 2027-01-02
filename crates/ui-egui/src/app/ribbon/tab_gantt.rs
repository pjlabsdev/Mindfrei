//! Kontext-Register „Gantt“: alles zum Diagramm an einer Stelle, geordnet wie in Office. Es ist da,
//! solange die Gantt-Ansicht zu sehen ist.

use super::*;
use crate::app::sheet_ui::office::{self, Lead};
use crate::i18n::tr;

/// Wechselt die Ansicht zu Gantt, liegt ihr Register vorn; danach geht es im vorigen weiter.
/// Register, die zum Blatt gehören, schließen beim Wechsel.
pub(super) fn follow_view(app: &mut Mindfrei, ctx: &egui::Context) {
    // Ansicht des letzten Bilds und das Register, aus dem man in die Gantt-Ansicht kam
    let id = egui::Id::unique("pj_ribbon_view");
    let last: Option<(View, usize)> = ctx.data(|d| d.get_temp(id));
    let back = last.map_or(VIEW_TAB, |l| l.1);
    let mut from = back;
    if last.is_some_and(|l| l.0 != app.view) {
        app.leave_sheet_tools();
    }
    if app.view == View::Gantt {
        if last.is_some_and(|l| l.0 != View::Gantt) && app.ribbon_tab != GA_TAB {
            from = app.ribbon_tab;
            app.ribbon_tab = GA_TAB;
        }
    } else if app.ribbon_tab == GA_TAB {
        app.ribbon_tab = back;
    }
    ctx.data_mut(|d| d.insert_temp(id, (app.view, from)));
}

pub(super) fn tab_gantt(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let open = group_launch(ui, k, "Aufgaben", ("node.taskEdit", "Alle Angaben zur ausgewählten Aufgabe: Termine, Verantwortlich, Fortschritt und Erinnerung", app.gate("node.taskEdit")), |ui| {
        if big(ui, k, Icon::TaskAdd, "Neue\nAufgabe", "Neue Aufgabe nach der ausgewählten anlegen (Enter)", false, app.gate("view.ganttAddTask")).clicked() {
            app.run("view.ganttAddTask");
        }
        column(ui, |ui| {
            let diamond = app.is_on("task.milestone");
            let linking = app.gantt_links.by_click;
            // die Auswahl kann ein Punkt sein, der hier gar nicht zu sehen ist
            let rows = app.gantt_rows();
            let task = app.targets().iter().any(|t| rows.iter().any(|r| r.id == *t && !r.summary));
            for (icon, label, tip, on, id) in [
                (Icon::Milestone, "Meilenstein", "Ausgewählte Aufgabe als Meilenstein (Raute) markieren", diamond, "task.milestone"),
                (Icon::TaskLink, "Verknüpfen", "Ausgewählte Aufgabe mit der nächsten angeklickten verknüpfen: die zweite beginnt erst nach der ersten", linking, "view.ganttLink"),
                (Icon::TaskUnlink, "Verknüpfung lösen", "Verknüpfungen der ausgewählten Aufgabe zu ihren Vorgängern lösen", false, "task.unlink"),
            ] {
                if small(ui, k, icon, label, tip, on, app.gate(id).and(task || linking, "Zuerst eine Aufgabe im Diagramm anklicken")).clicked() {
                    app.run(id);
                }
            }
        });
    });
    if open {
        // die Auswahl kann ein Punkt sein, der hier gar nicht zu sehen ist
        if app.gantt_rows().iter().any(|r| r.id == app.s.sel) {
            app.run("node.taskEdit");
        } else {
            app.refuse(gates::name_of("node.taskEdit"), "Zuerst eine Aufgabe im Diagramm anklicken");
        }
    }
    let open = group_launch(ui, k, "Zeitskala", ("dialog.zoom", "Zoom der Zeitskala: feste Stufen, ganzer Plan oder eigener Wert", app.gate("dialog.zoom")), |ui| {
        let fit = app.gantt_scale_is("view.ganttScaleFit");
        let steps = [
            (Icon::ScaleDays, "Tage", "Zeitskala: jeder Tag einzeln", "view.ganttScaleDays"),
            (Icon::ScaleWeeks, "Wochen", "Zeitskala: Wochen gut lesbar", "view.ganttScaleWeeks"),
            (Icon::ScaleMonths, "Monate", "Zeitskala: viele Monate auf einen Blick", "view.ganttScaleMonths"),
        ]
        .map(|s| (s, app.gantt_scale_is(s.3)));
        if big(ui, k, Icon::ScaleFit, "Ganzer\nPlan", "Den ganzen Plan ins Fenster einpassen; stufenlos mit ⌘ und Mausrad", fit, true).clicked() {
            app.run("view.ganttScaleFit");
        }
        column(ui, |ui| {
            for ((icon, label, tip, id), on) in steps {
                if small(ui, k, icon, label, tip, on, true).clicked() {
                    app.run(id);
                }
            }
        });
        if big(ui, k, Icon::GoToday, "Heute", "Zum heutigen Tag rollen", false, true).clicked() {
            app.run("view.ganttGoToday");
        }
    });
    if open {
        app.run("dialog.zoom");
    }
    let g = app.gantt;
    let open = group_launch(ui, k, "Zeitachse", ("dialog.gantt", "Zeitachse im Einzelnen einstellen: Jahr, Kalenderwochen und Heute-Linie", app.gate("dialog.gantt")), |ui| {
        column(ui, |ui| {
            if check(ui, "Heute-Linie", "Gantt: senkrechte rote Linie beim heutigen Datum", g.today) {
                app.run("view.ganttToday");
            }
            if check(ui, "Jahr", "Gantt: Zeile mit dem Jahr über den Monaten", g.year) {
                app.run("view.ganttYear");
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if check(ui, "Kalenderwochen", "Gantt: Zeile mit den Kalenderwochen (KW nach ISO 8601)", g.weeks) {
                    app.run("view.ganttWeeks");
                }
                week_menu(app, ui, k);
            });
        });
    });
    if open {
        app.run("dialog.gantt");
    }
    let open = group_launch(ui, k, "Balken", ("dialog.ganttBars", "Balken im Einzelnen einstellen: Form, Farbe und Fortschritt der Sammelbalken, kritischer Pfad, Überfälliges und Basisplan", app.gate("dialog.ganttBars")), |ui| {
        column(ui, |ui| {
            for (label, tip, on, id) in [
                ("Sammelbalken", "Balken über zusammengehörigen Aufgaben, vom ersten Start bis zum letzten Ende", g.summary.show, "view.ganttSummary"),
                ("Kritischer Pfad", "Aufgaben hervorheben, die das Ende des Plans bestimmen: verspätet sich eine, verspätet sich alles", g.critical, "view.ganttCritical"),
                ("Überfälliges rot", "Aufgaben, deren Ende vorbei ist und die noch nicht fertig sind, rot zeigen", g.overdue, "view.ganttOverdue"),
            ] {
                if check(ui, label, tip, on) {
                    app.run(id);
                }
            }
        });
    });
    if open {
        app.run("dialog.ganttBars");
    }
    group(ui, k, "Soll-Ist", |ui| {
        column(ui, |ui| {
            let tip = "Gantt: grauer Balken mit den ursprünglich geplanten Terminen unter jeder Aufgabe";
            if check_if(ui, "Basisplan", tip, g.baseline, app.gate("view.ganttBaseline")) {
                app.run("view.ganttBaseline");
            }
            if small(ui, k, Icon::PlanKeep, "Plan festhalten", "Merkt sich die Termine aller Aufgaben; ein dünner Balken zeigt danach, was sich verschoben hat", false, app.gate("task.keepPlan")).clicked() {
                app.run("task.keepPlan");
            }
            if small(ui, k, Icon::PlanDrop, "Plan löschen", "Festgehaltenen Plan löschen", false, app.gate("task.dropPlan")).clicked() {
                app.run("task.dropPlan");
            }
        });
    });
    #[cfg(not(target_arch = "wasm32"))]
    group(ui, k, "Exportieren", |ui| {
        if big(ui, k, Icon::ExportTable, "Als\nTabelle", "Aufgaben mit Zeitachse für Excel oder als CSV für andere Tabellenprogramme", false, true).clicked() {
            app.run("file.exportTasks");
        }
        if big(ui, k, Icon::ExportChart, "Als PDF\noder Bild", "Gantt-Diagramm als PDF oder Bild, Zeitraum und Inhalt wählbar", false, true).clicked() {
            app.run("file.exportPage");
        }
    });
}

/// Pfeil neben „Kalenderwochen“: „KW 52“ oder nur „52“.
fn week_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let b = menu_arrow(ui, k, "Beschriftung der Kalenderwochen", true);
    quick::named(ui, "view.ganttWeekLabel", b.rect);
    keytips::register(ui.ctx(), tr("Beschriftung der Kalenderwochen"), b.rect);
    crate::app::syslook::popup(&b).show(|ui| {
        ui.set_width(220.0);
        if office::menu_row(ui, k, Lead::None, tr("„KW“ vor der Wochenzahl"), "", app.gantt.week_label, gate(app.gantt.weeks, "Zuerst „Kalenderwochen“ einschalten")).clicked() {
            app.run("view.ganttWeekLabel");
        }
        ui.separator();
        if office::menu_row(ui, k, Lead::None, tr("Zeitachse und Balken …"), "", false, true).clicked() {
            app.run("dialog.gantt");
        }
    });
}

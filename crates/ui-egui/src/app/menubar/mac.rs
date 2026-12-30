//! Menüleiste über AppKit (muda). Kennungen der Einträge: „Menü/Nummer“.

use super::{without_map, Item, MENUS};
use muda::{accelerator::Accelerator, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};

thread_local! {
    static BAR: std::cell::OnceCell<Option<Menu>> = const { std::cell::OnceCell::new() };
    /// Einträge, die eine offene Mindmap brauchen, und ob sie gerade gesperrt sind
    static NEED_MAP: std::cell::RefCell<(Vec<MenuItem>, bool)> = const { std::cell::RefCell::new((Vec::new(), false)) };
    /// Untermenüs der zuletzt geöffneten Mindmaps (Ablage und Dock) und die Dateien, die gerade darin stehen
    static RECENT: std::cell::RefCell<(Vec<RecentMenu>, Vec<String>)> = const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

struct RecentMenu {
    menu: Submenu,
    /// Anfang der Kennungen
    ids: &'static str,
    /// letzter Eintrag: Kennung und Text
    last: (&'static str, &'static str),
}

/// Legt ein Untermenü der zuletzt geöffneten Mindmaps an; [`sync_recent`] füllt es.
pub(super) fn recent_menu(ids: &'static str, last: (&'static str, &'static str)) -> Submenu {
    let menu = Submenu::new(crate::i18n::tr("Zuletzt geöffnete Mindmaps"), false);
    RECENT.with(|c| c.borrow_mut().0.push(RecentMenu { menu: menu.clone(), ids, last }));
    menu
}

/// Gewählte Einträge, die das nächste Bild abholt
static PICKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn build() -> Option<Menu> {
    let tr = crate::i18n::tr;
    let bar = Menu::new();
    let mut windows = None;
    for (m, (title, items)) in MENUS.iter().enumerate() {
        let sub = Submenu::new(tr(title), true);
        for (i, it) in items.iter().enumerate() {
            let id = MenuId::new(format!("{m}/{i}"));
            let r = match *it {
                Item::Key(label, _) | Item::Run(label, ..) => {
                    let accel = match *it {
                        Item::Key(_, a) | Item::Run(_, _, Some(a)) => a.parse::<Accelerator>().ok(),
                        _ => None,
                    };
                    let entry = MenuItem::with_id(id, tr(label), true, accel);
                    let r = sub.append(&entry);
                    if !without_map(title, it) {
                        NEED_MAP.with(|n| n.borrow_mut().0.push(entry));
                    }
                    r
                }
                Item::Recent => sub.append(&recent_menu("recent/", ("clear", "Liste leeren"))),
                Item::Sep => sub.append(&PredefinedMenuItem::separator()),
                Item::System(kind) => {
                    let p = match kind {
                        "services" => PredefinedMenuItem::services(None),
                        "hide" => PredefinedMenuItem::hide(None),
                        "hideOthers" => PredefinedMenuItem::hide_others(None),
                        "showAll" => PredefinedMenuItem::show_all(None),
                        "minimize" => PredefinedMenuItem::minimize(None),
                        "zoom" => PredefinedMenuItem::maximize(None),
                        "fullscreen" => PredefinedMenuItem::fullscreen(None),
                        _ => PredefinedMenuItem::bring_all_to_front(None),
                    };
                    sub.append(&p)
                }
            };
            r.ok()?;
        }
        bar.append(&sub).ok()?;
        if *title == "Fenster" {
            windows = Some(sub);
        }
    }
    bar.init_for_nsapp();
    if let Some(sub) = windows {
        // AppKit trägt hier unten und im Menü des Docks alle offenen Fenster ein. Geht erst, wenn die
        // Leiste eingesetzt ist.
        sub.set_as_windows_menu_for_nsapp();
    }
    Some(bar)
}

/// Legt die Leiste einmal an (im ersten Bild, wenn AppKit läuft).
pub fn install(ctx: &egui::Context) {
    BAR.with(|b| {
        if b.get().is_none() {
            let _ = b.set(build());
            super::dock::install(ctx);
            // jede Auswahl weckt die App, sonst wirkt sie erst bei der nächsten Mausbewegung
            let wake = ctx.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                if e.id().0.starts_with("dock/") {
                    super::dock::come_forward();
                }
                picked().push(e.id().0.clone());
                crate::app::windows::wake_front(&wake);
            })));
            ctx.request_repaint();
        }
    });
}

/// Sperrt, was eine Mindmap braucht, solange keine offen ist.
pub fn sync_resting(resting: bool) {
    NEED_MAP.with(|n| {
        let (items, off) = &mut *n.borrow_mut();
        if *off != resting {
            *off = resting;
            // ohne Hinweis: Ein gesperrter Eintrag im Mac-Menü kann keinen zeigen
            items.iter().for_each(|i| i.set_enabled(!resting));
        }
    });
}

/// Untermenüs an die Liste angleichen; tut nichts, solange sie gleich bleibt.
pub fn sync_recent(files: &[String]) {
    RECENT.with(|c| {
        let (menus, shown) = &mut *c.borrow_mut();
        if shown == files {
            return;
        }
        let names = crate::app::recent::labels(files);
        for RecentMenu { menu, ids, last } in menus {
            while menu.remove_at(0).is_some() {}
            for (i, name) in names.iter().enumerate() {
                // „&“ kennzeichnet sonst einen Kurzbuchstaben
                let _ = menu.append(&MenuItem::with_id(format!("{ids}{i}"), name.replace('&', "&&"), true, None));
            }
            if !files.is_empty() {
                let _ = menu.append(&PredefinedMenuItem::separator());
                let _ = menu.append(&MenuItem::with_id(format!("{ids}{}", last.0), crate::i18n::tr(last.1), true, None));
            }
            // ohne Hinweis: Das leere Untermenü geht auch in anderen Programmen nicht auf
            menu.set_enabled(!files.is_empty());
        }
        *shown = files.to_vec();
    });
}

fn picked() -> std::sync::MutexGuard<'static, Vec<String>> {
    PICKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Wartet ein gewählter Eintrag auf ein Bild?
pub fn waiting() -> bool {
    !picked().is_empty()
}

/// Gewählte Einträge seit dem letzten Bild.
pub fn poll() -> Vec<String> {
    std::mem::take(&mut *picked())
}

/// Text in der Zwischenablage (für „Einsetzen“ aus dem Menü).
#[allow(unsafe_code)]
pub fn pasteboard_text() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    let pb = NSPasteboard::generalPasteboard();
    // SAFETY: NSPasteboardTypeString ist eine Konstante von AppKit
    let t = pb.stringForType(unsafe { NSPasteboardTypeString })?;
    Some(t.to_string())
}

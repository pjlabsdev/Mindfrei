//! Was das System über Schreibmarke und Bewegungen sagt: Wie schnell die Schreibmarke blinkt, ob
//! überhaupt, und ob jemand Bewegungen reduziert haben möchte (Bedienungshilfen). Unter Linux auch, ob
//! es dunkel ist, das meldet dort sonst niemand. Reduzierte
//! Bewegungen gehen der eigenen Einstellung „Animationen“ vor. Gelesen beim Start und immer, wenn das
//! Fenster wieder nach vorne kommt.

use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Feel {
    /// Bewegungen reduzieren
    pub(super) calm: bool,
    /// Sekunden, die die Schreibmarke zu sehen und nicht zu sehen ist; `None` = sie blinkt nicht
    pub(super) blink: Option<(f32, f32)>,
    /// dunkles Erscheinungsbild; `None` = hier nicht gefragt oder unbekannt
    pub(super) dark: Option<bool>,
}

/// Wie in egui, wenn das System nichts sagt
const NORMAL: Feel = Feel { calm: false, blink: Some((0.5, 0.5)), dark: None };

static NOW: Mutex<Feel> = Mutex::new(NORMAL);
/// Hat das System schon einmal geantwortet?
#[cfg(target_os = "linux")]
static ANSWERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    /// Tests lesen das System nicht, sie geben vor, was es sagt
    pub(super) static TOLD: std::cell::Cell<Feel> = const { std::cell::Cell::new(NORMAL) };
}

pub(super) fn now() -> Feel {
    #[cfg(test)]
    return TOLD.get();
    #[cfg(not(test))]
    *NOW.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Fragt das System neu; weckt die Oberfläche, wenn sich etwas geändert hat.
pub(super) fn refresh(ctx: &egui::Context) {
    if cfg!(test) {
        return;
    }
    let ctx = ctx.clone();
    let ask = move || {
        let new = checked(read());
        let mut now = NOW.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *now != new {
            *now = new;
            ctx.request_repaint();
        }
        #[cfg(target_os = "linux")]
        ANSWERED.store(true, std::sync::atomic::Ordering::Release);
    };
    // unter Linux antwortet ein eigenes Programm, darauf wartet kein Bild
    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    let _ = std::thread::Builder::new().name("system-gefuehl".into()).spawn(ask);
    #[cfg(not(all(unix, not(target_os = "macos"), not(target_arch = "wasm32"))))]
    ask();
}

/// Beim Start einen Moment auf die erste Antwort warten: Sonst blitzte das Fenster hell auf, bevor es
/// dunkel wird. Antwortet das System nicht, geht es ohne sie weiter.
#[cfg(target_os = "linux")]
pub(super) fn first(ctx: &egui::Context) {
    refresh(ctx);
    let start = std::time::Instant::now();
    while !ANSWERED.load(std::sync::atomic::Ordering::Acquire) && start.elapsed() < std::time::Duration::from_millis(300) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Unsinnige Zeiten begrenzen; ohne Pause (oder fast) ist nichts vom Blinken zu sehen.
fn checked(f: Feel) -> Feel {
    let ok = |t: f32| t.is_finite() && t >= 0.05;
    let blink = f.blink.filter(|&(on, off)| !f.calm && ok(on) && ok(off) && on <= 30.0).map(|(on, off)| (on, off.min(5.0)));
    Feel { blink, ..f }
}

/// Übernimmt das Blinken in den Stil von egui.
pub(super) fn apply(ctx: &egui::Context, feel: Feel) {
    let (on, off) = feel.blink.unwrap_or((0.5, 0.5));
    let c = &ctx.global_style().visuals.text_cursor;
    if (c.blink, c.on_duration, c.off_duration) != (feel.blink.is_some(), on, off) {
        ctx.all_styles_mut(|s| {
            let c = &mut s.visuals.text_cursor;
            (c.blink, c.on_duration, c.off_duration) = (feel.blink.is_some(), on, off);
        });
    }
}

#[cfg(target_os = "macos")]
fn read() -> Feel {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSUserDefaults};
    let calm = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
    let set = NSUserDefaults::standardUserDefaults();
    // Millisekunden; fehlen sie, gilt die Vorgabe des Systems
    let ms = |key: &str| {
        let key = NSString::from_str(key);
        set.objectForKey(&key).map(|_| set.doubleForKey(&key) as f32 / 1000.0)
    };
    let (on, off) = (ms("NSTextInsertionPointBlinkPeriodOn"), ms("NSTextInsertionPointBlinkPeriodOff"));
    Feel { calm, blink: Some((on.unwrap_or(0.5), off.unwrap_or(0.5))), dark: None }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn read() -> Feel {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCaretBlinkTime, SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut moving: i32 = 1;
    // SAFETY: Der Zeiger gilt für die Dauer des Aufrufs, die Abfrage schreibt genau einen BOOL (i32)
    let asked = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut moving).cast(), 0) } != 0;
    // SAFETY: Abfrage ohne Parameter
    let ms = unsafe { GetCaretBlinkTime() };
    // u32::MAX = blinkt nicht, 0 = nicht zu erfahren
    let blink = match ms {
        u32::MAX => None,
        0 => NORMAL.blink,
        ms => Some((ms as f32 / 1000.0, ms as f32 / 1000.0)),
    };
    Feel { calm: asked && moving == 0, blink, dark: None }
}

#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
fn read() -> Feel {
    Feel { dark: dark(), ..motion_and_caret() }
}

/// Fragt zuerst die Schnittstelle, die alle Desktops gemeinsam haben, dann die Einstellungen von GNOME
/// und seinen Verwandten.
#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
fn dark() -> Option<bool> {
    let ask = |program: &str, args: &[&str]| {
        let out = std::process::Command::new(program).args(args).stderr(std::process::Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let portal = ["call", "--session", "--timeout", "2", "--dest", "org.freedesktop.portal.Desktop", "--object-path", "/org/freedesktop/portal/desktop", "--method", "org.freedesktop.portal.Settings.Read", "org.freedesktop.appearance", "color-scheme"];
    if let Some(dark) = ask("gdbus", &portal).and_then(|t| from_portal(&t)) {
        return Some(dark);
    }
    if super::accent::kde() {
        return super::accent::kdeglobals().and_then(|t| kde_dark(&t));
    }
    let look = |key| ask("gsettings", &["get", "org.gnome.desktop.interface", key]).unwrap_or_default();
    from_names(&look("color-scheme"), &look("gtk-theme"))
}

/// Antwort `(<<uint32 1>>,)`: 1 dunkel, 2 hell, 0 = keine Angabe
#[cfg(any(test, all(unix, not(target_os = "macos"), not(target_arch = "wasm32"))))]
fn from_portal(answer: &str) -> Option<bool> {
    let n = answer.split_once("uint32 ")?.1;
    match n.split(|c: char| !c.is_ascii_digit()).next()? {
        "1" => Some(true),
        "2" => Some(false),
        _ => None,
    }
}

/// Farbe der Fenster aus `kdeglobals`: dunkel, wenn sie dunkler als mittleres Grau ist
#[cfg(any(test, all(unix, not(target_os = "macos"), not(target_arch = "wasm32"))))]
fn kde_dark(text: &str) -> Option<bool> {
    let part = text.split("[Colors:Window]").nth(1)?;
    let line = part.lines().skip(1).take_while(|l| !l.starts_with('[')).find_map(|l| l.strip_prefix("BackgroundNormal="))?;
    let rgb: Vec<u32> = line.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    (rgb.len() >= 3).then(|| rgb[..3].iter().sum::<u32>() < 3 * 128)
}

/// Einstellung von GNOME; ältere Desktops kennen nur den Namen des Themas („Adwaita-dark“).
#[cfg(any(test, all(unix, not(target_os = "macos"), not(target_arch = "wasm32"))))]
fn from_names(scheme: &str, theme: &str) -> Option<bool> {
    let name = theme.trim().trim_matches('\'').to_ascii_lowercase();
    match scheme.trim().trim_matches('\'') {
        "prefer-dark" => Some(true),
        "prefer-light" => Some(false),
        _ if name.is_empty() => None,
        _ => Some(name.ends_with("-dark") || name.contains("-dark-")),
    }
}

#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
fn motion_and_caret() -> Feel {
    if super::accent::kde() {
        return super::accent::kdeglobals().map_or(NORMAL, |t| from_kde(&t));
    }
    let get = |schema: &str, key: &str| {
        let out = std::process::Command::new("gsettings").args(["get", schema, key]).stderr(std::process::Stdio::null()).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().trim_matches('\'').to_string())
    };
    const LOOK: &str = "org.gnome.desktop.interface";
    from_gnome([get(LOOK, "enable-animations"), get("org.gnome.desktop.a11y.interface", "reduced-motion"), get(LOOK, "cursor-blink"), get(LOOK, "cursor-blink-time")])
}

/// Animationen, reduzierte Bewegungen, Blinken an, Dauer eines ganzen Blinkens in Millisekunden
#[cfg(any(test, all(unix, not(target_os = "macos"), not(target_arch = "wasm32"))))]
fn from_gnome([moving, reduced, blink, ms]: [Option<String>; 4]) -> Feel {
    let calm = moving.as_deref() == Some("false") || reduced.as_deref() == Some("reduce");
    let half = ms.and_then(|t| t.parse::<f32>().ok()).filter(|t| *t > 0.0).map_or(0.5, |t| t / 2000.0);
    Feel { calm, blink: (blink.as_deref() != Some("false")).then_some((half, half)), dark: None }
}

/// Einträge aus `kdeglobals`: Faktor 0 schaltet Animationen ab, Rate 0 das Blinken.
#[cfg(any(test, all(unix, not(target_os = "macos"), not(target_arch = "wasm32"))))]
fn from_kde(text: &str) -> Feel {
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')?.trim().parse::<f32>().ok());
    let calm = get("AnimationDurationFactor") == Some(0.0);
    let half = get("CursorBlinkRate").map_or(0.5, |ms| ms / 2000.0);
    Feel { calm, blink: (half > 0.0).then_some((half, half)), dark: None }
}

#[cfg(target_arch = "wasm32")]
fn read() -> Feel {
    NORMAL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktops_are_understood() {
        let gnome = |v: [&str; 4]| checked(from_gnome(v.map(|t| (!t.is_empty()).then(|| t.to_string()))));
        assert_eq!(gnome(["", "", "", ""]), NORMAL);
        assert_eq!(gnome(["true", "no-preference", "true", "1200"]), Feel { calm: false, blink: Some((0.6, 0.6)), dark: None });
        assert_eq!(gnome(["true", "no-preference", "false", "1200"]), Feel { calm: false, blink: None, dark: None });
        // reduzierte Bewegungen: auch die Schreibmarke steht still
        assert_eq!(gnome(["false", "", "true", "1200"]), Feel { calm: true, blink: None, dark: None });
        assert_eq!(gnome(["true", "reduce", "true", "1200"]), Feel { calm: true, blink: None, dark: None });
        assert_eq!(checked(from_kde("[General]\nColorScheme=Breeze\n")), NORMAL);
        assert_eq!(checked(from_kde("[KDE]\nAnimationDurationFactor=0\nCursorBlinkRate=1000\n")), Feel { calm: true, blink: None, dark: None });
        assert_eq!(checked(from_kde("CursorBlinkRate=0\nAnimationDurationFactor=0.5\n")), Feel { calm: false, blink: None, dark: None });
        assert_eq!(checked(Feel { calm: false, blink: Some((f32::NAN, 0.5)), dark: None }).blink, None);
        assert_eq!(checked(Feel { calm: false, blink: Some((0.5, 0.0)), dark: None }).blink, None);
    }

    #[test]
    fn dark_desktops_are_understood() {
        assert_eq!(from_portal("(<<uint32 1>>,)\n"), Some(true));
        assert_eq!(from_portal("(<<uint32 2>>,)"), Some(false));
        assert_eq!((from_portal("(<<uint32 0>>,)"), from_portal("")), (None, None));
        let kde = |c: &str| kde_dark(&format!("[Colors:View]\nBackgroundNormal=1,2,3\n[Colors:Window]\nBackgroundAlternate=9,9,9\nBackgroundNormal={c}\n[KDE]\n"));
        assert_eq!((kde("32,35,38"), kde("239,240,241"), kde("x")), (Some(true), Some(false), None));
        assert_eq!(kde_dark("[Colors:Window]\n[KDE]\nBackgroundNormal=1,2,3"), None);
        assert_eq!(from_names("'prefer-dark'\n", "'Adwaita'"), Some(true));
        assert_eq!(from_names("'default'", "'Yaru-dark'"), Some(true));
        assert_eq!(from_names("'default'", "'Adwaita'"), Some(false));
        assert_eq!(from_names("", ""), None);
    }

    #[test]
    fn a_dark_desktop_makes_the_app_dark() {
        let mut p = crate::app::buttons::Probe::new(0);
        p.app.ui_mode = crate::app::UiMode::System;
        p.frames(vec![], 2);
        assert!(!p.app.ui_dark());
        TOLD.set(Feel { dark: Some(true), ..NORMAL });
        p.frames(vec![], 2);
        assert!(p.app.ui_dark() && p.ctx.global_style().visuals.dark_mode);
        TOLD.set(NORMAL);
    }

    #[test]
    fn the_app_follows_the_system() {
        let mut p = crate::app::buttons::Probe::new(0);
        p.app.animations = true;
        p.frames(vec![], 3);
        let cursor = |p: &crate::app::buttons::Probe| p.ctx.global_style().visuals.text_cursor;
        assert!(crate::app::motion::on() && cursor(&p).blink);
        TOLD.set(Feel { calm: false, blink: Some((0.8, 0.8)), dark: None });
        p.frames(vec![], 2);
        assert_eq!((cursor(&p).on_duration, cursor(&p).off_duration), (0.8, 0.8));
        TOLD.set(Feel { calm: true, blink: None, dark: None });
        p.frames(vec![], 2);
        assert!(!crate::app::motion::on() && !cursor(&p).blink && p.ctx.global_style().animation_time == 0.0);
        assert!(p.app.animations, "die eigene Einstellung bleibt");
        TOLD.set(NORMAL);
        p.app.style_dirty = true;
        p.frames(vec![], 3);
        assert!(crate::app::motion::on() && cursor(&p).blink && p.ctx.global_style().animation_time > 0.0);
        crate::app::motion::set(false);
    }
}

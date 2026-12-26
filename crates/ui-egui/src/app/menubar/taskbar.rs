//! Zuletzt geöffnete Mindmaps beim Rechtsklick auf das Symbol in der Taskleiste von Windows (Sprungliste),
//! wie bei Word. Ein Eintrag startet Mindfrei mit der Datei, und das laufende Programm übernimmt sie
//! (one_program.rs). Die Liste behält Windows auch, wenn Mindfrei nicht läuft.

use std::sync::{Mutex, MutexGuard, PoisonError};
use windows::core::{Interface as _, Result, HSTRING, PCWSTR};
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW, ShellLink};

/// Liste, wie sie zuletzt bestellt wurde
static SHOWN: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// Bestellung, die der nächste Thread schreibt
static WANTED: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// Einträge, die jemand in der Taskleiste aus der Liste genommen hat
static REMOVED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Es schreibt immer nur einer.
static WRITING: Mutex<()> = Mutex::new(());

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Was in der Taskleiste entfernt wurde, soll auch Mindfrei vergessen.
pub(super) fn removed() -> Vec<String> {
    std::mem::take(&mut *lock(&REMOVED))
}

/// Sprungliste an die Liste angleichen; tut nichts, solange sie gleich bleibt.
pub(super) fn sync(files: &[String]) {
    // die portable Fassung hinterlässt auf fremden Rechnern nichts
    if cfg!(test) || mindfrei_core::portable::data_dir().is_some() || lock(&SHOWN).as_deref() == Some(files) {
        return;
    }
    *lock(&SHOWN) = Some(files.to_vec());
    *lock(&WANTED) = Some(files.to_vec());
    // die Shell braucht dafür manchmal länger als ein Bild
    std::thread::spawn(|| {
        let _one = lock(&WRITING);
        let Some(files) = lock(&WANTED).take() else { return };
        match write(None, &files) {
            Ok(gone) => lock(&REMOVED).extend(gone),
            Err(e) => log::warn!("Sprungliste: {e}"),
        }
    });
}

/// Schreibt die Liste und nennt, was seit dem letzten Mal in der Taskleiste daraus entfernt wurde. `app`: eigene
/// Kennung statt der des Programms.
#[allow(unsafe_code)]
fn write(app: Option<&str>, files: &[String]) -> Result<Vec<String>> {
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: gehört zu dem gelungenen CoInitializeEx in diesem Thread
            unsafe { CoUninitialize() }
        }
    }
    // SAFETY: eigener Thread ohne COM
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
    let _com = Com;
    let app = app.map(HSTRING::from);
    // SAFETY: Alle Objekte bleiben in diesem Thread, und die Texte leben länger als die Aufrufe
    unsafe {
        let list: ICustomDestinationList = CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        if let Some(app) = &app {
            list.SetAppID(app)?;
        }
        let mut slots = 0;
        let gone: IObjectArray = list.BeginList(&mut slots)?;
        let gone: Vec<String> = (0..gone.GetCount()?).filter_map(|i| target(&gone.GetAt::<IShellLinkW>(i).ok()?)).collect();
        // Entferntes noch einmal anzubieten, lehnt Windows ab
        let files: Vec<String> = files.iter().filter(|f| !gone.contains(f)).take(slots.max(10) as usize).cloned().collect();
        if files.is_empty() {
            list.AbortList()?;
            match &app {
                Some(app) => list.DeleteList(app)?,
                None => list.DeleteList(PCWSTR::null())?,
            }
            return Ok(gone);
        }
        let entries: IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (file, name) in files.iter().zip(crate::app::recent::labels(&files)) {
            entries.AddObject(&link(file, &name)?)?;
        }
        list.AppendCategory(&HSTRING::from(crate::i18n::tr("Zuletzt geöffnete Mindmaps")), &entries.cast::<IObjectArray>()?)?;
        list.CommitList()?;
        Ok(gone)
    }
}

/// Verknüpfung, die Mindfrei mit der Datei startet
#[allow(unsafe_code)]
fn link(file: &str, name: &str) -> Result<IShellLinkW> {
    let program = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
    let program = HSTRING::from(program.as_path());
    // SAFETY: wie in `write`
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&program)?;
        link.SetArguments(&HSTRING::from(format!("\"{file}\"")))?;
        link.SetIconLocation(&program, 0)?;
        link.SetDescription(&HSTRING::from(file))?;
        let store: IPropertyStore = link.cast()?;
        store.SetValue(&PKEY_Title, &PROPVARIANT::from(name))?;
        store.Commit()?;
        Ok(link)
    }
}

/// Datei einer Verknüpfung aus [`link`]
#[allow(unsafe_code)]
fn target(link: &IShellLinkW) -> Option<String> {
    let mut text = [0u16; 2048];
    // SAFETY: Der Puffer nennt seine Länge selbst
    unsafe { link.GetArguments(&mut text) }.ok()?;
    let end = text.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&text[..end]).trim_matches('"').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Schreibt eine echte Sprungliste unter eigener Kennung und räumt sie wieder ab.
    #[test]
    fn windows_takes_the_list() {
        let files = [r"C:\Pläne & Mehr\Plan.mm".to_string(), r"D:\Plan.mm".to_string()];
        let on_own_thread = |files: Vec<String>| std::thread::spawn(move || write(Some("PJLabs.Mindfrei.Test"), &files)).join().unwrap();
        assert_eq!(on_own_thread(files.to_vec()).unwrap(), Vec::<String>::new());
        assert_eq!(on_own_thread(Vec::new()).unwrap(), Vec::<String>::new());
    }

    #[test]
    #[allow(unsafe_code)]
    fn an_entry_knows_its_file() {
        std::thread::spawn(|| {
            // SAFETY: eigener Thread ohne COM, er endet gleich danach
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.unwrap();
            let file = r"C:\Pläne & Mehr\Plan.mm";
            assert_eq!(target(&link(file, "Plan.mm").unwrap()).as_deref(), Some(file));
        })
        .join()
        .unwrap();
    }
}

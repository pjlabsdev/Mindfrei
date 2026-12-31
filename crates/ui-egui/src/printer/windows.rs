//! Windows: die Druckwarteschlange über `winprint`.

use super::sheets::Media;
use super::*;
use std::sync::{Mutex, MutexGuard, PoisonError};
use winprint::printer::{FilePrinter as _, PrintOutcome, PrinterDevice, WinPdfPrinter};
use winprint::ticket::{Copies, FeatureOptionPackWithPredefined as _, PredefinedCollation, PredefinedDuplexType, PredefinedPageOrientation, PredefinedPageOutputColor, PrintCapabilities, PrintTicketBuilder};

/// Verlangt ein Treiber mehr, bekommt er bei umgewandelten Seiten nur die ersten: 300 dpi gelten
/// nur für das, was gerastert wird, Linien und Schrift bleiben Vektoren.
const RASTER_DPI: u32 = 300;
/// Papiermaße der Treiber weichen um Bruchteile eines Millimeters ab.
const TOLERANCE_MICRON: i64 = 1500;

/// Der Dienst für Druckeinstellungen verträgt keine zwei Threads zugleich.
static TICKETS: Mutex<()> = Mutex::new(());

fn tickets() -> MutexGuard<'static, ()> {
    TICKETS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Eigener Thread: COM soll nicht die Einstellungen des aufrufenden Threads übernehmen.
fn apart<T: Send>(f: impl FnOnce() -> Result<T, String> + Send) -> Result<T, String> {
    std::thread::scope(|s| s.spawn(f).join().unwrap_or_else(|_| Err("Das Drucksystem antwortet nicht.".into())))
}

fn chain(e: impl std::error::Error) -> String {
    let mut out = e.to_string();
    let mut next = e.source();
    while let Some(e) = next {
        out.push_str(&format!(": {e}"));
        next = e.source();
    }
    out
}

pub fn printers() -> Result<Vec<Printer>, String> {
    apart(|| {
        let default = PrinterDevice::user_default().ok().flatten().map(|d| d.os_name().to_owned());
        let all = PrinterDevice::all().map_err(chain)?;
        Ok(all
            .iter()
            .map(|d| Printer { name: d.os_name().to_string_lossy().into_owned(), label: d.name().to_string(), default: default.as_deref() == Some(d.os_name()), ready: None })
            .collect())
    })
}

pub fn submit(pdf: &[u8], job: &Job, media: &Media) -> Result<(), String> {
    // Windows liest das PDF aus einer Datei; ihr Name erscheint in der Warteschlange. Mit dem
    // Programmnamen davor kann er keiner der reservierten sein (CON, PRN …)
    let dir = std::env::temp_dir().join(format!("mindfrei-druck-{}-{}", std::process::id(), stamp()));
    std::fs::create_dir_all(&dir).map_err(|e| mindfrei_core::disk::failed(&dir, &e))?;
    let name: String = job.title.chars().map(|c| if "<>:\"/\\|?*.".contains(c) { '_' } else { c }).collect();
    let path = dir.join(format!("Mindfrei - {name}.pdf"));
    let sent = std::fs::write(&path, pdf).map_err(|e| mindfrei_core::disk::failed(&path, &e)).and_then(|()| apart(|| send(&path, job, media)));
    let _ = std::fs::remove_dir_all(&dir);
    sent
}

fn stamp() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

fn send(path: &std::path::Path, job: &Job, media: &Media) -> Result<(), String> {
    let device = PrinterDevice::by_os_name(&job.printer).map_err(chain)?;
    let ticket = {
        let _guard = tickets();
        let can = PrintCapabilities::fetch(&device).map_err(chain)?;
        let mut b = PrintTicketBuilder::new(&device).map_err(chain)?;
        let near = |micron: u32, mm: f32| (i64::from(micron) - (mm * 1000.0) as i64).abs() <= TOLERANCE_MICRON;
        let fits = |a: u32, b: u32| near(a, media.w_mm) && near(b, media.h_mm);
        let paper = can.page_media_sizes().find(|m| {
            let s = m.size();
            fits(s.width_in_micron(), s.height_in_micron()) || fits(s.height_in_micron(), s.width_in_micron())
        });
        b.merge(paper.ok_or("Dieses Papier bietet der Drucker nicht an. Bitte unter „Papier im Drucker“ ein anderes wählen.")?).map_err(chain)?;
        // die Seiten liegen schon hochkant, auch wenn der Drucker sonst auf Querformat steht
        if let Some(o) = can.page_orientations().find(|o| o.as_predefined_name() == Some(PredefinedPageOrientation::Portrait)) {
            b.merge(o).map_err(chain)?;
        }
        let sides = match job.sides {
            Sides::One => PredefinedDuplexType::OneSided,
            Sides::LongEdge => PredefinedDuplexType::TwoSidedLongEdge,
            Sides::ShortEdge => PredefinedDuplexType::TwoSidedShortEdge,
        };
        match can.duplexes().find(|d| d.as_predefined_name() == Some(sides)) {
            Some(d) => b.merge(d).map_err(chain)?,
            None if job.sides == Sides::One => {}
            None => return Err("Dieser Drucker kann nicht beidseitig drucken.".into()),
        }
        if job.grey {
            let grey = |c: PredefinedPageOutputColor| can.page_output_colors().find(|x| x.as_predefined_name() == Some(c));
            // ohne diese Wahl druckt das Gerät ohnehin nur auf eine Art
            if let Some(c) = grey(PredefinedPageOutputColor::Grayscale).or_else(|| grey(PredefinedPageOutputColor::Monochrome)) {
                b.merge(c).map_err(chain)?;
            }
        }
        if job.copies > 1 {
            let want = if job.collate { PredefinedCollation::Collated } else { PredefinedCollation::Uncollated };
            if let Some(c) = can.collations().find(|c| c.as_predefined_name() == Some(want)) {
                b.merge(c).map_err(chain)?;
            }
            if can.max_copies().is_some_and(|m| job.copies > m.0) {
                return Err("So viele Kopien nimmt der Drucker nicht auf einmal.".into());
            }
            b.merge(Copies(job.copies)).map_err(chain)?;
        }
        b.build().map_err(chain)?
    };
    let mut printer = WinPdfPrinter::new(device);
    printer.override_render_dpi(RASTER_DPI, RASTER_DPI);
    match printer.print(path, ticket).map_err(chain)? {
        PrintOutcome::Completed => Ok(()),
        PrintOutcome::Canceled => Err("Der Auftrag wurde abgebrochen.".into()),
    }
}

/// Das Fenster „Druckeinstellungen“ des Treibers, wie „Druckereigenschaften“ in Word.
pub fn properties(printer: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    if printer.contains('"') {
        return Err("Dieser Drucker hat keine eigenen Einstellungen.".into());
    }
    // printui liest den Namen nur in dieser Schreibweise
    std::process::Command::new("rundll32").raw_arg(format!("printui.dll,PrintUIEntry /e /n \"{printer}\"")).spawn().map(|_| ()).map_err(|e| e.to_string())
}

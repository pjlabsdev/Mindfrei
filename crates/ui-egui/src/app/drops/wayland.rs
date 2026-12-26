//! Dateien ins Fenster ziehen unter Wayland. Das Fenstersystem von egui kennt das dort noch nicht, also
//! hört Mindfrei auf derselben Verbindung selbst zu, in einem eigenen Thread und mit eigener Warteschlange,
//! so wie es die Zwischenablage auch macht.

use crate::app::windows;
use egui::{pos2, Pos2};
use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use std::io::{PipeReader, PipeWriter, Read};
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use wayland_client::backend::Backend;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::wl_data_device::{self, WlDataDevice};
use wayland_client::protocol::wl_data_device_manager::{DndAction, WlDataDeviceManager};
use wayland_client::protocol::wl_data_offer::{self, WlDataOffer};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{delegate_noop, event_created_child, Connection, Dispatch, Proxy, QueueHandle};

const FILES: &str = "text/uri-list";
/// So lange darf das andere Programm brauchen, um die Namen zu schicken.
const PATIENCE: Duration = Duration::from_secs(3);
/// Mehr schickt niemand; schützt vor einem Programm, das nicht aufhört.
const LONGEST: u64 = 4 << 20;
/// Meldet sich so lange kein Fenster als Ziel, nimmt das vorderste die Dateien.
const CLAIM: Duration = Duration::from_millis(600);

struct Landed {
    files: Vec<PathBuf>,
    /// im Fenster, ohne den Zoom der Oberfläche
    at: Pos2,
    when: Instant,
}

/// Losgelassen, aber noch von keinem Fenster abgeholt.
static LANDED: Mutex<Option<Landed>> = Mutex::new(None);
/// Schließt die Leitung, endet der Thread.
static RUNNING: Mutex<Option<(PipeWriter, std::thread::JoinHandle<()>)>> = Mutex::new(None);

/// Beim Start: zuhören, falls das Fenster unter Wayland läuft.
#[allow(unsafe_code)]
pub(in crate::app) fn listen(cc: &eframe::CreationContext<'_>) {
    let Ok(RawDisplayHandle::Wayland(h)) = cc.display_handle().map(|h| h.as_raw()) else { return };
    // SAFETY: Die Anzeige gehört eframe und lebt, bis `stop` in `on_exit` den Thread beendet hat.
    let backend = unsafe { Backend::from_foreign_display(h.display.as_ptr().cast()) };
    let ctx = cc.egui_ctx.clone();
    let Ok((stop, stopped)) = std::io::pipe().map(|(r, w)| (w, r)) else { return };
    let run = move || {
        if let Err(e) = follow(&Connection::from_backend(backend), &stopped, &ctx) {
            log::warn!("Dateien ins Fenster ziehen geht nicht: {e}");
        }
    };
    match std::thread::Builder::new().name("Ablegen".into()).spawn(run) {
        Ok(thread) => *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = Some((stop, thread)),
        Err(e) => log::warn!("Dateien ins Fenster ziehen geht nicht: {e}"),
    }
}

/// Vor dem Ende des Programms, solange es die Verbindung noch gibt.
pub(in crate::app) fn stop() {
    let running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some((stop, thread)) = running {
        drop(stop);
        let _ = thread.join();
    }
}

/// Dateien, die in dem Fenster losgelassen wurden, das gerade gezeichnet wird. Wayland nennt nur die
/// Fläche; welches Fenster das ist, zeigt der Zeiger, der dort gleich danach wieder erscheint.
pub(super) fn take(ctx: &egui::Context) -> Option<(Vec<PathBuf>, Pos2)> {
    let mut landed = LANDED.lock().unwrap_or_else(PoisonError::into_inner);
    let late = landed.as_ref()?.when.elapsed() > CLAIM;
    let here = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_))));
    if here || windows::only_one() || late && windows::front() == ctx.viewport_id() {
        return landed.take().map(|l| (l.files, l.at / ctx.zoom_factor()));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
    None
}

fn follow(conn: &Connection, stopped: &PipeReader, ctx: &egui::Context) -> Result<(), Box<dyn std::error::Error>> {
    let (globals, mut queue) = registry_queue_init::<Listener>(conn)?;
    let q = queue.handle();
    let manager: WlDataDeviceManager = globals.bind(&q, 1..=3, ())?;
    let seats: Vec<(u32, u32)> = globals.contents().with_list(|l| l.iter().filter(|g| g.interface == WlSeat::interface().name).map(|g| (g.name, g.version)).collect());
    for (name, version) in seats {
        let seat: WlSeat = globals.registry().bind(name, version.min(1), &q, ());
        manager.get_data_device(&seat, &q, ());
    }
    let mut s = Listener { conn: conn.clone(), ctx: ctx.clone(), offers: Vec::new(), drag: None };
    loop {
        queue.dispatch_pending(&mut s)?;
        conn.flush()?;
        let Some(guard) = conn.prepare_read() else { continue };
        let fd = guard.connection_fd();
        let mut fds = [PollFd::new(&fd, PollFlags::IN), PollFd::new(stopped, PollFlags::IN)];
        match poll(&mut fds, None) {
            Err(rustix::io::Errno::INTR) => continue,
            r => r?,
        };
        if !fds[1].revents().is_empty() {
            return Ok(());
        }
        guard.read()?;
    }
}

/// Angebot eines anderen Programms, gezogen oder in der Zwischenablage.
struct Offer {
    offer: WlDataOffer,
    files: bool,
    /// Beide Seiten sind sich einig, dass kopiert wird
    agreed: bool,
}

struct Listener {
    conn: Connection,
    ctx: egui::Context,
    offers: Vec<Offer>,
    /// was gerade über einem Fenster schwebt, und wo
    drag: Option<(WlDataOffer, Pos2)>,
}

impl Listener {
    fn forget(&mut self, keep: impl Fn(&WlDataOffer) -> bool) {
        self.offers.retain(|o| {
            let kept = keep(&o.offer);
            if !kept {
                o.offer.destroy();
            }
            kept
        });
    }

    fn dropped(&mut self) {
        let Some((offer, at)) = self.drag.take() else { return };
        let Some(o) = self.offers.iter().find(|o| o.offer == offer && o.files) else { return self.forget(|x| *x != offer) };
        let files = self.receive(&offer).map(|t| mindfrei_core::links::uri_list(&t));
        // ohne Einigung wäre das Ende ein Verstoß gegen das Protokoll
        if o.agreed && offer.version() >= 3 {
            offer.finish();
        }
        self.forget(|x| *x != offer);
        match files {
            Ok(files) if !files.is_empty() => {
                *LANDED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Landed { files, at, when: Instant::now() });
                windows::wake_all(&self.ctx);
            }
            Ok(_) => {}
            Err(e) => log::warn!("Gezogene Dateien: {e}"),
        }
    }

    /// Liste der Dateien; das andere Programm schreibt sie in eine Leitung.
    fn receive(&self, offer: &WlDataOffer) -> std::io::Result<String> {
        let (mut from, to) = std::io::pipe()?;
        offer.receive(FILES.into(), to.as_fd());
        self.conn.flush().map_err(std::io::Error::other)?;
        drop(to);
        let until = Instant::now() + PATIENCE;
        let mut text = Vec::new();
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let wait = Timespec { tv_sec: left.as_secs() as i64, tv_nsec: left.subsec_nanos().into() };
            let ready = match poll(&mut [PollFd::new(&from, PollFlags::IN)], Some(&wait)) {
                Err(rustix::io::Errno::INTR) => continue,
                r => r?,
            };
            if ready == 0 {
                return Err(std::io::ErrorKind::TimedOut.into());
            }
            let mut part = [0; 4096];
            match from.read(&mut part)? {
                0 => return Ok(String::from_utf8_lossy(&text).into_owned()),
                n => text.extend_from_slice(&part[..n]),
            }
            if text.len() as u64 > LONGEST {
                return Err(std::io::ErrorKind::FileTooLarge.into());
            }
        }
    }
}

impl Dispatch<WlDataDevice, ()> for Listener {
    fn event(s: &mut Self, _: &WlDataDevice, e: wl_data_device::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wl_data_device::Event::DataOffer { id } => s.offers.push(Offer { offer: id, files: false, agreed: false }),
            wl_data_device::Event::Enter { serial, x, y, id: Some(offer), .. } => {
                let files = s.offers.iter().any(|o| o.offer == offer && o.files);
                offer.accept(serial, files.then(|| FILES.to_string()));
                if offer.version() >= 3 {
                    let copy = if files { DndAction::Copy } else { DndAction::None };
                    offer.set_actions(copy, copy);
                }
                s.drag = Some((offer, pos2(x as f32, y as f32)));
            }
            wl_data_device::Event::Motion { x, y, .. } => {
                if let Some(d) = &mut s.drag {
                    d.1 = pos2(x as f32, y as f32);
                }
            }
            wl_data_device::Event::Leave => {
                if let Some((offer, _)) = s.drag.take() {
                    s.forget(|o| *o != offer);
                }
            }
            wl_data_device::Event::Drop => s.dropped(),
            // um die Zwischenablage kümmert sich egui
            wl_data_device::Event::Selection { .. } => {
                let drag = s.drag.as_ref().map(|d| d.0.clone());
                s.forget(|o| Some(o) == drag.as_ref());
            }
            _ => {}
        }
    }

    event_created_child!(Listener, WlDataDevice, [wl_data_device::EVT_DATA_OFFER_OPCODE => (WlDataOffer, ())]);
}

impl Dispatch<WlDataOffer, ()> for Listener {
    fn event(s: &mut Self, offer: &WlDataOffer, e: wl_data_offer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let Some(o) = s.offers.iter_mut().find(|o| o.offer == *offer) else { return };
        match e {
            wl_data_offer::Event::Offer { mime_type } => o.files |= mime_type == FILES,
            wl_data_offer::Event::Action { dnd_action } => o.agreed = dnd_action.into_result().is_ok_and(|a| a != DndAction::None),
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Listener {
    fn event(_: &mut Self, _: &WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(Listener: ignore WlSeat);
delegate_noop!(Listener: ignore WlDataDeviceManager);

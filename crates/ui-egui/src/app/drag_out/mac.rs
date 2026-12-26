//! Ziehen einer Datei aus dem Fenster in ein anderes Programm (`NSDraggingSource`). Angeboten wird
//! nur das Kopieren und nur anderen Programmen. Aufbau nach craft-libs (siehe ATTRIBUTION.md).

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSEvent, NSEventType, NSImage};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPoint, NSProcessInfo, NSRect, NSSize, NSString, NSURL};
use std::cell::RefCell;
use std::path::Path;

/// längste Seite des Bilds am Zeiger
const SIZE: f64 = 180.0;
const FAILED: &str = "Das System hat das Ziehen nicht angenommen";

fn operations(context: NSDraggingContext) -> NSDragOperation {
    if context == NSDraggingContext::OutsideApplication {
        NSDragOperation::Copy
    } else {
        NSDragOperation::None
    }
}

define_class!(
    // SAFETY: NSObject stellt keine Bedingungen an Unterklassen, und die Klasse hat kein `Drop`
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MindfreiDragSource"]
    struct Source;

    // SAFETY: NSObjectProtocol verlangt nichts weiter
    unsafe impl NSObjectProtocol for Source {}

    // SAFETY: Die Methoden haben die Form des Protokolls
    unsafe impl NSDraggingSource for Source {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operations(&self, _session: &NSDraggingSession, context: NSDraggingContext) -> NSDragOperation {
            operations(context)
        }

        // Zusatztasten verlangen sonst Verschieben oder Verknüpfen, und das Ablegen scheitert
        #[unsafe(method(ignoreModifierKeysForDraggingSession:))]
        fn ignore_modifiers(&self, _session: &NSDraggingSession) -> bool {
            true
        }

        #[unsafe(method(draggingSession:endedAtPoint:operation:))]
        fn ended(&self, _session: &NSDraggingSession, _at: NSPoint, _operation: NSDragOperation) {
            if let Some(source) = ACTIVE.with(RefCell::take) {
                // AppKit ruft dieses Objekt gerade auf: erst danach freigeben
                let _ = Retained::autorelease_ptr(source);
            }
        }
    }
);

thread_local! {
    /// Quelle des laufenden Ziehens; sie muss bis zum Ende leben
    static ACTIVE: RefCell<Option<Retained<Source>>> = const { RefCell::new(None) };
}

/// Startet das Ziehen im vorderen Fenster; die Maustaste muss gedrückt sein.
pub(super) fn begin(file: &Path) -> Result<(), &'static str> {
    let mtm = MainThreadMarker::new().ok_or(FAILED)?;
    if ACTIVE.with(|a| a.borrow().is_some()) || NSEvent::pressedMouseButtons() & 1 == 0 {
        return Err(FAILED);
    }
    let window = NSApplication::sharedApplication(mtm).keyWindow().ok_or(FAILED)?;
    let view = window.contentView().ok_or(FAILED)?;
    let at = window.mouseLocationOutsideOfEventStream();
    let local = view.convertPoint_fromView(at, None);
    let path = NSString::from_str(&file.to_string_lossy());
    let url = NSURL::fileURLWithPath(&path);
    let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), ProtocolObject::from_ref(&*url));
    let image = NSImage::initWithContentsOfFile(NSImage::alloc(), &path).ok_or(FAILED)?;
    let full = image.size();
    let f = (SIZE / full.width.max(full.height).max(1.0)).min(1.0);
    let size = NSSize::new((full.width * f).max(1.0), (full.height * f).max(1.0));
    let frame = NSRect::new(NSPoint::new(local.x - size.width / 2.0, local.y - size.height / 2.0), size);
    let contents: &AnyObject = &image;
    // SAFETY: Ein `NSImage` ist als Inhalt erlaubt
    unsafe { item.setDraggingFrame_contents(frame, Some(contents)) };
    // das letzte Ereignis der App kann inzwischen ein anderes sein: ein eigenes für das Ziehen
    let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
        NSEventType::LeftMouseDragged,
        at,
        NSEvent::modifierFlags_class(),
        NSProcessInfo::processInfo().systemUptime(),
        window.windowNumber(),
        None,
        0,
        1,
        1.0,
    )
    .ok_or(FAILED)?;
    // SAFETY: der einfache Initialisierer von NSObject, einmal auf das neue Objekt
    let source: Retained<Source> = unsafe { msg_send![Source::alloc(mtm), init] };
    ACTIVE.with(|a| a.replace(Some(source.clone())));
    let session = view.beginDraggingSessionWithItems_event_source(&NSArray::from_retained_slice(&[item]), &event, ProtocolObject::from_ref(&*source));
    session.setAnimatesToStartingPositionsOnCancelOrFail(false);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_other_apps_get_a_copy() {
        assert_eq!(operations(NSDraggingContext::OutsideApplication), NSDragOperation::Copy);
        assert_eq!(operations(NSDraggingContext::WithinApplication), NSDragOperation::None);
        // Tests laufen nie auf dem Hauptthread: abgelehnt statt abgestürzt
        assert_eq!(begin(Path::new("/tmp/x.png")), Err(FAILED));
    }
}

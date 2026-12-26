//! Pipette auf dem Mac: die Lupe von macOS. Sie braucht keine Freigabe für Bildschirmaufnahmen.

use super::Answer;
use block2::RcBlock;
use objc2_app_kit::{NSColor, NSColorSampler, NSColorSpace};

pub(super) fn open(answer: Answer) {
    let sampler = NSColorSampler::new();
    let keep = sampler.clone();
    let done = RcBlock::new(move |color: *mut NSColor| {
        // die Lupe lebt, bis sie geantwortet hat
        let _ = &keep;
        // SAFETY: AppKit übergibt eine gültige Farbe oder null (abgebrochen)
        let color = unsafe { color.as_ref() };
        answer.send(Ok(color.and_then(rgb)));
    });
    // SAFETY: Der Block hat die verlangte Form und wird von AppKit festgehalten
    unsafe { sampler.showSamplerWithSelectionHandler(&done) };
}

fn rgb(c: &NSColor) -> Option<[u8; 3]> {
    let c = c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    Some([c.redComponent(), c.greenComponent(), c.blueComponent()].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
}

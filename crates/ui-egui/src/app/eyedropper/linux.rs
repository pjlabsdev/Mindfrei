//! Pipette unter Linux: das Portal der Arbeitsumgebung (GNOME, KDE und andere), unter Wayland und X11.

use super::Picked;
use std::collections::HashMap;
use std::pin::Pin;
use zbus::export::futures_core::Stream;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy, Variant};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const MISSING: &str = "Die Pipette braucht das Desktop-Portal (xdg-desktop-portal), das hier keine Farbe wählen kann";

pub(super) fn pick() -> Picked {
    zbus::block_on(ask()).map_err(|e| {
        log::warn!("Pipette: {e}");
        MISSING.to_string()
    })
}

async fn ask() -> zbus::Result<Option<[u8; 3]>> {
    let bus = Connection::session().await?;
    let name = bus.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    // vor dem Aufruf zuhören, sonst kann die Antwort schneller sein
    let request = Proxy::new(&bus, PORTAL, format!("/org/freedesktop/portal/desktop/request/{name}/mindfrei"), "org.freedesktop.portal.Request").await?;
    let mut answers = request.receive_signal("Response").await?;
    let shot = Proxy::new(&bus, PORTAL, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Screenshot").await?;
    let options = HashMap::from([("handle_token", Variant::from("mindfrei"))]);
    let _: OwnedObjectPath = shot.call("PickColor", &("", options)).await?;
    let Some(answer) = std::future::poll_fn(|cx| Pin::new(&mut answers).poll_next(cx)).await else { return Ok(None) };
    let (code, found): (u32, HashMap<String, OwnedVariant>) = answer.body().deserialize()?;
    match code {
        0 => {}
        1 => return Ok(None),
        _ => return Err(zbus::Error::Failure(format!("Antwort {code}"))),
    }
    let color = found.get("color").ok_or_else(|| zbus::Error::Failure("keine Farbe".into()))?;
    let (r, g, b) = <(f64, f64, f64)>::try_from(color.try_clone()?)?;
    Ok(Some([r, g, b].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)))
}

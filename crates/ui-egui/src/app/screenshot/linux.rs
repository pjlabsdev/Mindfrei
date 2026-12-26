//! Bildschirmfoto unter Linux: das Portal der Arbeitsumgebung (GNOME, KDE und andere), unter Wayland und X11.

use super::Taken;
use std::collections::HashMap;
use std::pin::Pin;
use zbus::export::futures_core::Stream;
use zbus::{Connection, OwnedObjectPath, OwnedVariant, Proxy, Variant};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const MISSING: &str = "Bildschirmfotos brauchen das Desktop-Portal (xdg-desktop-portal), das hier keins aufnehmen kann";

pub(super) fn take() -> Taken {
    let uri = zbus::block_on(ask()).map_err(|e| {
        log::warn!("Bildschirmfoto: {e}");
        MISSING.to_string()
    })?;
    let Some(uri) = uri else { return Ok(None) };
    // die Datei bleibt, wo die Arbeitsumgebung ihre Bildschirmfotos ablegt
    let Some(mindfrei_core::links::LinkTarget::File(path)) = mindfrei_core::links::resolve(&uri, None) else { return Err(MISSING.into()) };
    mindfrei_core::disk::read(&path).map(Some).map_err(|e| mindfrei_core::disk::failed(&path, &e))
}

async fn ask() -> zbus::Result<Option<String>> {
    let bus = Connection::session().await?;
    let name = bus.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    // vor dem Aufruf zuhören, sonst kann die Antwort schneller sein
    let request = Proxy::new(&bus, PORTAL, format!("/org/freedesktop/portal/desktop/request/{name}/mindfrei_foto"), "org.freedesktop.portal.Request").await?;
    let mut answers = request.receive_signal("Response").await?;
    let shot = Proxy::new(&bus, PORTAL, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Screenshot").await?;
    let options = HashMap::from([("handle_token", Variant::from("mindfrei_foto")), ("interactive", Variant::from(true))]);
    let _: OwnedObjectPath = shot.call("Screenshot", &("", options)).await?;
    let Some(answer) = std::future::poll_fn(|cx| Pin::new(&mut answers).poll_next(cx)).await else { return Ok(None) };
    let (code, found): (u32, HashMap<String, OwnedVariant>) = answer.body().deserialize()?;
    match code {
        0 => {}
        1 => return Ok(None),
        _ => return Err(zbus::Error::Failure(format!("Antwort {code}"))),
    }
    let uri = found.get("uri").ok_or_else(|| zbus::Error::Failure("keine Datei".into()))?;
    Ok(Some(String::try_from(uri.try_clone()?)?))
}

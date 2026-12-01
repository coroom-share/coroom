use ashpd::desktop::ResponseError;
use ashpd::desktop::screencast::{Screencast, SourceType};

use super::{PROBE_TIMEOUT, backend};
use crate::{CaptureError, CaptureTarget, ShareKind, SharedArea};

pub const TARGET_NAME: &str = "Chosen in the portal dialog";

pub(super) type Sources = ashpd::enumflags2::BitFlags<SourceType>;

pub(super) fn portal_error(err: ashpd::Error) -> CaptureError {
    match err {
        ashpd::Error::Response(ResponseError::Cancelled) => CaptureError::PermissionDenied,
        ashpd::Error::PortalNotFound(_) => {
            CaptureError::Unsupported("this desktop has no ScreenCast portal".into())
        }
        ashpd::Error::Zbus(err) => CaptureError::Unsupported(format!(
            "could not talk to the portal over the D-Bus session bus ({err})"
        )),
        other => CaptureError::Backend(format!("ScreenCast portal: {other}")),
    }
}

pub(super) fn runtime() -> Result<tokio::runtime::Runtime, CaptureError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| backend(format!("could not create the portal runtime: {err}")))
}

pub fn portal_status() -> Result<String, CaptureError> {
    runtime()?.block_on(async {
        let probe = async {
            let proxy = Screencast::new().await.map_err(portal_error)?;
            let sources = proxy.available_source_types().await.unwrap_or_default();
            let kinds: Vec<&str> = [
                (SourceType::Monitor, "monitors"),
                (SourceType::Window, "windows"),
            ]
            .into_iter()
            .filter_map(|(kind, name)| sources.contains(kind).then_some(name))
            .collect();
            let kinds = if kinds.is_empty() {
                "no source types announced".to_owned()
            } else {
                kinds.join(" and ")
            };
            Ok(format!(
                "ScreenCast portal available (version {}, {kinds})",
                proxy.version()
            ))
        };
        tokio::time::timeout(PROBE_TIMEOUT, probe)
            .await
            .unwrap_or_else(|_| {
                Err(CaptureError::Unsupported(
                    "the ScreenCast portal did not answer in time".into(),
                ))
            })
    })
}

pub(super) fn sources(kind: ShareKind) -> Sources {
    match kind {
        ShareKind::Screen => SourceType::Monitor.into(),
        ShareKind::App => SourceType::Window.into(),
    }
}

pub(super) fn shared_area(
    source: Option<SourceType>,
    position: Option<(i32, i32)>,
    size: Option<(i32, i32)>,
    mapping_id: Option<&str>,
) -> SharedArea {
    match (source, position, size) {
        (Some(SourceType::Window), _, Some((width, height))) => SharedArea::Window {
            width: u32::try_from(width).unwrap_or(0),
            height: u32::try_from(height).unwrap_or(0),
        },
        (Some(SourceType::Window), _, None) => SharedArea::Unknown,
        (_, Some((x, y)), _) => SharedArea::Monitor {
            x,
            y,
            mapping_id: mapping_id.map(str::to_owned),
        },
        (_, None, _) if mapping_id.is_some() => SharedArea::Monitor {
            x: 0,
            y: 0,
            mapping_id: mapping_id.map(str::to_owned),
        },
        _ => SharedArea::Unknown,
    }
}

pub(super) fn picked_target(area: &SharedArea, size: Option<(i32, i32)>) -> CaptureTarget {
    let size = size.map(|(w, h)| (w.max(0).unsigned_abs(), h.max(0).unsigned_abs()));
    match (area, size) {
        (&SharedArea::Window { width, height }, _) => CaptureTarget::Window {
            id: 0,
            title: format!("{width} × {height}"),
            app: None,
        },
        (_, Some((width, height))) => CaptureTarget::Monitor {
            id: 0,
            name: format!("{width} × {height}"),
        },
        (_, None) => CaptureTarget::Monitor {
            id: 0,
            name: String::new(),
        },
    }
}

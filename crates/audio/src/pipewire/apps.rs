use super::registry::{Node, enumerate, enumerate_with_defaults};
use super::run::spawn;
use super::stream::{Kind, valid_name};
use crate::platform::ring::Shared;
use crate::{AudioError, AudioFormat, DeviceInfo, DeviceKind};

pub(super) fn resolve_app(name: &str) -> Result<String, AudioError> {
    let wanted = valid_name(name)?.to_lowercase();
    let nodes = enumerate()?;
    let streams: Vec<&Node> = nodes
        .iter()
        .filter(|node| node.class == "Stream/Output/Audio")
        .collect();
    streams
        .iter()
        .find(|node| {
            [&node.app, &node.binary, &node.name]
                .iter()
                .any(|field| field.to_lowercase().contains(&wanted))
        })
        .map(|node| {
            if node.serial.is_empty() {
                node.name.clone()
            } else {
                node.serial.clone()
            }
        })
        .ok_or_else(|| {
            let playing: Vec<String> = streams
                .iter()
                .map(|node| app_display_name(&node.app, &node.binary, &node.name))
                .collect();
            AudioError::NoSuchDevice(if playing.is_empty() {
                format!("{name} (no application is playing audio now)")
            } else {
                format!("{name} (playing now: {})", playing.join(", "))
            })
        })
}

pub(super) fn app_display_name(app: &str, binary: &str, name: &str) -> String {
    let app = app.trim();
    let wrapper = app.is_empty() || app.to_lowercase().starts_with("alsa plug-in");
    if !wrapper {
        return app.to_owned();
    }
    let binary = binary
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches(".exe")
        .trim_end_matches(".bin")
        .trim_end_matches(".x86_64")
        .trim_end_matches(".sh");
    if !binary.is_empty() {
        return binary.to_owned();
    }
    if let Some((_, rest)) = app.split_once('[')
        && let Some((inner, _)) = rest.split_once(']')
        && !inner.trim().is_empty()
    {
        return app_display_name("", inner, name);
    }
    if app.is_empty() {
        name.to_owned()
    } else {
        app.to_owned()
    }
}

pub(super) fn is_own(node: &Node) -> bool {
    node.pid == std::process::id().to_string()
        || node.app.eq_ignore_ascii_case("coroom")
        || node.name.starts_with("coroom-")
}

pub(crate) struct AppStreams;

impl crate::apps::AppBackend for AppStreams {
    fn playing(&self) -> Result<Vec<crate::apps::PlayingApp>, AudioError> {
        Ok(crate::platform::group::group(
            enumerate()?
                .into_iter()
                .filter(|node| node.class == "Stream/Output/Audio" && !is_own(node))
                .map(|node| {
                    let key = [&node.app, &node.binary, &node.name]
                        .into_iter()
                        .find(|field| !field.is_empty())
                        .cloned()
                        .unwrap_or_default();
                    let name = app_display_name(&node.app, &node.binary, &node.name);
                    let stream = if node.serial.is_empty() {
                        node.name
                    } else {
                        node.serial
                    };
                    (key, name, stream)
                }),
        ))
    }

    fn open(&self, stream: &str, format: AudioFormat) -> Result<crate::apps::Tap, AudioError> {
        let shared = Shared::new(format);
        let kind = Kind::Capture {
            capture_sink: false,
            role: "Game",
        };
        let running = spawn(kind, format, Some(stream.to_owned()), &shared, None)?;
        Ok(crate::apps::Tap {
            shared,
            _guard: Box::new(running),
        })
    }

    fn label(&self) -> &'static str {
        "PipeWire"
    }
}

pub fn list_devices() -> Result<Vec<DeviceInfo>, AudioError> {
    let (nodes, defaults) = enumerate_with_defaults()?;
    Ok(nodes
        .into_iter()
        .filter_map(|node| {
            let kind = match node.class.as_str() {
                "Audio/Sink" => DeviceKind::Sink,
                "Audio/Source" => DeviceKind::Source,
                "Stream/Output/Audio" => DeviceKind::Application,
                _ => return None,
            };
            let name = if kind == DeviceKind::Application {
                app_display_name(&node.app, &node.binary, &node.name)
            } else {
                node.name.clone()
            };
            let default = match kind {
                DeviceKind::Sink => defaults.sink.as_deref() == Some(node.name.as_str()),
                DeviceKind::Source => defaults.source.as_deref() == Some(node.name.as_str()),
                DeviceKind::Application => false,
            };
            Some(DeviceInfo {
                name,
                description: if node.description.is_empty() {
                    node.name
                } else {
                    node.description
                },
                kind,
                default,
            })
        })
        .collect())
}

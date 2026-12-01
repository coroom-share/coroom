use super::*;

pub(super) fn changed_options(before: &Video, after: &Video) -> Vec<VideoOption> {
    let mut changed = Vec::new();
    if before.max_resolution != after.max_resolution {
        changed.push(VideoOption::Resolution);
    }
    if before.fps != after.fps {
        changed.push(VideoOption::Fps);
    }
    if before.codec != after.codec || before.encoder != after.encoder {
        changed.push(VideoOption::Codec);
    }
    if before.chroma_444 != after.chroma_444 {
        changed.push(VideoOption::Chroma444);
    }
    if before.hdr != after.hdr {
        changed.push(VideoOption::Hdr);
    }
    changed
}

pub(super) fn change_video(
    app: &mut App,
    custom: bool,
    change: impl FnOnce(&mut Video),
) -> Vec<Effect> {
    let before = app.settings.video.clone();
    change(&mut app.settings.video);
    let changed = changed_options(&before, &app.settings.video);
    if custom && !changed.is_empty() {
        app.settings.video.preset = QualityPreset::Custom;
    }
    if before.preset != app.settings.video.preset {
        app.host.motion.preset = Some((before.preset, app.now));
    }
    let mut effects = app.settings_changed();
    if app.host.room.is_none() {
        return effects;
    }
    let mut next_room = false;
    for option in changed {
        match (Video::when(option), option) {
            (When::Live, VideoOption::Codec | VideoOption::Resolution | VideoOption::Fps) => {
                if !effects.contains(&Effect::SetEncoding) {
                    let video = &app.settings.video;
                    tracing::info!(
                        codec = ?video.codec,
                        encoder = ?video.encoder,
                        resolution = ?video.max_resolution,
                        fps = video.fps,
                        "codec, resolucion y fps para la sala abierta"
                    );
                    effects.push(Effect::SetEncoding);
                }
            }
            (When::Live, other) => {
                tracing::warn!(?other, "opción en vivo sin forma de aplicarla a la sala");
            }
            (When::NextRoom, _) => next_room = true,
        }
    }
    if next_room {
        app.toast(Tone::Info, t!("host-saved-for-next-room"));
    }
    effects
}

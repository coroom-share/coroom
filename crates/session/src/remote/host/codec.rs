use std::sync::Arc;

use coroom_codec::VideoFormat;

use super::ctx::HostCtx;
use super::encoder::open_encoder;
use super::keyframe::{announce, resume_video};
use crate::GuestId;
use crate::remote::SessionWarning;
use crate::remote::lock;
use crate::remote::negotiate::{GuestCapabilities, choose_codec, choose_format, format_shortfall};

pub(super) async fn renegotiate(ctx: &Arc<HostCtx>, guest: Option<GuestId>) {
    negotiate(ctx, guest, false).await;
}

fn watching_caps(ctx: &HostCtx) -> Vec<(String, GuestCapabilities)> {
    let caps = lock(&ctx.guest_caps);
    let links = lock(&ctx.links);
    let statuses = lock(&ctx.core.guests);
    caps.iter()
        .filter(|(id, _)| links.watches(**id))
        .map(|(id, caps)| {
            let name = statuses
                .get(id)
                .map_or_else(|| format!("guest {}", id.0), |s| s.name.clone());
            (name, caps.clone())
        })
        .collect()
}

pub(super) async fn negotiate(ctx: &Arc<HostCtx>, guest: Option<GuestId>, resumed: bool) {
    let mut current = ctx.current.lock().await;
    let named = watching_caps(ctx);
    let guests: Vec<GuestCapabilities> = named.iter().map(|(_, caps)| caps.clone()).collect();
    let decoders: Vec<_> = guests.iter().map(|caps| caps.decoders.clone()).collect();
    let encoders = lock(&ctx.encoders).clone();
    let mut available = encoders.available().to_vec();
    let video = ctx.video();
    let candidates = video.format_candidates();
    loop {
        let Some(codec) = choose_codec(&available, &decoders) else {
            if !guests.is_empty() {
                ctx.core.warn(SessionWarning::NoCommonCodec);
            }
            return;
        };
        let format = choose_format(codec, &candidates, &encoders, &guests);
        let wanted = candidates.first().copied().unwrap_or(VideoFormat::SDR_420);
        let note = format_shortfall(codec, wanted, format, &encoders, &named);
        {
            let mut last = lock(&ctx.format_note);
            if note != *last {
                if let Some(note) = &note {
                    ctx.core.warn_with(SessionWarning::VideoFormatReduced, note);
                }
                *last = note;
            }
        }
        if current.is_some_and(|(c, _, f)| c == codec && f == format) {
            keep_codec(ctx, guest, resumed, codec, format);
            return;
        }
        let mut formats = vec![format];
        if !format.is_default() {
            formats.push(VideoFormat::SDR_420);
        }
        for format in formats {
            let calibrate = current.is_none();
            match open_encoder(ctx, calibrate, codec, format, &video, &encoders).await {
                Ok(backend) => {
                    *current = Some((codec, backend, format));
                    announce(ctx, codec, format, None);
                    resume_video(ctx, codec, format, false);
                    ctx.core.shared.request_keyframe();
                    return;
                }
                Err(err) => ctx.core.warn_with(
                    SessionWarning::EncoderFailed {
                        codec: codec.to_string(),
                    },
                    format_args!("{format}: {err}"),
                ),
            }
        }
        available.retain(|(c, _)| *c != codec);
    }
}

fn keep_codec(
    ctx: &Arc<HostCtx>,
    guest: Option<GuestId>,
    resumed: bool,
    codec: coroom_codec::Codec,
    format: VideoFormat,
) {
    let (watches, known) = guest.map_or((false, false), |guest| {
        let links = lock(&ctx.links);
        let known = links
            .guests
            .get(&guest)
            .is_some_and(|link| link.announced == Some((codec, format)));
        (links.watches(guest), known)
    });
    if let Some(guest) = guest.filter(|_| watches) {
        if !(resumed && known) {
            announce(ctx, codec, format, Some(guest));
        }
        if !resumed {
            ctx.core.shared.request_keyframe();
        }
    }
    resume_video(ctx, codec, format, true);
}

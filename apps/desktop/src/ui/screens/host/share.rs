use super::*;

pub(super) fn on_shared(app: &mut App, sharing: Option<&Sharing>) {
    let now = app.now;
    let created = app
        .host
        .room
        .as_ref()
        .is_some_and(|room| room.code.is_some());
    let live = created && sharing.is_some_and(|sharing| sharing.mode != ShareMode::Nothing);
    let motion = &mut app.host.motion;
    match (live, motion.live_since.is_some()) {
        (true, false) => {
            motion.live_since = Some(now);
            motion.glow_at = Some(now);
            motion.live_ended = None;
        }
        (false, true) => {
            motion.live_since = None;
            motion.glow_at = None;
            motion.live_ended = Some(now);
        }
        _ => {}
    }
}

pub fn live_label(app: &App) -> Option<String> {
    app.host.room.as_ref()?;
    let seconds = live_seconds(app)?;
    Some(format!("{} {}", t!("host-live"), stats::elapsed(seconds)))
}

pub fn on_share_options(app: &mut App, options: ShareOptions) {
    app.host.refreshing = false;
    app.host.refreshed_at = Some(app.now);
    if options.source != app.host.source() {
        app.host.refreshed_at = None;
        return;
    }
    let known = app
        .host
        .current_options()
        .and_then(|old| old.targets_error.as_ref());
    if let Some(err) = &options.targets_error
        && known != Some(err)
    {
        let text = if options.source == SourceChoice::App {
            {
                tracing::warn!(
                    error = tracing::field::display(&(err)),
                    "host-could-not-list-windows"
                );
                t!("host-could-not-list-windows").to_owned()
            }
        } else {
            {
                tracing::warn!(
                    error = tracing::field::display(&(err)),
                    "host-could-not-list-monitors"
                );
                t!("host-could-not-list-monitors").to_owned()
            }
        };
        app.toast(Tone::Warning, text);
    }
    let host = &mut app.host;
    host.target = match &host.target {
        Some(chosen) => options
            .targets
            .iter()
            .find(|target| same_target(target, chosen))
            .or(options.targets.first())
            .cloned(),
        None => options.targets.first().cloned(),
    };
    host.options = Some(options);
}

pub fn on_share_picked(
    app: &mut App,
    source: SourceChoice,
    picked: Result<Option<PickedShare>, String>,
) -> Vec<Effect> {
    app.host.picking = false;
    if source != app.host.source() {
        return Vec::new();
    }
    match picked {
        Ok(Some(picked)) => {
            let mut effects = match &picked.restore_token {
                Some(token) => on_restore_token(app, source.kind(), Some(token.clone())),
                None => Vec::new(),
            };
            app.host.picked = Some(picked);
            if app.host.room.is_some() {
                effects.extend(apply_source(app));
            }
            return effects;
        }
        Ok(None) => {}
        Err(err) => app.toast(Tone::Warning, {
            tracing::warn!(
                error = tracing::field::display(&(err)),
                "host-could-not-open-picker"
            );
            t!("host-could-not-open-picker").to_owned()
        }),
    }
    Vec::new()
}

pub fn on_restore_token(app: &mut App, kind: ShareKind, token: Option<String>) -> Vec<Effect> {
    if app.host.restore_tokens.get(kind) == token.as_deref() {
        return Vec::new();
    }
    app.host.restore_tokens.set(kind, token);
    vec![Effect::SaveRestoreTokens(app.host.restore_tokens.clone())]
}

pub(super) fn same_target(a: &CaptureTarget, b: &CaptureTarget) -> bool {
    match (a, b) {
        (CaptureTarget::Monitor { id: a, .. }, CaptureTarget::Monitor { id: b, .. })
        | (CaptureTarget::Window { id: a, .. }, CaptureTarget::Window { id: b, .. }) => a == b,
        _ => false,
    }
}

pub fn pad_choices(preferred: u8, max: u8) -> Vec<PadSlot> {
    let mut slots: Vec<PadSlot> = (1..=max).map(|slot| PadSlot(Some(slot))).collect();
    if (1..=max).contains(&preferred) {
        slots.sort_by_key(|slot| slot.0 != Some(preferred));
    }
    slots.insert(0, PadSlot(None));
    slots
}

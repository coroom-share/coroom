use super::*;

pub(super) fn downloading_text(app: &App, progress: Progress) -> String {
    let version = version(app);
    match progress.total_bytes {
        Some(total) => t!(
            "update-downloading",
            version = version,
            percent = progress.percent(),
            size = megabytes(total)
        ),
        None => t!(
            "update-downloading-without-size",
            version = version,
            percent = progress.percent()
        ),
    }
}

pub(super) fn bar<'a>(progress: Progress, paused: bool) -> Element<'a, Message> {
    container(
        progress_bar(0.0..=1.0, progress.fraction)
            .girth(Length::Fixed(6.0))
            .class(if paused {
                ProgressClass::Tone(Tone::Neutral)
            } else {
                ProgressClass::Accent
            }),
    )
    .width(Length::Fixed(160.0))
    .into()
}

pub fn status(app: &App) -> (String, Element<'_, Message>) {
    let state = &app.update;
    let updater = &state.updater;
    let version = version(app);
    let check = |label: &'static str, enabled: bool| -> Element<'_, Message> {
        ui::button_with(
            Kind::Normal,
            label,
            None,
            enabled.then(|| on(Msg::CheckNow)),
        )
        .into()
    };
    if crate::update::disabled_by_env() {
        return (
            t!(
                "settings-disabled-with-this-package",
                valor = crate::update::DISABLE_ENV
            ),
            check(t!("settings-check-now"), false),
        );
    }
    if state.checking {
        return (
            t!("settings-checking-in-releases").to_owned(),
            check(t!("settings-checking"), false),
        );
    }
    match updater.stage() {
        Stage::Downloading(progress) => (downloading_text(app, *progress), bar(*progress, false)),
        Stage::Paused(progress) => (
            t!(
                "update-in-pause",
                version = version,
                percent = progress.percent()
            ),
            bar(*progress, true),
        ),
        Stage::Ready => (
            t!("update-ready-about", version = version),
            row![
                news_button(app),
                restart_button(app, t!("update-restart-and-update"))
            ]
            .spacing(space::XS)
            .align_y(Alignment::Center)
            .into(),
        ),
        Stage::Failed(err) => (
            t!(
                "update-failure-about",
                version = version,
                err = crate::update::update_text(err)
            ),
            ui::button_with(Kind::Normal, t!("update-retry"), None, Some(on(Msg::Retry))).into(),
        ),
        Stage::InstallFailed(_) => (
            t!(
                "update-failure-install-about",
                version = version,
                err = crate::update::install_text()
            ),
            ui::button_with(Kind::Normal, t!("update-retry"), None, Some(on(Msg::Retry))).into(),
        ),
        Stage::Unwritable(folder) => (
            t!("update-folder-text", folder = folder),
            folder_button(folder),
        ),
        Stage::Notice if updater.release().is_some() => (
            match updater.channel() {
                Channel::Notice(NoticeOnly::Msix) => t!("update-msix", version = version),
                _ => t!(
                    "settings-there-is-version-new",
                    version = version,
                    current = app.version
                ),
            },
            see_button(app),
        ),
        Stage::Idle | Stage::Notice => {
            let text = if let Some(err) = &state.error {
                t!("settings-last-check-failure", err = trimmed(err))
            } else if let Some(at) = app.settings.updates.last_check {
                let ago = ago_secs(crate::update::unix_now().saturating_sub(at));
                t!("settings-you-have-last-version", ago = ago)
            } else {
                t!("settings-question-a-releases").to_owned()
            };
            (text, check(t!("settings-check-now"), true))
        }
    }
}

pub fn auto_switch<'a>(app: &App) -> Element<'a, Message> {
    let checks = app.settings.updates.check && !crate::update::disabled_by_env();
    let can = checks && !matches!(app.update.updater.channel(), Channel::Notice(_));
    ui::switch(
        app.settings.updates.auto && can,
        can.then_some(|on_off| on(Msg::Auto(on_off))),
    )
}

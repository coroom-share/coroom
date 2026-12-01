use super::*;

pub fn home_banner(app: &App) -> Option<Element<'_, Message>> {
    if !app.settings.updates.check || crate::update::disabled_by_env() {
        return None;
    }
    let updater = &app.update.updater;
    let version = version(app);
    match updater.home_notice() {
        HomeNotice::None => None,
        HomeNotice::Available => Some(ui::banner(
            Tone::Info,
            t!(
                "home-update-available",
                version = version,
                current = app.version
            ),
            Some((t!("home-update-see"), Message::OpenUrl(release_url(app)))),
        )),
        HomeNotice::Ready { can_restart } => Some(notice(
            Tone::Info,
            Icon::Download,
            t!("update-ready-title", version = version),
            if can_restart {
                t!("update-ready-text", current = app.version)
            } else {
                t!("update-ready-with-room").to_owned()
            },
            vec![
                news_button(app),
                restart_button(app, t!("update-restart-and-update")),
            ],
        )),
        HomeNotice::Failed(err) => Some(notice(
            Tone::Error,
            Icon::CircleAlert,
            t!("update-could-not-download", version = version),
            t!(
                "update-could-not-download-text",
                err = capitalized(&crate::update::update_text(&err))
            ),
            vec![
                ui::button_with(Kind::Normal, t!("update-retry"), None, Some(on(Msg::Retry)))
                    .into(),
            ],
        )),
        HomeNotice::InstallFailed(_) => Some(notice(
            Tone::Error,
            Icon::CircleAlert,
            t!("update-could-not-install-title", version = version),
            t!(
                "update-could-not-install-text",
                err = capitalized(&crate::update::install_text())
            ),
            vec![
                ui::button_with(Kind::Normal, t!("update-retry"), None, Some(on(Msg::Retry)))
                    .into(),
            ],
        )),
        HomeNotice::Unwritable(folder) => Some(notice(
            Tone::Error,
            Icon::CircleAlert,
            t!("update-folder-title").to_owned(),
            t!("update-folder-text", folder = folder),
            vec![folder_button(&folder)],
        )),
    }
}

pub(super) fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn protocol_banner<'a>(app: &'a App, host: &str, gap: ProtocolGap) -> Element<'a, Message> {
    match gap {
        ProtocolGap::ServerOlder { server, client } => notice(
            Tone::Error,
            Icon::Server,
            t!("update-server-old").to_owned(),
            t!(
                "update-server-old-text",
                host = host,
                server = server,
                client = client
            ),
            Vec::new(),
        ),
        ProtocolGap::ClientOlder { server, client } => {
            let updater = &app.update.updater;
            let action: Element<'a, Message> = match updater.stage() {
                _ if updater.release().is_none() || !updater.installs() => see_button(app),
                Stage::Ready => restart_button(app, t!("update-update-and-restart")),
                Stage::Downloading(progress) => bar(*progress, false),
                Stage::Paused(progress) => bar(*progress, true),
                _ => ui::button_with(
                    Kind::Primary,
                    t!("update-download-and-update"),
                    Some(Icon::Download),
                    (!updater.room_open()).then(|| on(Msg::UpdateNow)),
                )
                .into(),
            };
            let body = match updater.stage() {
                _ if updater.release().is_none() || !updater.installs() => None,
                Stage::Downloading(progress) => Some(downloading_text(app, *progress)),
                Stage::Paused(progress) => Some(t!(
                    "update-in-pause",
                    version = version(app),
                    percent = progress.percent()
                )),
                _ => None,
            }
            .unwrap_or_else(|| {
                t!(
                    "update-app-old-text",
                    host = host,
                    server = server,
                    client = client
                )
            });
            notice(
                Tone::Warning,
                Icon::Warning,
                t!("update-app-old").to_owned(),
                body,
                vec![action],
            )
        }
    }
}

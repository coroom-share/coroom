use super::*;
use iced_widget::column;

pub fn release_page(version: &str) -> String {
    format!("{}/tag/v{version}", crate::update::RELEASES_PAGE)
}

pub(in crate::ui::screens::settings) fn updates<'a>(app: &'a App) -> Vec<Element<'a, Message>> {
    let updates = &app.settings.updates;
    let disabled = crate::update::disabled_by_env();
    let (status, action) = crate::ui::screens::updates::status(app);
    let action = match app.update.updater.stage() {
        _ if disabled || app.update.checking => action,
        Stage::Downloading(progress) => download_progress(*progress, false),
        Stage::Paused(progress) => download_progress(*progress, true),
        _ => action,
    };
    let status_variants = vec![
        t!("settings-checking-in-releases").to_owned(),
        t!("settings-question-a-releases").to_owned(),
        status.clone(),
    ];
    let check_sample: Element<'a, Message> =
        ui::normal(t!("settings-check-now"), None::<Message>).into();
    let intervals: Vec<Choice<u32>> = crate::update::INTERVAL_CHOICES
        .iter()
        .map(|hours| {
            choice(
                *hours,
                if *hours == 24 {
                    t!("settings-time-day")
                } else {
                    t!("settings-time-a-week")
                },
            )
        })
        .collect();
    let interval = intervals
        .iter()
        .find(|c| c.value == updates.interval_hours)
        .cloned();
    let checks = updates.check && !disabled;
    let interval_sample: Element<'a, Message> = row![
        ui::select(intervals.clone(), interval.clone(), |c| on(
            Msg::UpdateInterval(c)
        )),
        ui::switch(checks, None::<fn(bool) -> Message>)
    ]
    .spacing(space::S)
    .align_y(Alignment::Center)
    .into();
    vec![
        setting(
            t!("settings-state-updates"),
            Some(varying(status_variants, help(status))),
            None,
            steady(vec![check_sample], action),
        ),
        setting(
            t!("update-automatic"),
            Some(varying(
                AutoBlocked::ALL
                    .map(AutoBlocked::reason)
                    .into_iter()
                    .chain([t!("update-automatic-help").to_owned()])
                    .collect(),
                help(AutoBlocked::of(app).map_or_else(
                    || t!("update-automatic-help").to_owned(),
                    AutoBlocked::reason,
                )),
            )),
            None,
            crate::ui::screens::updates::auto_switch(app),
        ),
        setting(
            t!("settings-check-versions-new"),
            Some(help(t!("settings-check-versions-new-help"))),
            None,
            steady(
                vec![interval_sample],
                row![]
                    .push(
                        checks.then(|| {
                            ui::select(intervals, interval, |c| on(Msg::UpdateInterval(c)))
                        }),
                    )
                    .push(ui::switch(
                        checks,
                        (!disabled).then_some(|on_off| on(Msg::UpdateChecks(on_off))),
                    ))
                    .spacing(space::S)
                    .align_y(Alignment::Center),
            ),
        ),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::screens::settings) enum AutoBlocked {
    Environment,
    NoChecks,
    Msix,
    Unpackaged,
}

impl AutoBlocked {
    pub(in crate::ui::screens::settings) const ALL: [AutoBlocked; 4] = [
        AutoBlocked::Environment,
        AutoBlocked::NoChecks,
        AutoBlocked::Msix,
        AutoBlocked::Unpackaged,
    ];

    pub(in crate::ui::screens::settings) fn of(app: &App) -> Option<AutoBlocked> {
        if crate::update::disabled_by_env() {
            Some(AutoBlocked::Environment)
        } else if !app.settings.updates.check {
            Some(AutoBlocked::NoChecks)
        } else {
            match app.update.updater.channel() {
                Channel::Notice(NoticeOnly::Msix) => Some(AutoBlocked::Msix),
                Channel::Notice(NoticeOnly::Unpackaged) => Some(AutoBlocked::Unpackaged),
                Channel::Package(_) | Channel::Flatpak => None,
            }
        }
    }

    pub(in crate::ui::screens::settings) fn reason(self) -> String {
        match self {
            AutoBlocked::Environment => t!(
                "settings-disabled-with-this-package",
                valor = crate::update::DISABLE_ENV
            ),
            AutoBlocked::NoChecks => t!("settings-auto-without-check").to_owned(),
            AutoBlocked::Msix => t!("settings-auto-msix").to_owned(),
            AutoBlocked::Unpackaged => t!("settings-auto-without-package").to_owned(),
        }
    }
}

pub(in crate::ui::screens::settings) const DOWNLOAD_BAR: f32 = 200.0;

pub(in crate::ui::screens::settings) fn download_progress<'a>(
    progress: Progress,
    paused: bool,
) -> Element<'a, Message> {
    column![
        ui::strong(t!("settings-percent", percent = progress.percent())),
        progress_bar(0.0..=1.0, progress.fraction)
            .length(Length::Fixed(DOWNLOAD_BAR))
            .girth(Length::Fixed(METER_GIRTH))
            .class(if paused {
                ProgressClass::Tone(Tone::Neutral)
            } else {
                ProgressClass::Accent
            }),
    ]
    .spacing(space::XXS)
    .align_x(Alignment::End)
    .into()
}

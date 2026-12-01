use super::*;
use iced_widget::column;

pub(super) fn device_rows(app: &App) -> Vec<Element<'_, Message>> {
    let audio = &app.settings.audio;
    let devices: Vec<AudioDevice> = app
        .settings_page
        .audio_devices
        .loaded()
        .cloned()
        .unwrap_or_default();
    let mics = settings::device_choices(&devices, true, &audio.microphone);
    let mic = mics.iter().find(|c| c.value == audio.microphone).cloned();
    let speakers = settings::device_choices(&devices, false, &audio.speaker);
    let speaker = speakers.iter().find(|c| c.value == audio.speaker).cloned();
    let narrow = compact(app);
    let help = |content: &'static str| -> Element<'_, Message> {
        ui::secondary(content)
            .wrapping(Wrapping::WordOrGlyph)
            .into()
    };
    let device_row = |title: &'static str,
                      description: &'static str,
                      control: Element<'static, Message>|
     -> Element<'static, Message> {
        if narrow {
            ui::setting_row(
                title,
                Some(
                    column![help(description), settings::when_column(Applies::Now)]
                        .spacing(space::XS)
                        .into(),
                ),
                None,
                control,
            )
        } else {
            ui::setting_row(
                title,
                Some(help(description)),
                Some(settings::when_column(Applies::Now)),
                control,
            )
        }
    };
    let width = if narrow {
        DEVICE_SELECT_COMPACT
    } else {
        DEVICE_SELECT
    };
    vec![
        device_row(
            t!("settings-microphone"),
            t!("settings-microphone-help"),
            ui::select_fixed(
                mics,
                mic,
                |c| Message::Settings(settings::Msg::Microphone(c)),
                width,
            ),
        ),
        device_row(
            t!("settings-output"),
            t!("settings-output-help"),
            ui::select_fixed(
                speakers,
                speaker,
                |c| Message::Settings(settings::Msg::Speaker(c)),
                width,
            ),
        ),
    ]
}

pub(super) const DEVICE_SELECT: f32 = 280.0;

pub(super) const DEVICE_SELECT_COMPACT: f32 = 190.0;

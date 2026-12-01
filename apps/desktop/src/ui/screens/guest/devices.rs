use super::*;
use crate::ui::app::{AudioDevice, Load};
use coroom_session::remote::audio::AudioIssue;
use iced_widget::column;

pub const DEVICE_MENU_WIDTH: f32 = 300.0;

pub(super) fn audio_issue(app: &mut App, issue: &AudioIssue) -> Vec<Effect> {
    let lost = match issue {
        AudioIssue::SpeakerLost(_) => Some(false),
        AudioIssue::MicLost(_) => Some(true),
        AudioIssue::SpeakerUnavailable(_) | AudioIssue::MicUnavailable(_) => None,
    };
    match (lost, app.guest.as_mut()) {
        (Some(input), Some(state)) => {
            state.audio_lost = Some(input);
            state.device_menu = false;
        }
        _ => app.toast(Tone::Warning, settings::audio_issue_text(issue)),
    }
    Vec::new()
}

pub(super) fn update_devices(app: &mut App, msg: Msg) -> Vec<Effect> {
    let Some(state) = app.guest.as_mut() else {
        return Vec::new();
    };
    match msg {
        Msg::ToggleDevices => {
            state.device_menu = !state.device_menu;
            if state.device_menu {
                return vec![Effect::LoadAudioDevices];
            }
        }
        Msg::PickDevice(input, name) => {
            state.audio_lost = None;
            state.device_menu = false;
            let choice = settings::Choice {
                value: Some(name.clone()),
                label: name,
            };
            return settings::update(
                app,
                if input {
                    settings::Msg::Microphone(choice)
                } else {
                    settings::Msg::Speaker(choice)
                },
            );
        }
        _ => {}
    }
    Vec::new()
}

pub fn device_choices(app: &App, input: bool) -> Vec<&AudioDevice> {
    match &app.settings_page.audio_devices {
        Load::Loaded(devices) => devices
            .iter()
            .filter(|device| device.input == input)
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn device_menu<'a>(app: &'a App, input: bool) -> Element<'a, Message> {
    let heading = if input {
        t!("notice-record-from")
    } else {
        t!("notice-play-on")
    };
    let mut list = column![overlay_text(heading)].spacing(2);
    for device in device_choices(app, input) {
        list = list.push(
            button(
                text(device.description.as_str())
                    .size(type_size::SECONDARY)
                    .font(coroom_ui::font::SEMIBOLD)
                    .class(TextClass::Overlay)
                    .wrapping(Wrapping::WordOrGlyph),
            )
            .width(Length::Fill)
            .padding(Padding::from([6.0, 10.0]))
            .class(ButtonClass::Overlay { active: false })
            .on_press(on(Msg::PickDevice(input, device.name.clone()))),
        );
    }
    container(list)
        .padding(space::S)
        .width(Length::Fixed(DEVICE_MENU_WIDTH))
        .class(ContainerClass::Overlay)
        .into()
}

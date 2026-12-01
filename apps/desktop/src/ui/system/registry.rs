use coroom_ui::theme::{Accent, Mode};
use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

use super::SystemAppearance;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";

pub(crate) fn read() -> SystemAppearance {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let mode = user
        .open_subkey(PERSONALIZE)
        .and_then(|key| key.get_value::<u32, _>("AppsUseLightTheme"))
        .ok()
        .map(|light| if light == 0 { Mode::Dark } else { Mode::Light });
    let accent = user
        .open_subkey(ACCENT)
        .and_then(|key| key.get_value::<u32, _>("AccentColorMenu"))
        .ok()
        .map(Accent::from_abgr);
    SystemAppearance {
        mode,
        accent,
        font: Some("Segoe UI Variable Text".to_owned()),
        reduced_motion: client_area_animation().map(|enabled| !enabled),
        animation_factor: None,
        source: t!("system-log-windows"),
    }
}

#[allow(unsafe_code)]
fn client_area_animation() -> Option<bool> {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    use windows::core::BOOL;

    let mut enabled = BOOL::default();
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.ok().map(|()| enabled.as_bool())
}

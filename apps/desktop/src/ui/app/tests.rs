use super::*;

pub(crate) fn account() -> AccountInfo {
    AccountInfo {
        server: ServerEntry {
            url: "https://coroom.example.com".to_owned(),
            fingerprint: None,
            tcp_port: None,
            username: None,
        },
        username: "ana".into(),
        display_name: "Ana".into(),
        user_id: 1,
        device: "pc".into(),
        fingerprint: String::new(),
        avatar: None,
    }
}

pub(crate) fn app() -> App {
    App::new(
        Settings::default(),
        SystemAppearance::default(),
        Fonts::default(),
        Instant::now(),
    )
}

#[test]
fn the_theme_follows_the_system_unless_chosen() {
    let mut app = app();
    assert_eq!(app.mode(), Mode::Light);
    app.update(Message::System(SystemAppearance {
        mode: Some(Mode::Dark),
        accent: Some(Accent::Teal),
        font: None,
        reduced_motion: Some(true),
        animation_factor: Some(0.5),
        source: "test",
    }));
    assert!(app.motion().is_reduced(), "motion too");
    assert_eq!(app.motion().factor(), 0.5);
    assert_eq!(app.theme.mode(), Mode::Dark);
    assert_eq!(app.theme.palette.accent, Accent::Teal);
    app.settings.appearance.theme = ThemeChoice::Light;
    app.settings.appearance.accent = "red".into();
    app.refresh_theme();
    assert_eq!(app.theme.mode(), Mode::Light);
    assert_eq!(app.theme.palette.accent, Accent::Red);
}

#[test]
fn global_shortcuts() {
    let mut app = app();
    assert_eq!(
        app.update(Message::Shortcut(Shortcut::Quit)),
        [Effect::Quit]
    );
    assert_eq!(
        app.update(Message::Shortcut(Shortcut::Fullscreen)),
        [Effect::SetFullscreen(true)]
    );
    app.update(Message::FullscreenChanged(true));
    assert_eq!(
        app.update(Message::Shortcut(Shortcut::Escape)),
        [Effect::SetFullscreen(false)],
        "Esc leaves full screen"
    );
    app.dialog = Some(Dialog::SignOut);
    assert!(app.update(Message::Shortcut(Shortcut::Escape)).is_empty());
    assert_eq!(app.dialog, None, "Esc closes the dialog");
    assert!(app.update(Message::Shortcut(Shortcut::Settings)).is_empty());
    app.screen = Screen::Main;
    app.update(Message::Shortcut(Shortcut::Settings));
    assert_eq!(app.page, Page::Settings);
}

fn signed_in() -> App {
    let mut app = app();
    app.account = Some(account());
    app.screen = Screen::Main;
    app.page = Page::Home;
    app
}

#[test]
fn ctrl_digits_go_to_the_rail_destinations() {
    let mut app = signed_in();
    app.update(Message::Shortcut(Shortcut::Go(Page::Friends)));
    assert_eq!(app.page, Page::Friends);
    assert!(
        app.page_change.is_some_and(|change| change.from_below),
        "Friends is below Home in the rail: it enters from below"
    );
    app.update(Message::Shortcut(Shortcut::Go(Page::Host)));
    assert_eq!(app.page, Page::Host);
    app.update(Message::Shortcut(Shortcut::Go(Page::Home)));
    assert_eq!(app.page, Page::Home);
    assert!(
        app.page_change.is_some_and(|change| !change.from_below),
        "Home is above: it enters from above"
    );
    app.dialog = Some(Dialog::SignOut);
    app.update(Message::Shortcut(Shortcut::Go(Page::Friends)));
    assert_eq!(
        app.page,
        Page::Home,
        "with a dialog on top there is no navigation"
    );
    let mut login = crate::ui::app::tests::app();
    login.update(Message::Shortcut(Shortcut::Go(Page::Friends)));
    assert_eq!(login.screen, Screen::Login);
}

#[test]
fn back_walks_the_history_to_home() {
    let mut app = signed_in();
    app.update(Message::Navigate(Page::Friends));
    app.update(Message::Navigate(Page::Settings));
    app.update(Message::Navigate(Page::Account));
    app.update(Message::Shortcut(Shortcut::Back));
    assert_eq!(app.page, Page::Settings);
    app.update(Message::Shortcut(Shortcut::Back));
    assert_eq!(app.page, Page::Friends);
    app.update(Message::Shortcut(Shortcut::Back));
    assert_eq!(app.page, Page::Home);
    assert!(app.update(Message::Shortcut(Shortcut::Back)).is_empty());
    assert_eq!(
        app.page,
        Page::Home,
        "on Home there is nothing further back"
    );
    app.history.clear();
    app.page = Page::Account;
    app.update(Message::Shortcut(Shortcut::Back));
    assert_eq!(app.page, Page::Home);
    app.update(Message::Navigate(Page::Friends));
    app.diagnostics.open = true;
    app.update(Message::Shortcut(Shortcut::Back));
    assert_eq!(app.page, Page::Friends);
}

#[test]
fn back_on_the_login_steps() {
    use crate::ui::screens::login::Step;
    let mut app = app();
    app.settings.servers.push(crate::ui::shots::server_entry());
    app.login.step = Step::SignIn;
    app.update(Message::Shortcut(Shortcut::Back));
    assert_eq!(app.login.step, Step::Servers);
    assert!(
        app.update(Message::Shortcut(Shortcut::Back)).is_empty(),
        "without an account there is nowhere to go back to"
    );
    assert_eq!(app.screen, Screen::Login);
    app.account = Some(account());
    assert_eq!(
        app.update(Message::Shortcut(Shortcut::Back)),
        [Effect::StartLobby]
    );
    assert_eq!(app.screen, Screen::Main);
}

fn zip_release() -> Release {
    let mut release = Release::new("2.1.0");
    let name = crate::update::Package::WindowsZip.asset_name("2.1.0");
    release.assets.push(coroom_session::update::Asset {
        url: format!("{}v2.1.0/{name}", coroom_session::update::DOWNLOADS),
        name,
        size: 61_000_000,
        sha256: Some([7; 32]),
    });
    release
}

fn zip_app() -> App {
    let mut app = signed_in();
    app.update.updater = Updater::new(
        crate::update::Channel::Package(crate::update::Package::WindowsZip),
        true,
    );
    app
}

fn found(app: &mut App, release: &Release) -> Vec<Effect> {
    app.update(Message::Event(Event::UpdateChecked {
        result: Ok(Some(release.clone())),
        at: 1_790_000_000,
    }))
}

mod more;

mod extra;
mod items;
mod rest;

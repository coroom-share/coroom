use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Hosting,
    Playing,
    Online,
    Offline,
}

impl Group {
    pub const ALL: [Group; 4] = [
        Group::Hosting,
        Group::Playing,
        Group::Online,
        Group::Offline,
    ];

    pub fn of(friend: &Friend) -> Group {
        match (friend.online, friend.activity) {
            (false, _) => Group::Offline,
            (true, Activity::Hosting) => Group::Hosting,
            (true, Activity::Playing) => Group::Playing,
            (true, Activity::Idle) => Group::Online,
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Group::Hosting => t!("friends-group-hosting"),
            Group::Playing => t!("friends-group-playing"),
            Group::Online => t!("friends-group-online"),
            Group::Offline => t!("friends-group-offline"),
        }
    }
}

pub fn group(friends: &Friends, group: Group) -> Vec<&Friend> {
    home::sorted_friends(friends)
        .into_iter()
        .filter(|friend| Group::of(friend) == group)
        .collect()
}

pub(super) fn on(msg: Msg) -> Message {
    Message::Friends(msg)
}

pub(super) fn on_home(msg: HomeMsg) -> Message {
    Message::Home(msg)
}

pub(crate) fn summary(friends: &Friends) -> String {
    match friends.friends.iter().filter(|f| f.online).count() {
        0 => t!("home-online-none").to_owned(),
        1 => t!("home-online-one").to_owned(),
        count => t!("home-online-many", count = count),
    }
}

pub(crate) fn updated(app: &App) -> Option<String> {
    let at = app.home.friends_updated?;
    let elapsed = app.now.saturating_duration_since(at).as_secs();
    Some(t!(
        "home-updated",
        ago = crate::ui::screens::settings::ago_secs(elapsed)
    ))
}

pub(crate) fn last_known(app: &App) -> Option<String> {
    let at = app.home.friends_updated?;
    if app.now.saturating_duration_since(at).as_secs() < 60 {
        Some(t!("home-updated-moments").to_owned())
    } else {
        updated(app)
    }
}

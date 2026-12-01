use super::*;

pub fn sorted_friends(friends: &Friends) -> Vec<&Friend> {
    let mut sorted: Vec<_> = friends.friends.iter().collect();
    sorted.sort_by_cached_key(|friend| {
        (
            !friend.online,
            !(friend.online && friend.activity == Activity::Hosting),
            friend.display_name.to_lowercase(),
            friend.id,
        )
    });
    sorted
}

pub fn activity_badge<'a, M: 'a>(friend: &Friend) -> Element<'a, M> {
    match (friend.online, friend.activity) {
        (false, _) => ui::status_badge(Tone::Neutral, t!("home-offline")),
        (true, Activity::Idle) => ui::status_badge(Tone::Success, t!("home-available")),
        (true, Activity::Hosting) => ui::status_badge(Tone::Info, t!("home-hosting")),
        (true, Activity::Playing) => ui::status_badge(Tone::Info, t!("home-playing")),
    }
}

pub(super) fn on(msg: Msg) -> Message {
    Message::Home(msg)
}

pub fn activity_text(friend: &Friend) -> &'static str {
    match (friend.online, friend.activity) {
        (false, _) => t!("home-offline"),
        (true, Activity::Idle) => t!("home-available"),
        (true, Activity::Hosting) => t!("home-hosting"),
        (true, Activity::Playing) => t!("home-playing"),
    }
}

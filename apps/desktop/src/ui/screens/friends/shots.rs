use super::Msg;
use crate::ui::app::{App, Message, Page};
use crate::ui::shots::Builder;

fn friends(app: &mut App) {
    crate::ui::screens::home::shots::home(app);
    app.update(Message::Navigate(Page::Friends));
    app.update(Message::Friends(Msg::ToggleOffline));
    app.friends_page.offline_at = None;
    app.page_change = None;
}

fn add_friend(app: &mut App) {
    crate::ui::shots::signed_in(app, Page::Friends);
    app.home.friends_updated = Some(app.now);
    app.update(Message::Friends(Msg::ToggleAdd));
    app.friends_page.add_name = "hugo".to_owned();
    app.friends_page.add_error = Some(t!("error-no-such-user").to_owned());
    app.page_change = None;
}

fn nobody(app: &mut App) {
    crate::ui::screens::home::shots::home_empty(app);
    app.update(Message::Navigate(Page::Friends));
    app.page_change = None;
}

pub(crate) const BUILDERS: &[(&str, Builder)] = &[
    ("07-add-friend", add_friend),
    ("07-friends", friends),
    ("07-friends-empty", nobody),
];

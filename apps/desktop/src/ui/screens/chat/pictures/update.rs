use super::*;

#[derive(Debug, Clone)]
pub enum PictureMsg {
    Attach,
    Paste,
    Pasted(u64, Vec<Offered>),
    NothingToPaste { ticket: u64, late: bool },
    Text { found: Option<String>, late: bool },
    Picked(u64, Vec<Offered>),
    Drag(DropEvent),
    Prepared(u64, Result<Arc<Ready>, LoadError>),
    Detach(u64),
    Posted(u64, Result<ChatImageId, String>),
    Cancelled(ChatImageId, bool),
    Retry(u64),
    Discard(u64),
    InSight(BTreeSet<ChatImageId>),
    Fetch(ChatImageId),
    Blurred(ChatImageId, Still),
    Decoded(ChatImageId, Spot, u32, Option<Still>),
    Missing(ChatImageId, ChatImageState),
    Known(ChatImageId, ChatImageState),
    Reel(ChatImageId, Spot, Option<Frames>),
    Rolled,
    Uploaded(ChatImageId, Option<Large>),
    Open(ChatImageId),
    Step { forward: bool },
    Close,
    Save,
    Saved(bool),
}

pub(in crate::ui::screens::chat) fn update_pictures(app: &mut App, msg: PictureMsg) -> Vec<Effect> {
    match msg {
        PictureMsg::Attach => return pick(app),
        PictureMsg::Paste => return paste(app),
        PictureMsg::Pasted(ticket, offered) => return pasted(app, ticket, offered),
        PictureMsg::NothingToPaste { ticket, late } => return no_picture(app, ticket, late),
        PictureMsg::Text { found, late } => return pasted_text(app, found, late),
        PictureMsg::Picked(ticket, offered) => return picked(app, ticket, offered),
        PictureMsg::Drag(event) => return drag(app, event),
        PictureMsg::Prepared(ticket, ready) => return prepared(app, ticket, ready),
        PictureMsg::Detach(ticket) => return detach(app, ticket),
        PictureMsg::Posted(ticket, result) => return posted(app, ticket, result),
        PictureMsg::Cancelled(id, stopped) => cancelled(app, id, stopped),
        PictureMsg::Retry(ticket) => return retry(app, ticket),
        PictureMsg::Discard(ticket) => return discard(app, ticket),
        PictureMsg::InSight(shown) => app.chat.pictures.show(shown),
        PictureMsg::Fetch(id) => return fetch(app, id),
        PictureMsg::Blurred(id, still) => {
            if let Some(seen) = app.chat.pictures.seen.get_mut(&id) {
                seen.blur = Asked::Here(still);
            }
        }
        PictureMsg::Decoded(id, Spot::Chat, _, still) => app.chat.pictures.develop(id, still),
        PictureMsg::Decoded(id, Spot::Viewer, side, still) => {
            return enlarged(app, id, side, still);
        }
        PictureMsg::Missing(id, state) => missing(app, id, state),
        PictureMsg::Known(id, state) => {
            app.chat.pictures.state(id, &state);
        }
        PictureMsg::Rolled => {}
        PictureMsg::Reel(id, spot, frames) => return rolling(app, id, spot, frames),
        PictureMsg::Uploaded(id, large) => uploaded(app, id, large),
        PictureMsg::Open(id) => return show_large(app, id),
        PictureMsg::Step { forward } => return step(app, forward),
        PictureMsg::Close => app.chat.pictures.viewer = None,
        PictureMsg::Save => return save(app),
        PictureMsg::Saved(ok) => saved(app, ok),
    }
    Vec::new()
}

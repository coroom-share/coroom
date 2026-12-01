use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FriendsAction {
    List,
    Add(String),
    Accept(String),
    Remove(String),
}

pub fn friends(options: &AccountOptions, action: &FriendsAction) -> Result<String, String> {
    let session = session(options)?;
    let api = session.api()?;
    let runtime = runtime()?;
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b.trim());
    match action {
        FriendsAction::List => {
            let list = runtime.block_on(api.friends()).map_err(api_error)?;
            let mut out = Vec::new();
            if list.friends.is_empty() {
                out.push("You have no friends yet: `coroom friends add NAME`.".to_owned());
            } else {
                out.push("Friends:".to_owned());
                for friend in &list.friends {
                    out.push(format!(
                        "  {} {} ({}){}",
                        if friend.online { "●" } else { "○" },
                        friend.username,
                        friend.display_name,
                        if friend.online { " · online" } else { "" }
                    ));
                }
            }
            if !list.incoming.is_empty() {
                out.push("Requests received (`coroom friends accept NAME`):".to_owned());
                for request in &list.incoming {
                    out.push(format!(
                        "  {} ({})",
                        request.user.username, request.user.display_name
                    ));
                }
            }
            if !list.outgoing.is_empty() {
                out.push("Requests sent, pending:".to_owned());
                for request in &list.outgoing {
                    out.push(format!("  {}", request.user.username));
                }
            }
            Ok(out.join("\n"))
        }
        FriendsAction::Add(name) => {
            let result = runtime.block_on(api.add_friend(name)).map_err(api_error)?;
            Ok(if result.accepted {
                format!("{} and you are now friends.", result.user.username)
            } else {
                format!(
                    "Request sent to {}; when they accept it you will be friends.",
                    result.user.username
                )
            })
        }
        FriendsAction::Accept(name) => {
            let list = runtime.block_on(api.friends()).map_err(api_error)?;
            let request = list
                .incoming
                .iter()
                .find(|request| same(&request.user.username, name))
                .ok_or_else(|| format!("you have no request from '{name}'"))?;
            let result = runtime
                .block_on(api.accept_friend(request.id))
                .map_err(api_error)?;
            Ok(format!("{} and you are now friends.", result.user.username))
        }
        FriendsAction::Remove(name) => {
            let list = runtime.block_on(api.friends()).map_err(api_error)?;
            if let Some(friend) = list.friends.iter().find(|f| same(&f.username, name)) {
                runtime
                    .block_on(api.remove_friend(friend.id))
                    .map_err(api_error)?;
                return Ok(format!(
                    "{} is no longer in your friends list.",
                    friend.username
                ));
            }
            let request = list
                .incoming
                .iter()
                .chain(list.outgoing.iter())
                .find(|request| same(&request.user.username, name))
                .ok_or_else(|| {
                    format!("'{name}' is not your friend and has no requests with you")
                })?;
            runtime
                .block_on(api.decline_friend(request.id))
                .map_err(api_error)?;
            Ok(format!("Request with {} withdrawn.", request.user.username))
        }
    }
}

pub fn invite(options: &AccountOptions, name: &str, code: &str) -> Result<String, String> {
    shared::invite(&options.store(), &options.server_options(), name, code)
}

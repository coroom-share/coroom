use super::*;

pub(super) fn private_names(app: &App) -> Vec<(String, String)> {
    let mut names: Vec<(String, String)> = Vec::new();
    let mut add = |name: &str, replacement: &str| {
        let name = name.trim();
        if name.chars().count() >= 2 {
            names.push((name.to_owned(), replacement.to_owned()));
        }
    };
    let me = match side(app) {
        Side::Host => t!("diagnostics-anon-host"),
        Side::Guest | Side::Lobby => t!("diagnostics-anon-guest"),
    };
    let server = t!("diagnostics-anon-server");
    if let Some(account) = &app.account {
        add(&account.display_name, me);
        add(&account.username, me);
        add(&account.device, t!("diagnostics-anon-computer"));
        let host = account.host();
        add(&host, server);
        add(
            host.rsplit_once(':')
                .map_or(host.as_str(), |(name, _)| name),
            server,
        );
    }
    if let Some(guest) = &app.guest {
        if let Some(name) = &guest.host_name {
            add(name, t!("diagnostics-anon-host"));
        }
        for member in &guest.members {
            add(&member.name, t!("diagnostics-anon-participant"));
        }
    }
    for (index, status) in app.diagnostics.host.statuses.iter().enumerate() {
        add(&status.name, &t!("diagnostics-anon-guest-n", n = index + 1));
    }
    if let Some(friends) = app.friends.loaded() {
        let users = friends
            .friends
            .iter()
            .chain(friends.incoming.iter().map(|request| &request.user))
            .chain(friends.outgoing.iter().map(|request| &request.user));
        for user in users {
            add(&user.display_name, t!("diagnostics-anon-friend"));
            add(&user.username, t!("diagnostics-anon-friend"));
        }
    }
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    names
}

pub fn scrub(text: &str, names: &[(String, String)]) -> String {
    let mut text = text.to_owned();
    for (name, replacement) in names {
        text = replace_word(&text, name, replacement);
    }
    let text = scrub_addresses(&text);
    text.split('\n')
        .map(|line| {
            line.split(' ')
                .map(|word| {
                    if ["/home/", "/Users/", "\\Users\\"]
                        .iter()
                        .any(|marker| word.contains(marker))
                    {
                        t!("diagnostics-anon-path")
                    } else {
                        word
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn replace_word(text: &str, name: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut previous: Option<char> = None;
    while !rest.is_empty() {
        let boundary = previous.is_none_or(|c| !c.is_alphanumeric());
        if boundary {
            let mut matched = 0;
            let mut chars = rest.char_indices();
            let mut ok = true;
            for wanted in name.chars() {
                match chars.next() {
                    Some((at, got)) if got.to_lowercase().eq(wanted.to_lowercase()) => {
                        matched = at + got.len_utf8();
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            let after = rest[matched..].chars().next();
            if ok && matched > 0 && after.is_none_or(|c| !c.is_alphanumeric()) {
                out.push_str(replacement);
                previous = rest[..matched].chars().next_back();
                rest = &rest[matched..];
                continue;
            }
        }
        let Some(c) = rest.chars().next() else { break };
        out.push(c);
        previous = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

pub(super) fn address_label(ip: IpAddr) -> &'static str {
    match candidate_class(SocketAddr::new(ip, 0)) {
        CandidateClass::Ipv6Global => t!("diagnostics-anon-ipv6"),
        CandidateClass::Ipv4Public => t!("diagnostics-anon-ipv4"),
        CandidateClass::CarrierNat => t!("diagnostics-anon-cgnat"),
        CandidateClass::Private => t!("diagnostics-anon-private"),
    }
}

pub(super) fn parse_address(run: &str) -> Option<IpAddr> {
    if let Ok(addr) = run.parse::<SocketAddr>() {
        return Some(addr.ip());
    }
    run.trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<IpAddr>()
        .ok()
}

pub fn scrub_addresses(text: &str) -> String {
    let is_address = |c: char| c.is_ascii_hexdigit() || matches!(c, '.' | ':' | '[' | ']');
    let mut out = String::with_capacity(text.len());
    let mut start: Option<usize> = None;
    let flush = |out: &mut String, run: &str| {
        let core = run.trim_matches(['.', ':']);
        let lead = run.len() - run.trim_start_matches(['.', ':']).len();
        let mut tries = vec![(lead, core)];
        if let Some(at) = core.find(':') {
            tries.push((lead + at + 1, core[at + 1..].trim_start_matches(':')));
        }
        let found = tries.into_iter().find_map(|(offset, candidate)| {
            let separators = candidate.matches(['.', ':']).count();
            (candidate.chars().any(|c| c.is_ascii_digit()) && separators >= 2)
                .then(|| parse_address(candidate))
                .flatten()
                .map(|ip| (offset, candidate.len(), ip))
        });
        match found {
            Some((offset, len, ip)) => {
                out.push_str(&run[..offset]);
                out.push_str(address_label(ip));
                out.push_str(&run[offset + len..]);
            }
            None => out.push_str(run),
        }
    };
    for (at, c) in text.char_indices() {
        if is_address(c) {
            start.get_or_insert(at);
            continue;
        }
        if let Some(from) = start.take() {
            flush(&mut out, &text[from..at]);
        }
        out.push(c);
    }
    if let Some(from) = start {
        flush(&mut out, &text[from..]);
    }
    out
}

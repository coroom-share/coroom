use super::*;
use crate::ui::app::tests::app;

fn probe(untrusted: bool) -> ServerProbe {
    ServerProbe {
        name: "coroom-server".into(),
        version: "0.1.0".into(),
        protocol: PROTOCOL_VERSION,
        http3: true,
        udp_reachable: Some(true),
        fingerprint: "ab".repeat(32),
        untrusted: untrusted.then(|| "autofirmado".to_owned()),
    }
}

fn signed_in(app: &mut App, url: &str) {
    app.update(Message::Event(Event::SignedIn(Ok(
        crate::ui::app::AccountInfo {
            server: ServerEntry {
                url: url.into(),
                fingerprint: None,
                tcp_port: None,
                username: None,
            },
            username: "ana".into(),
            display_name: "Ana".into(),
            user_id: 2,
            device: "Laptop".into(),
            fingerprint: "ab".repeat(32),
            avatar: None,
        },
    ))));
}

mod servers;
mod sign_in;

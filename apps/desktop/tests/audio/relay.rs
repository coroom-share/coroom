use coroom_session::Session;

use crate::common::TestServer;
use crate::game::check_game_audio;
use crate::peers::{guest, host};
use crate::support::*;
use crate::voice::voice_round;

#[test]
fn e_relay_carries_game_audio_and_voice() {
    let _serial = serial();
    let server = TestServer::start();
    {
        let mut host_config = server.config();
        host_config.force_relay = true;
        let mut host = host(host_config, true, None, false);
        let code = room_code(&host.session);
        let mut config = server.config();
        config.force_relay = true;
        let mut guest = guest(config, &code, Some(u64::from(FPS) * GAME_SECONDS), None);
        assert!(guest.session.wait(LIMIT), "{}", guest.session.summary());
        assert_eq!(guest.session.end_reason(), None);
        let summary = guest.session.summary();
        guest.session.close();
        assert_eq!(
            summary.link.as_ref().map(|link| link.path.as_str()),
            Some("relay")
        );
        print_audio("guest (relay)", &summary);
        check_game_audio(&guest, &summary, GAME_SECONDS);
        host.session.close();
    }
    voice_round(&server, true, true);
    voice_round(&server, true, false);
    drop(server);
}

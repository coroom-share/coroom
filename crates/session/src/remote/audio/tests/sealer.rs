use std::sync::Arc;

use coroom_audio::SAMPLES_PER_CHANNEL;
use coroom_audio::codec::Profile;
use coroom_transport::crypto::Identity;
use coroom_transport::crypto::sframe::{MEDIA_KEY_LENGTH, MediaError, MediaKey};
use coroom_transport::proto::media::Track;

use super::super::super::Core;
use super::super::sealer::Sealer;
use crate::latency::{AudioTimeline, LatencyLedger};

#[test]
fn a_voice_sealer_made_before_joining_sends_from_the_leaf_learned_later() {
    let core = Core::new(
        crate::Role::Guest,
        Identity::generate().expect("identity"),
        Arc::new(LatencyLedger::default()),
        true,
    );
    let mut sealer = Sealer::new(&core, Profile::Voice, Track::Voice, 32_000).expect("sealer");
    let keys: Vec<(u32, MediaKey)> = [0u32, 2]
        .into_iter()
        .map(|leaf| (leaf, MediaKey::new([leaf as u8 + 1; MEDIA_KEY_LENGTH])))
        .collect();
    assert!(core.install_epoch(1, &keys));
    let channels = usize::from(Profile::Voice.format().channels);
    let pcm = vec![0i16; SAMPLES_PER_CHANNEL * channels];
    let seal = |sealer: &mut Sealer| {
        sealer
            .seal(&pcm, 1, 0, 0, &mut AudioTimeline::default())
            .map(<[u8]>::to_vec)
    };
    assert_eq!(seal(&mut sealer), Err(MediaError::NoOwnLeaf.to_string()));

    core.ring.set_own_leaf(2).expect("own leaf");
    let sealed = seal(&mut sealer).expect("sealed");
    let opened = core.ring.decryptor().decrypt(&sealed).expect("opened");
    assert_eq!(opened.sender_leaf, 2);
    assert_eq!(opened.track, Track::Voice as u8);
}

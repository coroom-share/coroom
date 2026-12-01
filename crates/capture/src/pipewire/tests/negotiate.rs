use pipewire::spa;
use spa::param::video::VideoFormat;
use spa::pod::deserialize::PodDeserializer;
use spa::pod::{Object, Pod, Value};
use spa::utils::Id;

use crate::CaptureOptions;
use crate::pipewire::format::{ModifierOffer, video_format};
use crate::pipewire::negotiate::{Negotiation, negotiate};
use crate::pipewire::params::{fixated_params, has_modifier, serialize};

fn first_object(params: &[Vec<u8>]) -> Object {
    match PodDeserializer::deserialize_from::<Value>(&params[0]) {
        Ok((_, Value::Object(object))) => object,
        other => panic!("not an object: {other:?}"),
    }
}

#[test]
fn dmabuf_negotiation_fixates_a_common_modifier_and_then_asks_for_buffers() {
    let offered = [0x0100_0000_0000_0002u64, 0x0100_0000_0000_0005, 0];
    let answer = |modifiers: &[u64]| {
        serialize(Value::Object(video_format(
            &[VideoFormat::BGRx],
            ModifierOffer::Choice(modifiers),
            60,
        )))
        .unwrap()
    };
    assert_eq!(
        negotiate(
            &first_object(&[answer(&[0x0100_0000_0000_0005, 0])]),
            &offered
        ),
        Negotiation::Fixate {
            modifier: 0x0100_0000_0000_0005
        },
        "the compositor's preferred one, if we offered it"
    );
    assert_eq!(
        negotiate(
            &first_object(&[answer(&[0x77, 0, 0x0100_0000_0000_0002])]),
            &offered
        ),
        Negotiation::Fixate { modifier: 0 },
        "otherwise, the first one of its list that we offered"
    );
    assert_eq!(
        negotiate(&first_object(&[answer(&[0x77, 0x78])]), &offered),
        Negotiation::Shm,
        "with none in common, shared memory instead of DMA-BUF nobody imports"
    );
    let foreign = fixated_params(VideoFormat::BGRx, 0x77, CaptureOptions::default()).unwrap();
    assert_eq!(
        negotiate(&first_object(&foreign), &offered),
        Negotiation::Shm
    );
    assert_eq!(
        negotiate(&first_object(&foreign), &[]),
        Negotiation::Shm,
        "nothing offered, no DMA-BUF"
    );
    let fixated = fixated_params(
        VideoFormat::BGRx,
        0x0100_0000_0000_0005,
        CaptureOptions::default(),
    )
    .unwrap();
    assert_eq!(fixated.len(), 2);
    let pod = Pod::from_bytes(&fixated[0]).unwrap();
    let prop = pod
        .as_object()
        .unwrap()
        .find_prop(Id(spa::sys::SPA_FORMAT_VIDEO_modifier))
        .expect("modifier");
    assert!(prop.flags().contains(spa::pod::PodPropFlags::MANDATORY));
    assert!(
        !prop.flags().contains(spa::pod::PodPropFlags::DONT_FIXATE),
        "fixated: no longer a list"
    );
    assert_eq!(prop.value().get_long(), Ok(0x0100_0000_0000_0005));
    assert_eq!(
        negotiate(&first_object(&fixated), &offered),
        Negotiation::Ready { dmabuf: true }
    );
    assert_eq!(
        negotiate(&first_object(&[fixated[1].clone()]), &offered),
        Negotiation::Ready { dmabuf: false },
        "shared memory: no modifier"
    );
    assert!(!has_modifier(Pod::from_bytes(&fixated[1]).unwrap()));
}

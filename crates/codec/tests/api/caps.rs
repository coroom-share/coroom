use coroom_codec::{Backend, Capabilities, Codec, DecoderBackend};

#[test]
fn the_table_keeps_its_columns_aligned() {
    let caps = Capabilities::with(
        vec![
            (Codec::Av1, Backend::VulkanVideo),
            (Codec::Av1, Backend::Nvenc),
            (Codec::Av1, Backend::Software),
            (Codec::H264, Backend::Software),
        ],
        vec![(Codec::Av1, DecoderBackend::Software)],
    );
    let text = caps.to_string();
    let rows: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.starts_with("Codec"))
        .take(4)
        .collect();
    assert_eq!(rows.len(), 4, "{text}");
    let column = |line: &str| {
        line.char_indices()
            .map(|(i, _)| i)
            .find(|&i| {
                line[i..].starts_with("Decode")
                    || line[i..].starts_with("dav1d")
                    || (line[i..].starts_with('—') && line[..i].ends_with(' '))
            })
            .map(|byte| line[..byte].chars().count())
    };
    let header = column(rows[0]).expect("header");
    for row in &rows[1..] {
        let position = row
            .char_indices()
            .map(|(i, _)| i)
            .filter(|&i| row[..i].ends_with(' ') && !row[i..].starts_with(' '))
            .map(|byte| row[..byte].chars().count())
            .max()
            .expect("last column");
        assert_eq!(position, header, "misaligned row: {row:?} in\n{text}");
    }
}

#[test]
fn probing_never_fails_and_lists_the_software_codecs() {
    let caps = Capabilities::probe();
    eprintln!("{caps}");
    assert!(caps.encoders.contains(&(Codec::H264, Backend::Software)));
    assert!(
        caps.decoders
            .contains(&(Codec::H264, DecoderBackend::Software))
    );
    #[cfg(feature = "ffmpeg")]
    {
        assert!(caps.ffmpeg_version.is_some());
        assert!(
            caps.encoders.contains(&(Codec::Av1, Backend::Software)),
            "{caps}"
        );
        assert!(
            caps.decoders
                .contains(&(Codec::Av1, DecoderBackend::Software)),
            "{caps}"
        );
        assert!(
            caps.decoders
                .contains(&(Codec::Hevc, DecoderBackend::Software)),
            "{caps}"
        );
    }
    assert_eq!(Capabilities::probe(), caps);
}

#[test]
fn entries_are_sorted_by_preference() {
    let caps = Capabilities::with(
        vec![
            (Codec::H264, Backend::Software),
            (Codec::Av1, Backend::Software),
            (Codec::Av1, Backend::Nvenc),
        ],
        vec![(Codec::H264, DecoderBackend::Software)],
    );
    assert_eq!(
        caps.encoders,
        vec![
            (Codec::Av1, Backend::Nvenc),
            (Codec::Av1, Backend::Software),
            (Codec::H264, Backend::Software)
        ]
    );
    assert!(caps.has_hardware());
    let text = caps.to_string();
    assert!(text.contains("NVENC, SVT-AV1"), "{text}");
    assert!(
        Capabilities::openh264_only()
            .to_string()
            .contains("Software only")
    );
}

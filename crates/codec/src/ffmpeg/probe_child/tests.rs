use super::*;

#[test]
fn orders_are_parsed_and_isolation_is_off_until_enabled() {
    assert!(run_order("enc:h264").is_err());
    assert!(run_order("foo:h264:vulkan").is_err());
    assert!(run_order("enc:h264:missing").is_err());
    assert_eq!(
        isolated_encoder_open(Codec::Av1, Backend::VulkanVideo),
        Ok(())
    );
    assert_eq!(
        isolated_decoder_open(Codec::Av1, DecoderBackend::Vulkan),
        Ok(())
    );
}

#![cfg(feature = "ffmpeg")]

mod measure;
mod scene;

use coroom_codec::{Backend, Codec, RateMode};

use measure::run;
use scene::{FPS, PHASE, PHASES};

#[test]
#[ignore = "long measurement with the encoders of this machine"]
fn constant_rate_against_capped_quality() {
    let cap: u32 = std::env::var("RATE_CAP_KBPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_000);
    let seconds = PHASE as f64 / f64::from(FPS);
    println!(
        "Cap {cap} kbit/s, 1080p{FPS}; per phase: kbit/s · largest frame (KB) · luma PSNR · \
         intras and the largest (KB)"
    );
    for (codec, backend) in [
        (Codec::Av1, Backend::Nvenc),
        (Codec::Hevc, Backend::Nvenc),
        (Codec::H264, Backend::Nvenc),
        (Codec::Av1, Backend::Software),
        (Codec::Av1, Backend::VulkanVideo),
        (Codec::Hevc, Backend::VulkanVideo),
        (Codec::H264, Backend::VulkanVideo),
        (Codec::Av1, Backend::Vaapi),
        (Codec::Hevc, Backend::Vaapi),
        (Codec::H264, Backend::Vaapi),
        (Codec::Av1, Backend::Amf),
        (Codec::Av1, Backend::Qsv),
    ] {
        if std::env::var("RATE_ONLY")
            .is_ok_and(|only| !format!("{codec:?}/{backend:?}").contains(&only))
        {
            continue;
        }
        for mode in [RateMode::Constant, RateMode::Capped] {
            match run(codec, backend, mode, cap) {
                Ok((phases, opened)) => {
                    let line: Vec<String> = phases
                        .iter()
                        .zip(PHASES)
                        .map(|(phase, name)| {
                            format!(
                                "{name} {:>6.0} · {:>4.0} · {:>4.1} · {}i {:>3.0}",
                                phase.bytes as f64 * 8.0 / 1000.0 / seconds,
                                phase.largest as f64 / 1000.0,
                                phase.psnr / f64::from(phase.measured.max(1)),
                                phase.intras,
                                phase.largest_intra as f64 / 1000.0
                            )
                        })
                        .collect();
                    let total: u64 = phases.iter().map(|phase| phase.bytes).sum();
                    println!(
                        "{codec:?}/{backend:?} {mode:?}: {} | mean {:.0} kbit/s | {opened}",
                        line.join(" | "),
                        total as f64 * 8.0 / 1000.0 / (seconds * 4.0)
                    );
                }
                Err(err) => println!("{codec:?}/{backend:?} {mode:?}: could not run ({err})"),
            }
        }
    }
}

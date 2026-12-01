use coroom_render::wgpu::{probe_adapter, probe_zero_copy};
use coroom_session::capture::{self as capture, compiled_backends, probe_screen_capture};
use coroom_session::codec::gpu::{GpuInput, zero_copy_disabled};
use coroom_session::codec::select::gpu_input_for;
use coroom_session::codec::{Backend, Capabilities};
use coroom_transport::crypto::{FileStore, KeyringStore};
use coroom_transport::nat::{Mapper, default_route};
use coroom_transport::proto::PROTOCOL_VERSION;

mod sections;
use sections::*;

pub fn report() -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    out.push(format!("Coroom {}", env!("CARGO_PKG_VERSION")));
    out.push(format!(
        "Operating system: {} ({})",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push(format!("Protocol version: {PROTOCOL_VERSION}"));
    let data_dir = crate::remote::default_data_dir();
    out.push(format!("Data directory: {}", data_dir.display()));
    out.push(format!(
        "Log: {} (the previous run in coroom.1.log; send it when asking for help)",
        crate::logging::log_path().display()
    ));
    if !crate::portal::in_flatpak() {
        out.push(if KeyringStore::is_available() {
            "System keyring: available (identity and each server's credentials)".to_owned()
        } else {
            format!(
                "System keyring: not available; the identity goes in {} (permissions 0600)",
                FileStore::new(&data_dir).path().display()
            )
        });
    }
    let backends = compiled_backends()
        .iter()
        .map(|backend| backend.name())
        .collect::<Vec<_>>()
        .join(", ");
    out.push(format!("Compiled capture backends: {backends}"));
    match probe_screen_capture() {
        Ok(Some(status)) => out.push(format!("Screen capture: {status}")),
        Ok(None) => out.push("Screen capture: not compiled into this binary".to_owned()),
        Err(err) => out.push(format!("Screen capture: not available ({err})")),
    }
    match probe_adapter() {
        Ok(adapter) => out.push(format!("Graphics adapter: {adapter}")),
        Err(err) => out.push(format!("Graphics adapter: none ({err})")),
    }
    out.push("Router (opening the UDP port for the direct connection):".to_owned());
    for line in router_report() {
        out.push(format!("  {line}"));
    }
    out.push("Host input:".to_owned());
    for line in coroom_session::input::inject::status() {
        out.push(format!("  {line}"));
    }
    out.push(format!(
        "  gamepad slots: {} (COROOM_MAX_GAMEPADS)",
        coroom_session::input::max_gamepads()
    ));
    let pads = coroom_session::input::gamepad::report();
    if !pads.is_empty() {
        out.push("Guest gamepads (HID interfaces):".to_owned());
        for line in pads {
            out.push(format!("  {line}"));
        }
    }
    out.push("Audio:".to_owned());
    for line in coroom_session::audio::status() {
        out.push(format!("  {line}"));
    }
    match coroom_session::audio::list_devices() {
        Ok(devices) if devices.is_empty() => out.push("  devices: none".to_owned()),
        Ok(devices) => {
            for device in devices {
                let kind = match device.kind {
                    coroom_session::audio::DeviceKind::Source => "microphone",
                    coroom_session::audio::DeviceKind::Sink => "output",
                    coroom_session::audio::DeviceKind::Application => "application",
                };
                out.push(format!(
                    "  {kind}: '{}' — {}{}",
                    device.name,
                    device.description,
                    if device.default { " (default)" } else { "" }
                ));
            }
        }
        Err(err) => out.push(format!("  devices: not available ({err})")),
    }
    if cfg!(target_os = "linux") {
        out.push(match coroom_session::codec::ffmpeg::libva_check() {
            Ok(()) => format!(
                "libva: ≥ {} (works with the VA-API of FFmpeg 8.1)",
                coroom_session::codec::ffmpeg::LIBVA_MIN_VERSION
            ),
            Err(reason) => format!("libva: {reason}; VA-API queda desactivado"),
        });
    }
    out.push("Video codecs (a real probe of each combination):".to_owned());
    let caps = Capabilities::probe();
    for line in caps.to_string().lines() {
        out.push(format!("  {line}"));
    }
    out.push("Zero copy:".to_owned());
    for line in zero_copy_report(&caps) {
        out.push(format!("  {line}"));
    }
    out.push("4:4:4 and HDR10 (from each backend's table):".to_owned());
    let support = crate::ui::backend::video_support(None);
    let list = |items: Vec<String>| {
        if items.is_empty() {
            "none".to_owned()
        } else {
            items.join(", ")
        }
    };
    let names = |codecs: &[coroom_session::codec::Codec]| -> Vec<String> {
        codecs.iter().map(ToString::to_string).collect()
    };
    out.push(format!(
        "  encodes 4:4:4: {}",
        list(support.yuv444.into_iter().map(|(_, label)| label).collect())
    ));
    out.push(format!(
        "  encodes HDR10: {}",
        list(support.hdr10.into_iter().map(|(_, label)| label).collect())
    ));
    out.push(format!(
        "  decodes 4:4:4: {}; HDR10: {}",
        list(names(&support.decode_yuv444)),
        list(names(&support.decode_hdr10))
    ));
    if crate::portal::in_flatpak() {
        out.push(format!(
            "Flatpak: keyring through the Secret portal ({})",
            if crate::portal::seal_key().is_some() {
                "answers"
            } else {
                "no answer: unsealed files are used"
            }
        ));
    }
    Ok(out)
}

use super::*;

#[derive(Debug, Args)]
pub(crate) struct HostArgs {
    #[command(flatten)]
    pub(crate) net: NetArgs,

    #[arg(
        help = "Video source: `screen` (default), `synthetic` or `none` (a voice and chat room)."
    )]
    #[arg(
        long,
        value_enum,
        default_value = "screen",
        hide_default_value = true,
        hide_possible_values = true,
        value_name = "SOURCE"
    )]
    pub(crate) source: HostSourceArg,

    #[arg(help = "Width in pixels (default 1920).")]
    #[arg(long, default_value_t = 1920, hide_default_value = true, value_name = "PIXELS",
          value_parser = clap::value_parser!(u32).range(16..=3840))]
    pub(crate) width: u32,

    #[arg(help = "Height in pixels (default 1080).")]
    #[arg(long, default_value_t = 1080, hide_default_value = true, value_name = "PIXELS",
          value_parser = clap::value_parser!(u32).range(16..=2160))]
    pub(crate) height: u32,

    #[arg(help = "Frames per second (default 60).")]
    #[arg(long, default_value_t = 60, hide_default_value = true, value_name = "FPS",
          value_parser = clap::value_parser!(u32).range(1..=240))]
    pub(crate) fps: u32,

    #[arg(help = "Stop after sending N frames (default: when Enter is pressed).")]
    #[arg(long, value_name = "N")]
    pub(crate) frames: Option<u64>,

    #[arg(
        help = "Codec: `auto` (default, the best one shared with the guests), `av1`, `hevc` or `h264`."
    )]
    #[arg(
        long,
        value_enum,
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true,
        value_name = "CODEC"
    )]
    pub(crate) codec: HostCodecArg,

    #[arg(
        help = "Encoder: `auto` (default), `software`, `vulkan`, `nvenc`, `amf`, `qsv` or `vaapi`."
    )]
    #[arg(
        long,
        value_enum,
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true,
        value_name = "BACKEND"
    )]
    pub(crate) encoder: EncoderArg,

    #[arg(help = "4:4:4 chroma if the encoder and every guest support it.")]
    #[arg(long)]
    pub(crate) yuv444: bool,

    #[arg(
        help = "HDR10 (10 bits, BT.2020 PQ) if the capture, the encoder and every guest support it; otherwise SDR."
    )]
    #[arg(long)]
    pub(crate) hdr: bool,

    #[arg(
        help = "Permissions for each guest who joins: `kbm`, `pad` (first free slot) or `kbm,pad`."
    )]
    #[arg(long, value_name = "PERMISSIONS", value_parser = AutoAllow::parse)]
    pub(crate) auto_allow: Option<AutoAllow>,

    #[arg(
        help = "Guests join muted: no voice permission until you give it (`allow N voice`). By default they join talking."
    )]
    #[arg(long)]
    pub(crate) guests_muted: bool,

    #[arg(
        help = "Windows: guests' gamepads become keys (fixed profile) instead of using the virtual gamepad driver (drivers/windows-vhid)."
    )]
    #[arg(long)]
    pub(crate) gamepad_to_keys: bool,

    #[arg(
        help = "Game audio: `system` (default, what is playing), `none`, `apps-except A,B` or `apps-only A,B` (per-application mix, by key), `app NAME` (Linux, that application's PipeWire node) or `process PID` (Windows, that process and its children)."
    )]
    #[arg(long, num_args = 1..=2, value_names = ["MODE", "NAME"])]
    pub(crate) audio: Option<Vec<String>>,

    #[arg(help = "Talk to the room with the microphone (guests always hear you).")]
    #[arg(long)]
    pub(crate) voice: bool,

    #[arg(help = "Microphone by name (default: the system's; see `coroom doctor`).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) mic: Option<String>,

    #[arg(help = "Output by name for the guests' voices (default: the system's).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) speaker: Option<String>,

    #[arg(help = "Audio packets of 10 ms (default) or 20 ms, if the packet rate is tight.")]
    #[arg(long = "audio-frame-ms", default_value_t = 10, hide_default_value = true,
          value_name = "MS", value_parser = clap::value_parser!(u8).range(10..=20))]
    pub(crate) audio_frame_ms: u8,

    #[arg(help = "Invite this (online) friend as soon as the room exists; can be repeated.")]
    #[arg(long = "invite", value_name = "NAME")]
    pub(crate) invites: Vec<String>,

    #[arg(help = "No keyring: the identity goes to the data directory.")]
    #[arg(long)]
    pub(crate) headless: bool,

    #[arg(help = "Print the final summary as JSON (warnings go to standard error).")]
    #[arg(long)]
    pub(crate) json: bool,
}

pub(crate) fn parse_ptt(name: &str) -> Result<String, String> {
    coroom_session::input::keymap::keycode_from_name(name)
        .map(|_| name.trim().to_owned())
        .ok_or_else(|| format!("unknown key '{name}' (try F12, CapsLock or a letter)"))
}

impl HostArgs {
    pub(crate) fn options(&self) -> Result<HostOptions, String> {
        let game = match &self.audio {
            Some(values) => parse_game_capture(values)?,
            None => HostAudioOptions::default().game,
        };
        Ok(HostOptions {
            net: self.net.options(self.headless),
            source: match self.source {
                HostSourceArg::Synthetic => Source::Synthetic,
                HostSourceArg::Screen => Source::Screen,
                HostSourceArg::None => Source::Nothing,
            },
            share: coroom_session::capture::ShareChoice::default(),
            input_token: coroom_desktop::portal::load_restore_tokens()
                .input()
                .map(str::to_owned),
            video: LoopbackConfig {
                width: self.width,
                height: self.height,
                fps: self.fps,
                bitrate_kbps: coroom_session::remote::UNLIMITED_KBPS,
                frames: self.frames.filter(|n| *n > 0),
                yuv444: self.yuv444,
                hdr: self.hdr,
            },
            codec: self.codec.codec(),
            encoder: self.encoder.backend(),
            auto_allow: self.auto_allow.unwrap_or_default(),
            guests_muted: self.guests_muted,
            gamepad_to_keys: self.gamepad_to_keys,
            audio: HostAudioOptions {
                game,
                voice: self.voice,
                mic: self.mic.clone(),
                speaker: self.speaker.clone(),
                frame_ms: self.audio_frame_ms,
                noise_suppression: true,
                noise_quality: coroom_session::audio::processing::NoiseQuality::default(),
            },
            invites: self.invites.clone(),
        })
    }
}

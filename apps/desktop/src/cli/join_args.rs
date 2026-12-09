use super::*;

#[derive(Debug, Args)]
pub(crate) struct JoinArgs {
    #[command(flatten)]
    pub(crate) net: NetArgs,

    #[arg(help = "Room code (6 characters); without it, wait for invitations from your friends.")]
    #[arg(value_name = "CODE")]
    pub(crate) code: Option<String>,

    #[arg(help = "Without a code: join with the first invitation that arrives, without asking.")]
    #[arg(long)]
    pub(crate) first: bool,

    #[arg(help = "Frames to present; 0 = until closed (default 0 with a window and 600 without).")]
    #[arg(long, value_name = "N")]
    pub(crate) frames: Option<u64>,

    #[arg(
        help = "Decoder: `auto` (default), `software`, `vulkan`, `nvdec`, `d3d12va`, `d3d11va` or `vaapi`."
    )]
    #[arg(
        long,
        value_enum,
        default_value = "auto",
        hide_default_value = true,
        hide_possible_values = true,
        value_name = "BACKEND"
    )]
    pub(crate) decoder: DecoderArg,

    #[arg(help = "Accept 4:4:4 if the host sends it and this computer decodes it.")]
    #[arg(long)]
    pub(crate) yuv444: bool,

    #[arg(help = "Accept HDR10 if the host sends it and this computer decodes it.")]
    #[arg(long)]
    pub(crate) hdr: bool,

    #[arg(help = "No window: null presentation and a summary at the end.")]
    #[arg(long)]
    pub(crate) headless: bool,

    #[arg(
        help = "No window: play this JSON input script (and stop with it if there is no --frames)."
    )]
    #[arg(long, value_name = "FILE", requires = "headless")]
    pub(crate) input_script: Option<PathBuf>,

    #[arg(help = "Start with the game audio muted (`Ctrl+Alt+V` toggles it).")]
    #[arg(long)]
    pub(crate) mute_game: bool,

    #[arg(
        help = "Talk to the room with the microphone, if the host gives you the voice permission (`Ctrl+Alt+M` mutes it)."
    )]
    #[arg(long)]
    pub(crate) voice: bool,

    #[arg(
        help = "Push to talk with this key (`F12`, `CapsLock`, `v`…); without it, voice activation."
    )]
    #[arg(long, value_name = "KEY", requires = "voice", value_parser = parse_ptt)]
    pub(crate) ptt: Option<String>,

    #[arg(help = "Microphone by name (default: the system's; see `coroom doctor`).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) mic: Option<String>,

    #[arg(help = "Audio output by name (default: the system's).")]
    #[arg(long, value_name = "NAME")]
    pub(crate) speaker: Option<String>,

    #[arg(help = "No audio: neither the game nor the voices.")]
    #[arg(long)]
    pub(crate) no_audio: bool,

    #[arg(help = "Print the final summary as JSON (warnings go to standard error).")]
    #[arg(long)]
    pub(crate) json: bool,
}

impl JoinArgs {
    pub(crate) fn options(&self) -> JoinOptions {
        let default = if self.headless && self.input_script.is_none() {
            600
        } else {
            0
        };
        let frames = self.frames.unwrap_or(default);
        JoinOptions {
            net: self.net.options(self.headless),
            code: self
                .code
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_ascii_uppercase(),
            first_invitation: self.first,
            frames: (frames > 0).then_some(frames),
            decoder: self.decoder.backend(),
            input_script: self.input_script.clone(),
            audio: JoinAudioOptions {
                disabled: self.no_audio,
                mute_game: self.mute_game,
                voice: self.voice,
                ptt: self.ptt.clone(),
                mic: self.mic.clone(),
                speaker: self.speaker.clone(),
                noise_suppression: true,
                noise_quality: coroom_session::audio::processing::NoiseQuality::default(),
            },
            yuv444: self.yuv444,
            hdr: self.hdr,
        }
    }
}

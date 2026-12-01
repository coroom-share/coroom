use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SourceArg {
    #[value(help = "Moving synthetic pattern.")]
    Synthetic,
    #[value(help = "Real screen (portal on Linux, primary monitor on Windows).")]
    Screen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum HostSourceArg {
    #[value(help = "Moving synthetic pattern.")]
    Synthetic,
    #[value(help = "Real screen (portal on Linux, primary monitor on Windows).")]
    Screen,
    #[value(help = "Nothing: the room is for voice and chat only.")]
    None,
}

#[derive(Debug, Args)]
pub(crate) struct ProbeArgs {
    #[arg(help = "Video source: `synthetic` (default) or `screen`.")]
    #[arg(
        long,
        value_enum,
        default_value = "synthetic",
        hide_default_value = true,
        hide_possible_values = true,
        value_name = "SOURCE"
    )]
    pub(crate) source: SourceArg,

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

    #[arg(help = "Target bitrate in kbit/s (default 10000).")]
    #[arg(long = "bitrate-kbps", default_value_t = 10_000, hide_default_value = true,
          value_name = "KBIT/S", value_parser = clap::value_parser!(u32).range(100..=500_000))]
    pub(crate) bitrate_kbps: u32,

    #[arg(help = "Frames to present; 0 = until closed (default 0 with a window and 600 without).")]
    #[arg(long, value_name = "N")]
    pub(crate) frames: Option<u64>,

    #[arg(help = "Codec: `h264` (default), `hevc` or `av1`.")]
    #[arg(
        long,
        value_enum,
        default_value = "h264",
        hide_default_value = true,
        hide_possible_values = true,
        value_name = "CODEC"
    )]
    pub(crate) codec: CodecArg,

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

    #[arg(help = "4:4:4 chroma (only with encoders that support it, see `coroom doctor`).")]
    #[arg(long)]
    pub(crate) yuv444: bool,

    #[arg(
        help = "HDR10: floating-point capture (the synthetic one, with the block at 1000 nits), 10 bits and BT.2020 PQ (software AV1 supports it)."
    )]
    #[arg(long)]
    pub(crate) hdr: bool,

    #[arg(help = "No window: null presentation and a results table at the end.")]
    #[arg(long)]
    pub(crate) headless: bool,

    #[arg(help = "Print the final summary as JSON.")]
    #[arg(long)]
    pub(crate) json: bool,
}

impl ProbeArgs {
    pub(crate) fn options(&self) -> ProbeOptions {
        let frames = self.frames.unwrap_or(if self.headless { 600 } else { 0 });
        ProbeOptions {
            source: match self.source {
                SourceArg::Synthetic => Source::Synthetic,
                SourceArg::Screen => Source::Screen,
            },
            config: LoopbackConfig {
                width: self.width,
                height: self.height,
                fps: self.fps,
                bitrate_kbps: self.bitrate_kbps,
                frames: (frames > 0).then_some(frames),
                yuv444: self.yuv444,
                hdr: self.hdr,
            },
            codec: self.codec.codec(),
            encoder: self.encoder.backend(),
            decoder: self.decoder.backend(),
        }
    }
}

pub(crate) fn wait_for_enter(pipeline: &LoopbackPipeline) {
    eprintln!("Press Enter to stop.");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::stdin().lock().read_line(&mut line);
        let _ = tx.send(());
    });
    while rx.try_recv().is_err() {
        if pipeline.wait(std::time::Duration::from_millis(100)) {
            return;
        }
    }
}

pub(crate) fn print_summary(summary: &LatencySummary, json: bool) -> ExitCode {
    if json {
        match serde_json::to_string_pretty(summary) {
            Ok(text) => println!("{text}"),
            Err(err) => {
                eprintln!("error: could not serialize the summary: {err}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        println!("{summary}");
    }
    ExitCode::SUCCESS
}

pub(crate) fn probe(args: &ProbeArgs) -> ExitCode {
    let options = args.options();
    let mode = if args.headless {
        "no window"
    } else {
        "with a window"
    };
    eprintln!("Local latency test ({mode}): {options}");
    let ended = if args.headless {
        Ended::from(run_headless(&options, wait_for_enter))
    } else {
        windowed(Launch::Probe(options))
    };
    report_end(ended, args.json)
}

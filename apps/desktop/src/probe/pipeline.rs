use super::*;

pub fn make_capturer(options: &ProbeOptions) -> Result<Box<dyn Capturer>, String> {
    match options.source {
        Source::Synthetic => Ok(Box::new(SyntheticCapturer::new(
            options.config.width,
            options.config.height,
            options.config.fps,
        ))),
        Source::Screen => capture::screen_capturer_restoring(
            crate::portal::saved_restore_token(capture::ShareKind::Screen),
            crate::portal::restore_token_sink(capture::ShareKind::Screen),
        )
        .map_err(|err| format!("cannot capture the screen: {err}")),
        Source::Nothing => Ok(Box::new(capture::idle::IdleCapturer::new())),
    }
}

pub fn start_pipeline(
    options: &ProbeOptions,
    sink: Box<dyn FrameSink>,
    ledger: Arc<LatencyLedger>,
) -> Result<LoopbackPipeline, String> {
    start_pipeline_with(options, sink, ledger, DecodeOutput::Cpu)
}

pub(crate) fn unavailable(what: &str, codec: Codec, backend: Option<String>) -> String {
    match backend {
        Some(backend) => format!(
            "backend not available: this computer does not {what} {codec} with {backend} (see `coroom doctor`; without a GPU there is only software)"
        ),
        None => format!("this computer does not {what} {codec} (see `coroom doctor`)"),
    }
}

pub fn start_pipeline_with(
    options: &ProbeOptions,
    sink: Box<dyn FrameSink>,
    ledger: Arc<LatencyLedger>,
    output: DecodeOutput,
) -> Result<LoopbackPipeline, String> {
    let codec = options.codec;
    let encoders = EncoderSet::probe()
        .with_calibration_cache(Some(
            crate::remote::default_data_dir().join("calibration.json"),
        ))
        .only_codec(Some(codec))
        .only_backend(options.encoder);
    if encoders.is_empty() {
        return Err(unavailable(
            "encode",
            codec,
            options.encoder.map(|backend| backend.to_string()),
        ));
    }
    let decoders = DecoderSet::probe()
        .only_codec(Some(codec))
        .only_backend(options.decoder)
        .with_output(output);
    if decoders.is_empty() {
        return Err(unavailable(
            "decode",
            codec,
            options.decoder.map(|backend| backend.to_string()),
        ));
    }
    let c = &options.config;
    let (encoder, calibrated) = encoders
        .open_calibrated(&EncoderConfig {
            codec,
            width: c.width,
            height: c.height,
            fps: c.fps,
            bitrate_kbps: c.bitrate_kbps,
            slices: DEFAULT_SLICES,
            format: c.wanted_format(),
        })
        .map_err(|err| format!("could not open the encoder: {err}"))?;
    if let Some(choice) = calibrated {
        tracing::info!(
            backend = %choice.backend,
            p50_ms = choice.p50.as_secs_f64() * 1000.0,
            p95_ms = choice.p95.as_secs_f64() * 1000.0,
            from_cache = choice.from_cache,
            kbit_s = choice.kbit_s,
            "'auto' encoder calibrated"
        );
    }
    let decoder = decoders
        .open_format(codec, c.wanted_format())
        .map_err(|err| format!("could not open the decoder: {err}"))?;
    let capturer = make_capturer(options)?;
    LoopbackPipeline::start(capturer, encoder, decoder, sink, ledger, options.config)
        .map_err(|err| format!("could not start the test: {err}"))
}

pub fn incomplete_presented(ledger: &LatencyLedger) -> usize {
    ledger
        .timelines()
        .iter()
        .filter(|timeline| timeline.at(Stage::Presented).is_some() && !timeline.is_complete())
        .count()
}

pub fn run_headless(
    options: &ProbeOptions,
    until_stopped: impl FnOnce(&LoopbackPipeline),
) -> Result<LatencySummary, String> {
    let ledger = Arc::new(LatencyLedger::new());
    let sink = Box::new(PresenterSink::new(NullPresenter::new()));
    let pipeline = start_pipeline_with(options, sink, ledger, DecodeOutput::Gpu { vulkan: None })?;
    if options.config.frames.is_some() {
        while !pipeline.wait(Duration::from_millis(250)) {}
    } else {
        until_stopped(&pipeline);
    }
    let failure = pipeline.failure();
    let summary = pipeline.stop();
    match failure {
        Some(err) => Err(format!("the test stopped: {err}")),
        None => Ok(summary),
    }
}

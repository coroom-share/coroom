use super::*;

pub(crate) fn run(receiver: Receiver<Request>) {
    use coroom_session::audio::{AudioConfig, AudioFormat, DEVICE_LATENCY, playback_sink};

    let format = AudioFormat::GAME;
    let frame = format.samples_per_frame();
    let channels = usize::from(format.channels.max(1));
    while let Ok(first) = receiver.recv() {
        let device = first.device.clone();
        let config = AudioConfig {
            format,
            device: device.clone(),
            latency: DEVICE_LATENCY,
        };
        let mut sink = match playback_sink(device.as_deref(), format)
            .and_then(|mut sink| sink.start(&config).map(|()| sink))
        {
            Ok(sink) => sink,
            Err(err) => {
                tracing::debug!(error = %err, "a UI sound did not play");
                continue;
            }
        };
        let mut pending: Vec<f32> = first.samples;
        let mut idle_since: Option<Instant> = None;
        let mut out = Vec::with_capacity(frame);
        loop {
            while let Ok(request) = receiver.try_recv() {
                mix(&mut pending, &request.samples);
                idle_since = None;
            }
            if pending.is_empty() {
                let since = *idle_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= IDLE_CLOSE {
                    break;
                }
                match receiver.recv_timeout(format.duration_of(frame)) {
                    Ok(request) => {
                        mix(&mut pending, &request.samples);
                        idle_since = None;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                continue;
            }
            let take = (frame / channels).min(pending.len());
            out.clear();
            out.extend(
                tones::to_i16(&pending[..take], 1.0)
                    .into_iter()
                    .flat_map(|sample| std::iter::repeat_n(sample, channels)),
            );
            out.resize(frame, 0);
            pending.drain(..take);
            if let Err(err) = sink.write(&out) {
                tracing::debug!(error = %err, "a UI sound was cut");
                break;
            }
        }
        sink.stop();
    }
}

pub(crate) fn mix(pending: &mut Vec<f32>, samples: &[f32]) {
    if pending.len() < samples.len() {
        pending.resize(samples.len(), 0.0);
    }
    for (slot, sample) in pending.iter_mut().zip(samples) {
        *slot += sample;
    }
}

use std::sync::atomic::Ordering;

use pipewire as pw;

use super::stream::{Kind, StreamData, cycle_timing};

pub(super) fn process(stream: &pw::stream::Stream, data: &mut StreamData) {
    let timing = cycle_timing(stream);
    match data.kind {
        Kind::Capture { .. } => {
            while let Some(mut buffer) = stream.dequeue_buffer() {
                let datas = buffer.datas_mut();
                let Some(first) = datas.first_mut() else {
                    return;
                };
                let offset = first.chunk().offset() as usize;
                let size = first.chunk().size() as usize;
                let Some(bytes) = first.data() else {
                    return;
                };
                let Some(bytes) = bytes.get(offset..offset + size) else {
                    return;
                };
                let samples = bytes.as_chunks::<2>().0;
                let captured_at = timing.and_then(|(age, delay)| {
                    std::time::Instant::now()
                        .checked_sub(age + delay + data.format.duration_of(samples.len()))
                });
                data.shared.push(
                    data.format,
                    samples.iter().map(|&pair| i16::from_le_bytes(pair)),
                    captured_at,
                );
            }
        }
        Kind::Playback => {
            let Some(mut buffer) = stream.dequeue_buffer() else {
                return;
            };
            let requested = usize::try_from(buffer.requested()).unwrap_or(0);
            let datas = buffer.datas_mut();
            let Some(first) = datas.first_mut() else {
                return;
            };
            let stride = 2 * data.channels;
            let Some(bytes) = first.data() else {
                return;
            };
            let capacity = bytes.len() / stride;
            let frames = if requested == 0 {
                crate::SAMPLES_PER_CHANNEL
            } else {
                requested
            }
            .min(capacity);
            let delay = match timing {
                Some((age, delay)) if !delay.is_zero() => delay.saturating_sub(age),
                _ => data.format.duration_of(frames * data.channels),
            };
            data.shared
                .delay_us
                .store(delay.as_micros() as u64, Ordering::Relaxed);
            let mut written = 0;
            while written < frames {
                let chunk = (frames - written).min(crate::SAMPLES_PER_CHANNEL);
                let wanted = chunk * data.channels;
                let ahead = data.format.duration_of(written * data.channels);
                let scratch = &mut data.scratch[..wanted];
                match &mut data.pull {
                    Some(pull) => pull.fill(scratch, data.channels, delay + ahead),
                    None => data.shared.pop_into(scratch),
                }
                let start = written * stride;
                for (out, sample) in bytes[start..start + wanted * 2]
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(scratch.iter())
                {
                    *out = sample.to_le_bytes();
                }
                written += chunk;
            }
            let chunk = first.chunk_mut();
            *chunk.offset_mut() = 0;
            *chunk.stride_mut() = stride as i32;
            *chunk.size_mut() = (frames * stride) as u32;
        }
    }
}

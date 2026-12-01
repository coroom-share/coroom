use std::fmt;

use super::{AudioSummary, AudioTrack, LatencySummary, SpanStats, Stage, ms};

fn separator(f: &mut fmt::Formatter<'_>, first: &mut bool) -> fmt::Result {
    if !std::mem::replace(first, false) {
        writeln!(f)?;
    }
    Ok(())
}

impl fmt::Display for AudioSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for track in &self.tracks {
            separator(f, &mut first)?;
            let name = match track.track {
                AudioTrack::Game => "Game audio (capture → played)",
                AudioTrack::Voice => "Voice (mouth-to-ear)",
            };
            let c = &track.counters;
            write!(
                f,
                "{name}: p50 {:.1} ms · p95 {:.1} ms ({} frames) · loss {:.1} % · PLC {} · FEC {} \
                 · DRED {} · redundancy {} · late {} · trims {} · stretches {} · jitter target \
                 {:.0} ms (p95 \
                 {:.1} ms)",
                ms(track.total.p50_us),
                ms(track.total.p95_us),
                track.total.samples,
                c.loss_percent(),
                c.concealed
                    .saturating_sub(c.recovered_fec)
                    .saturating_sub(c.recovered_dred),
                c.recovered_fec,
                c.recovered_dred,
                c.recovered_redundant,
                c.late,
                c.trimmed,
                c.stretched,
                c.jitter_target_ms,
                c.jitter_p95_ms
            )?;
            if c.sent > 0 {
                write!(f, " · {} sent", c.sent)?;
            }
            if c.device_underruns + c.device_overruns > 0 {
                write!(
                    f,
                    " · output without audio {} · overruns {}",
                    c.device_underruns, c.device_overruns
                )?;
            }
            for span in &track.spans {
                write!(
                    f,
                    "\n  {:<26} p50 {:>6.2} ms · p95 {:>6.2} ms",
                    format!("{} → {}", span.from.label(), span.to.label()),
                    ms(span.p50_us),
                    ms(span.p95_us)
                )?;
            }
        }
        if let Some(av) = &self.av {
            separator(f, &mut first)?;
            write!(
                f,
                "|A−V|: p50 {:.1} ms · p95 {:.1} ms ({} samples) · offset {:+.1} ms · audio \
                 adjustment {:+} ms",
                av.p50_ms, av.p95_ms, av.samples, av.offset_ms, av.adjust_ms
            )?;
        }
        if !self.status.is_empty() || !self.speaking.is_empty() {
            separator(f, &mut first)?;
            let speaking = if self.speaking.is_empty() {
                "nobody".to_owned()
            } else {
                self.speaking.join(", ")
            };
            write!(f, "Voice: {} · speaking: {speaking}", self.status)?;
        }
        Ok(())
    }
}

fn row(f: &mut fmt::Formatter<'_>, name: &str, s: &SpanStats) -> fmt::Result {
    writeln!(
        f,
        "{:<30} {:>8} {:>9.2} {:>9.2} {:>9.2} {:>9.2}",
        name,
        s.samples,
        ms(s.p50_us),
        ms(s.p95_us),
        ms(s.p99_us),
        ms(s.max_us)
    )
}

impl fmt::Display for LatencySummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{:<30} {:>8} {:>9} {:>9} {:>9} {:>9}",
            "Span", "samples", "p50 (ms)", "p95 (ms)", "p99 (ms)", "max (ms)"
        )?;
        for span in &self.spans {
            row(
                f,
                &format!("{} → {}", span.from.label(), span.to.label()),
                span,
            )?;
        }
        row(f, "Total (capture → presented)", &self.total)?;
        let drops = self
            .drops
            .iter()
            .filter(|drop| drop.stage != Stage::Captured)
            .map(|drop| format!("{} {}", drop.stage.label(), drop.count))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(
            f,
            "Drops: {} ({} of {} captured in total, {:.1} %)",
            drops,
            self.drops_total,
            self.frames_captured,
            self.drop_ratio() * 100.0
        )?;
        write!(
            f,
            "Presented: {} · {:.1} fps · {:.0} kbit/s encoded",
            self.frames_presented, self.fps, self.bitrate_kbps
        )?;
        if let Some(video) = &self.video {
            write!(f, "\nVideo: {video}")?;
        }
        if !self.cpu_copies.is_empty() {
            let stages = self
                .cpu_copies
                .iter()
                .map(|copies| format!("{} {:.1}", copies.stage.label(), copies.per_frame))
                .collect::<Vec<_>>()
                .join(", ");
            write!(
                f,
                "\nCPU copies per frame: {:.1} ({stages})",
                self.cpu_copies_per_frame
            )?;
        }
        for part in [
            self.link.as_ref().map(ToString::to_string),
            self.input.as_ref().map(ToString::to_string),
            self.audio.as_ref().map(ToString::to_string),
        ]
        .into_iter()
        .flatten()
        {
            write!(f, "\n{part}")?;
        }
        Ok(())
    }
}

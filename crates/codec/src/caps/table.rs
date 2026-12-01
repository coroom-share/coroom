use std::fmt;

use super::Capabilities;
use crate::{Codec, decoder_label, encoder_label};

fn join(names: Vec<String>) -> String {
    if names.is_empty() {
        "—".to_owned()
    } else {
        names.join(", ")
    }
}

fn pad(text: &str, width: usize) -> String {
    let mut out = text.to_owned();
    out.extend(std::iter::repeat_n(
        ' ',
        width.saturating_sub(text.chars().count()),
    ));
    out
}

fn lines(f: &mut fmt::Formatter<'_>, title: &str, lines: &[String]) -> fmt::Result {
    if !lines.is_empty() {
        writeln!(f, "{title}")?;
        for line in lines {
            writeln!(f, "  {line}")?;
        }
    }
    Ok(())
}

impl fmt::Display for Capabilities {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.ffmpeg_version, &self.ffmpeg_dir) {
            (Some(version), Some(dir)) => writeln!(f, "FFmpeg {version} (libraries in {dir})")?,
            (Some(version), None) => writeln!(f, "FFmpeg {version}")?,
            _ => writeln!(f, "FFmpeg: not compiled into this binary (OpenH264 only)")?,
        }
        if !self.has_hardware() {
            writeln!(
                f,
                "Software only: no GPU detected or no accelerated codecs."
            )?;
        }
        let rows: Vec<(String, String, String)> = Codec::PREFERENCE
            .into_iter()
            .map(|codec| {
                let encoders = join(
                    self.encoders
                        .iter()
                        .filter(|(c, _)| *c == codec)
                        .map(|(c, b)| encoder_label(*c, *b))
                        .collect(),
                );
                let decoders = join(
                    self.decoders
                        .iter()
                        .filter(|(c, _)| *c == codec)
                        .map(|(c, b)| decoder_label(*c, *b))
                        .collect(),
                );
                (codec.to_string(), encoders, decoders)
            })
            .collect();
        let width = |pick: fn(&(String, String, String)) -> &String, header: &str| {
            rows.iter()
                .map(|row| pick(row).chars().count())
                .chain([header.chars().count()])
                .max()
                .unwrap_or(0)
        };
        let codec_width = width(|row| &row.0, "Codec");
        let encoder_width = width(|row| &row.1, "Encode");
        writeln!(
            f,
            "{} {} Decode",
            pad("Codec", codec_width),
            pad("Encode", encoder_width)
        )?;
        for (codec, encoders, decoders) in &rows {
            writeln!(
                f,
                "{} {} {decoders}",
                pad(codec, codec_width),
                pad(encoders, encoder_width)
            )?;
        }
        let decoders_444: Vec<String> = self
            .decoders_444
            .iter()
            .map(|&(codec, backend)| format!("{codec}/{}", decoder_label(codec, backend)))
            .collect();
        writeln!(f, "Hardware 4:4:4 decoding: {}", join(decoders_444))?;
        lines(
            f,
            "Hardware codecs that do not open on this computer:",
            &self.unavailable,
        )?;
        lines(
            f,
            "Rejected by the image check (they open, but their video comes out damaged):",
            &self.rejected,
        )
    }
}

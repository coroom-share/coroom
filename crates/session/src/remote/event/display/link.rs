use std::fmt;

use super::SessionEvent;

impl SessionEvent {
    pub(super) fn fmt_link(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionEvent::Connected { path, remote } => {
                write!(f, "Connected to the host ({path}, {remote}).")
            }
            SessionEvent::QualityEstimate { rtt_ms, level } => write!(
                f,
                "RTT to the host: {rtt_ms:.1} ms. Expected quality: {level} ({}).",
                level.description()
            ),
            SessionEvent::PortMapping { report } => write!(f, "Router port: {report}."),
            SessionEvent::Candidates {
                guest,
                candidates,
                relay_reason,
            } => {
                let who = guest.map_or_else(
                    || "the host".to_owned(),
                    |guest| format!("guest {}", guest.0),
                );
                write!(f, "Direct connection with {who}:")?;
                if candidates.is_empty() {
                    write!(f, " no addresses to try.")?;
                }
                for candidate in candidates {
                    write!(f, "\n  {candidate}")?;
                }
                if let Some(reason) = relay_reason {
                    write!(f, "\n  Using the relay: {reason}.")?;
                }
                Ok(())
            }
            SessionEvent::LinkProbe {
                guest,
                kbps,
                lost,
                sent,
            } => {
                let who = guest.map_or_else(String::new, |guest| format!(" to guest {}", guest.0));
                write!(
                    f,
                    "The link{who} delivers {:.1} Mbit/s ({lost} of {sent} probe datagrams lost).",
                    f64::from(*kbps) / 1000.0
                )
            }
            SessionEvent::Reconnecting {
                attempt,
                of,
                retry_in,
                reason,
            } => write!(
                f,
                "Connection lost ({reason}). Reconnecting in {:.1} s (attempt {attempt} of {of})…",
                retry_in.as_secs_f64()
            ),
            SessionEvent::Reconnected { path } => {
                write!(f, "Connected to the host again ({path}).")
            }
            SessionEvent::EpochChanged { epoch } => write!(f, "Room keys at MLS epoch {epoch}."),
            SessionEvent::VideoCodec { codec, detail } => write!(f, "Video in {codec} ({detail})."),
            SessionEvent::InputKeyReady { peer } => {
                write!(f, "Pairwise input key ready with peer {peer}.")
            }
            SessionEvent::RelayUnavailable(message) => write!(f, "No relay: {message}."),
            SessionEvent::Warning(message) => write!(f, "Warning: {message}"),
            SessionEvent::Audio(issue) => write!(f, "Warning: {issue}"),
            _ => Ok(()),
        }
    }
}

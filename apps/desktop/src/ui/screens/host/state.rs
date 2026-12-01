use super::*;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub mode: ShareMode,
    pub target: Option<CaptureTarget>,
    pub picked: Option<PickedShare>,
    pub restore_tokens: RestoreTokens,
    pub picking: bool,
    pub options: Option<ShareOptions>,
    pub refreshing: bool,
    pub refreshed_at: Option<Instant>,
    pub audio_open: bool,
    pub invite: BTreeSet<u64>,
    pub friends_at: Option<Instant>,
    pub advanced: bool,
    pub starting: bool,
    pub starting_since: Option<Instant>,
    pub stopping: bool,
    pub error: Option<String>,
    pub room: Option<Room>,
    pub changing_source: bool,
    pub shared: Option<Sharing>,
    pub switching: Option<Sharing>,
    pub join_requests: Vec<JoinRequest>,
    pub handoff: Option<(GuestId, String)>,
    pub handing_over: bool,
    pub moving_to: Option<String>,
    pub takeover: Takeover,
    pub motion: RoomMotion,
    pub alerting: Alerting,
}

impl State {
    pub fn is_open(&self) -> bool {
        self.room.is_some() || self.starting
    }

    pub fn source(&self) -> SourceChoice {
        self.mode.source()
    }

    pub fn preview(&self) -> Option<Arc<VideoFeed>> {
        self.room.as_ref().map(|room| Arc::clone(&room.preview))
    }

    pub fn next_refresh(&self, now: Instant) -> Option<Instant> {
        if self.starting || self.refreshing {
            return None;
        }
        Some(self.refreshed_at.map_or(now, |at| at + REFRESH))
    }

    pub fn refresh_due(&self, now: Instant) -> bool {
        !self.starting && !self.refreshing && self.refreshed_at.is_none_or(|at| now >= at + REFRESH)
    }

    pub fn sharing(&self) -> Sharing {
        Sharing {
            mode: self.mode,
            target: self.target.clone(),
            picked: self.picked.clone(),
        }
    }

    pub fn source_changed(&self) -> bool {
        self.shared
            .as_ref()
            .is_some_and(|shared| !shared.same(&self.sharing()))
    }

    pub(super) fn share_choice(&self) -> ShareChoice {
        ShareChoice {
            kind: self.source().kind(),
            target: self
                .picked
                .as_ref()
                .map(|picked| picked.target.clone())
                .or_else(|| self.target.clone()),
            restore_token: self
                .restore_tokens
                .get(self.source().kind())
                .map(str::to_owned)
                .or_else(|| {
                    self.picked
                        .as_ref()
                        .and_then(|picked| picked.restore_token.clone())
                }),
        }
    }

    pub(super) fn current_options(&self) -> Option<&ShareOptions> {
        self.options
            .as_ref()
            .filter(|options| options.source == self.source())
    }

    pub(super) fn playing(&self) -> Option<&[PlayingApp]> {
        self.current_options()
            .and_then(|options| options.apps.as_ref().ok())
            .map(Vec::as_slice)
    }

    pub(super) fn system_picks(&self) -> bool {
        self.current_options()
            .is_some_and(|options| options.targets.is_empty() && options.targets_error.is_none())
    }

    pub fn audio_rows(&self, excluded: &[RememberedApp]) -> Vec<AudioRow> {
        let playing = self.playing().unwrap_or_default();
        let is_excluded = |key: &str| excluded.iter().any(|app| normalize(&app.key) == key);
        let mut rows: Vec<AudioRow> = playing
            .iter()
            .map(|app| {
                let out = is_excluded(&app.key);
                AudioRow {
                    key: app.key.clone(),
                    name: app.name.clone(),
                    checked: !out,
                    note: if out {
                        t!("host-removed-always")
                    } else {
                        t!("host-playing")
                    },
                }
            })
            .collect();
        rows.extend(
            excluded
                .iter()
                .filter(|app| !playing.iter().any(|p| p.key == normalize(&app.key)))
                .map(|app| AudioRow {
                    key: normalize(&app.key),
                    name: app.name.clone(),
                    checked: false,
                    note: t!("host-removed-always"),
                }),
        );
        rows
    }

    pub fn game_capture(&self, excluded: &[RememberedApp]) -> GameCapture {
        if self.mode == ShareMode::Nothing {
            return GameCapture::None;
        }
        if self.playing().is_none() {
            return GameCapture::System;
        }
        GameCapture::Apps(AppFilter::AllExcept(
            excluded.iter().map(|app| normalize(&app.key)).collect(),
        ))
    }
}

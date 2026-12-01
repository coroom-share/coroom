use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

use coroom_session::account::{self, AccountStorage, ServerOptions, SignedIn};
use coroom_session::lobby;
use coroom_transport::proto::signal::SignalMessage;
use crossbeam_channel::{Receiver, Sender};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use coroom_session::codec::mediacodec::AndroidDecoderInfo;
use coroom_session::input::gamepad::PadKey;
use coroom_session::input::touch::{TouchConfig, TouchMode};

use crate::avatars::AvatarCache;
use crate::events::{self, UiEvent};
use crate::guest::{self, Devices, Guest, JoinRequest};
use crate::sentence::{self, Failure, Sentence};
use crate::store::SealedStore;

const EVENT_QUEUE: usize = 1024;

pub const NOT_SIGNED_IN: &str = "not signed in to any server yet";
pub const NOT_SIGNED_IN_CODE: &str = "not_signed_in";

pub const NOT_IN_ROOM: &str = "you are not in a room";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Lobby {
    stop: Arc<AtomicBool>,
    outbox: mpsc::Sender<SignalMessage>,
    thread: thread::JoinHandle<()>,
}

pub struct App {
    store: SealedStore,
    device: String,
    events: (Sender<UiEvent>, Receiver<UiEvent>),
    lobby: Mutex<Option<Lobby>>,
    devices: Arc<Devices>,
    guest: Mutex<Option<Arc<Guest>>>,
    settings: Mutex<Settings>,
    updates: Arc<crate::update::Updates>,
    probing_protocol: Arc<AtomicBool>,
    protocol_asked: Mutex<Option<String>>,
    room: Mutex<u64>,
}

#[derive(Debug, Clone, Copy)]
struct Settings {
    game_volume: u32,
    join_muted: bool,
}

fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    match host.rsplit_once(':') {
        Some((name, port))
            if !port.is_empty()
                && port.chars().all(|c| c.is_ascii_digit())
                && (!name.contains(':') || name.ends_with(']')) =>
        {
            name.to_owned()
        }
        _ => host.to_owned(),
    }
}

fn signed_in(signed: &SignedIn) -> Value {
    json!({
        "server": signed.credentials.server,
        "username": signed.credentials.username,
        "display_name": signed.credentials.display_name,
        "user_id": signed.credentials.user_id,
        "avatar": signed.avatar,
        "fingerprint": signed.fingerprint,
    })
}

fn push((tx, rx): &(Sender<UiEvent>, Receiver<UiEvent>), event: UiEvent) {
    if let Err(crossbeam_channel::TrySendError::Full(event)) = tx.try_send(event) {
        let _ = rx.try_recv();
        let _ = tx.try_send(event);
    }
}

fn args<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let text = if text.trim().is_empty() { "{}" } else { text };
    serde_json::from_str(text).map_err(|err| format!("invalid arguments: {err}"))
}

impl App {
    pub fn new(store: SealedStore, device: String) -> Self {
        Self {
            store,
            device,
            events: crossbeam_channel::bounded(EVENT_QUEUE),
            lobby: Mutex::new(None),
            devices: Arc::new(Devices::default()),
            guest: Mutex::new(None),
            settings: Mutex::new(Settings {
                game_volume: 100,
                join_muted: false,
            }),
            updates: Arc::new(crate::update::Updates::default()),
            probing_protocol: Arc::new(AtomicBool::new(false)),
            protocol_asked: Mutex::new(None),
            room: Mutex::new(0),
        }
    }

    pub fn emit(&self, event: UiEvent) {
        push(&self.events, event);
    }

    fn room_closed(&self, session: Option<u64>) {
        let mut room = lock(&self.room);
        if session.is_some_and(|session| session != *room) {
            return;
        }
        *room += 1;
        self.updates.set_room_open(false, &self.emitter());
    }

    fn emitter(&self) -> guest::Emit {
        let events = self.events.clone();
        Arc::new(move |event| push(&events, event))
    }

    pub fn updates(&self) -> &Arc<crate::update::Updates> {
        &self.updates
    }

    pub fn next_event(&self, timeout: Duration) -> Option<String> {
        let event = self.events.1.recv_timeout(timeout).ok()?;
        match serde_json::to_string(&event) {
            Ok(json) => Some(json),
            Err(err) => {
                tracing::warn!(error = %err, "event without JSON");
                None
            }
        }
    }

    pub fn call(self: &Arc<Self>, method: &str, args: &str) -> String {
        let result = self.dispatch(method, args);
        let value = match result {
            Ok(ok) => json!({ "ok": ok }),
            Err(failure) if failure.detail == NOT_SIGNED_IN => {
                json!({ "error": failure.sentence, "code": NOT_SIGNED_IN_CODE })
            }
            Err(failure) => {
                tracing::warn!(method, error = %failure, "operation failed");
                json!({ "error": failure.sentence })
            }
        };
        value.to_string()
    }

    fn dispatch(self: &Arc<Self>, method: &str, text: &str) -> Result<Value, Failure> {
        match method {
            "resume" | "sign_in" | "logout" | "probe_server" | "friends" | "request_friend"
            | "accept_request" | "decline_request" | "remove_friend" | "avatar" | "lobby_start"
            | "lobby_stop" | "ask_to_join" => self.call_account(method, text),
            update if update.starts_with("update_") => self.call_update(method, text),
            _ => self.call_room(method, text),
        }
    }

    fn update_state(&self) -> Result<Value, Failure> {
        serde_json::to_value(self.updates.view()).map_err(|err| Failure::unknown(err.to_string()))
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.leave();
        self.stop_lobby();
    }
}

mod args;
mod calls_account;
mod calls_room;
mod calls_update;
mod rooms;
mod waiting;

use args::*;

#[cfg(test)]
mod tests;

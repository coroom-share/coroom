use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Instant;

use coroom_transport::proto::hex;

use super::{
    CHALLENGE_TTL, FAILURE_WINDOW, MAX_AVATAR_CHANGES, MAX_FAILURES, MAX_FRIEND_REQUESTS,
    random_bytes,
};

const MAX_CHALLENGES: usize = 4096;

#[derive(Debug, Clone)]
pub struct PendingChallenge {
    pub user_id: i64,
    pub public_key: [u8; 32],
    pub device_name: String,
    pub challenge: [u8; 32],
    expires: Instant,
}

#[derive(Debug, Default)]
struct Failures(HashMap<String, VecDeque<Instant>>);

impl Failures {
    fn prune(&mut self, now: Instant) {
        self.0.retain(|_, times| {
            while times
                .front()
                .is_some_and(|t| now.duration_since(*t) >= FAILURE_WINDOW)
            {
                times.pop_front();
            }
            !times.is_empty()
        });
    }

    fn count(&self, key: &str) -> usize {
        self.0.get(key).map_or(0, VecDeque::len)
    }

    fn add(&mut self, key: String, now: Instant) {
        self.0.entry(key).or_default().push_back(now);
    }
}

#[derive(Debug, Default)]
pub struct AuthState {
    challenges: Mutex<HashMap<String, PendingChallenge>>,
    failures: Mutex<Failures>,
    actions: Mutex<Failures>,
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    FriendRequest,
    AvatarChange,
}

impl Action {
    fn key(self, user: i64) -> String {
        match self {
            Self::FriendRequest => format!("friend:{user}"),
            Self::AvatarChange => format!("avatar:{user}"),
        }
    }

    fn max(self) -> usize {
        match self {
            Self::FriendRequest => MAX_FRIEND_REQUESTS,
            Self::AvatarChange => MAX_AVATAR_CHANGES,
        }
    }
}

fn account_key(username: &str) -> String {
    format!("account:{}", username.trim().to_ascii_lowercase())
}

fn ip_key(ip: IpAddr) -> String {
    format!("ip:{}", ip.to_canonical())
}

impl AuthState {
    pub fn limited(&self, username: &str, ip: IpAddr) -> bool {
        let Ok(mut failures) = self.failures.lock() else {
            return true;
        };
        failures.prune(Instant::now());
        failures.count(&account_key(username)) >= MAX_FAILURES
            || failures.count(&ip_key(ip)) >= MAX_FAILURES
    }

    pub fn failed(&self, username: &str, ip: IpAddr) {
        if let Ok(mut failures) = self.failures.lock() {
            let now = Instant::now();
            failures.add(account_key(username), now);
            failures.add(ip_key(ip), now);
        }
    }

    pub fn limited_ip(&self, ip: IpAddr) -> bool {
        let Ok(mut failures) = self.failures.lock() else {
            return true;
        };
        failures.prune(Instant::now());
        failures.count(&ip_key(ip)) >= MAX_FAILURES
    }

    pub fn failed_ip(&self, ip: IpAddr) {
        if let Ok(mut failures) = self.failures.lock() {
            failures.add(ip_key(ip), Instant::now());
        }
    }

    pub fn allow(&self, action: Action, user: i64) -> bool {
        let Ok(mut actions) = self.actions.lock() else {
            return false;
        };
        let now = Instant::now();
        actions.prune(now);
        let key = action.key(user);
        if actions.count(&key) >= action.max() {
            return false;
        }
        actions.add(key, now);
        true
    }

    pub fn issue_challenge(
        &self,
        user_id: i64,
        public_key: [u8; 32],
        device_name: String,
    ) -> Option<(String, [u8; 32])> {
        let challenge = random_bytes::<32>()?;
        let id = hex::encode(&random_bytes::<16>()?);
        let mut challenges = self.challenges.lock().ok()?;
        let now = Instant::now();
        challenges.retain(|_, pending| pending.expires > now);
        if challenges.len() >= MAX_CHALLENGES {
            return None;
        }
        challenges.insert(
            id.clone(),
            PendingChallenge {
                user_id,
                public_key,
                device_name,
                challenge,
                expires: now + CHALLENGE_TTL,
            },
        );
        Some((id, challenge))
    }

    pub fn take_challenge(&self, id: &str) -> Option<PendingChallenge> {
        let pending = self.challenges.lock().ok()?.remove(id)?;
        (pending.expires > Instant::now()).then_some(pending)
    }
}

use std::time::Instant;

use coroom_transport::proto::signal::{Activity, OwnRoom};

use super::state::{FailureKey, HubInner, Room, SessionId};
use super::{JOIN_FAILURE_WINDOW, MAX_JOIN_FAILURES};

impl HubInner {
    pub(super) fn is_online(&self, user: i64) -> bool {
        self.online.get(&user).is_some_and(|set| !set.is_empty())
    }

    pub(super) fn sessions_of(&self, user: i64) -> Vec<SessionId> {
        self.online
            .get(&user)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub(super) fn activity_of(&self, user: i64) -> Activity {
        let mut activity = Activity::Idle;
        for room in self.rooms.values() {
            if room.host.account.user == Some(user) {
                return Activity::Hosting;
            }
            if room
                .guests
                .values()
                .any(|member| member.account.user == Some(user))
            {
                activity = Activity::Playing;
            }
        }
        activity
    }

    pub(super) fn hosted_room(&self, user: i64) -> Option<&Room> {
        self.rooms
            .iter()
            .filter(|(_, room)| room.host.account.user == Some(user))
            .max_by_key(|(id, _)| **id)
            .map(|(_, room)| room)
    }

    pub(super) fn own_rooms(&self, user: i64, session: SessionId) -> Vec<OwnRoom> {
        let mut rooms: Vec<(u64, OwnRoom)> = self
            .rooms
            .iter()
            .filter(|(_, room)| {
                room.host.account.user == Some(user) && room.host.session != session
            })
            .map(|(id, room)| {
                (
                    *id,
                    OwnRoom {
                        code: room.code.clone(),
                        device: room.host.account.device.clone(),
                    },
                )
            })
            .collect();
        rooms.sort_unstable_by_key(|(id, _)| *id);
        rooms.into_iter().map(|(_, room)| room).collect()
    }

    pub(super) fn recent_failures(&mut self, key: FailureKey, now: Instant) -> usize {
        let Some(failures) = self.join_failures.get_mut(&key) else {
            return 0;
        };
        while failures
            .front()
            .is_some_and(|at| now.duration_since(*at) >= JOIN_FAILURE_WINDOW)
        {
            failures.pop_front();
        }
        let count = failures.len();
        if count == 0 {
            self.join_failures.remove(&key);
        }
        count
    }

    pub(super) fn note_failure(&mut self, key: FailureKey, now: Instant) {
        let failures = self.join_failures.entry(key).or_default();
        failures.push_back(now);
        while failures.len() > MAX_JOIN_FAILURES {
            failures.pop_front();
        }
    }
}

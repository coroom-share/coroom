use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use tracing::warn;

use crate::clock;
use crate::db::{Db, DbResult};

pub const FLUSH_PERIOD: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
struct Inner {
    month: i64,
    month_total: HashMap<i64, u64>,
    pending: HashMap<(i64, i64), u64>,
}

impl Inner {
    fn roll(&mut self, today: i64) {
        let (first, _) = clock::month_range(today);
        if first != self.month {
            self.month = first;
            self.month_total.clear();
        }
    }
}

fn today() -> i64 {
    clock::day_of(clock::now())
}

#[derive(Debug)]
pub struct Quota {
    db: Db,
    quota_bytes: Option<u64>,
    inner: Mutex<Inner>,
}

impl Quota {
    pub fn new(db: Db, quota_bytes: Option<u64>) -> Self {
        Self {
            db,
            quota_bytes,
            inner: Mutex::new(Inner::default()),
        }
    }

    pub fn quota_bytes(&self) -> Option<u64> {
        self.quota_bytes
    }

    pub async fn load(&self, user: i64) -> DbResult<()> {
        let today = today();
        let loaded = self
            .inner
            .lock()
            .map(|mut inner| {
                inner.roll(today);
                inner.month_total.contains_key(&user)
            })
            .unwrap_or(false);
        if loaded {
            return Ok(());
        }
        let (first, last) = clock::month_range(today);
        let stored = self.db.usage_sum(user, first, last).await?;
        if let Ok(mut inner) = self.inner.lock() {
            inner.roll(today);
            let pending: u64 = inner
                .pending
                .iter()
                .filter(|((u, day), _)| *u == user && (first..=last).contains(day))
                .map(|(_, bytes)| *bytes)
                .sum();
            inner
                .month_total
                .entry(user)
                .or_insert(stored.saturating_add(pending));
        }
        Ok(())
    }

    pub fn month_total(&self, user: i64) -> u64 {
        let today = today();
        self.inner
            .lock()
            .map(|mut inner| {
                inner.roll(today);
                inner.month_total.get(&user).copied().unwrap_or(0)
            })
            .unwrap_or(0)
    }

    pub fn exceeded(&self, user: i64) -> bool {
        self.quota_bytes
            .is_some_and(|quota| self.month_total(user) >= quota)
    }

    pub fn charge(&self, user: i64, bytes: u64) -> bool {
        let today = today();
        let Ok(mut inner) = self.inner.lock() else {
            return true;
        };
        inner.roll(today);
        *inner.pending.entry((user, today)).or_insert(0) += bytes;
        let total = inner.month_total.entry(user).or_insert(0);
        *total = total.saturating_add(bytes);
        self.quota_bytes.is_none_or(|quota| *total < quota)
    }

    pub fn pending_today(&self) -> u64 {
        let today = today();
        self.inner
            .lock()
            .map(|inner| {
                inner
                    .pending
                    .iter()
                    .filter(|((_, day), _)| *day == today)
                    .map(|(_, bytes)| *bytes)
                    .sum()
            })
            .unwrap_or(0)
    }

    pub fn pending_of(&self, user: i64) -> Vec<(i64, u64)> {
        self.inner
            .lock()
            .map(|inner| {
                inner
                    .pending
                    .iter()
                    .filter(|((u, _), _)| *u == user)
                    .map(|((_, day), bytes)| (*day, *bytes))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn pending_between(&self, first: i64, last: i64) -> HashMap<i64, u64> {
        let mut out = HashMap::new();
        if let Ok(inner) = self.inner.lock() {
            for ((user, day), bytes) in &inner.pending {
                if (first..=last).contains(day) {
                    *out.entry(*user).or_insert(0) += *bytes;
                }
            }
        }
        out
    }

    pub async fn flush(&self) {
        let pending: Vec<((i64, i64), u64)> = match self.inner.lock() {
            Ok(mut inner) => inner.pending.drain().collect(),
            Err(_) => return,
        };
        for ((user, day), bytes) in pending {
            if let Err(err) = self.db.add_usage(user, day, bytes).await {
                warn!(error = %err, "could not store the relay usage; retrying later");
                if let Ok(mut inner) = self.inner.lock() {
                    *inner.pending.entry((user, day)).or_insert(0) += bytes;
                }
            }
        }
    }
}

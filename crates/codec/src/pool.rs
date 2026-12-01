use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

pub const POOL_CAPACITY: usize = 4;

pub struct BufferPool {
    free: Mutex<Vec<Vec<u8>>>,
    capacity: usize,
}

impl Default for BufferPool {
    fn default() -> Self {
        Self::new(POOL_CAPACITY)
    }
}

impl fmt::Debug for BufferPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BufferPool")
            .field("free", &self.free_count())
            .field("capacity", &self.capacity)
            .finish()
    }
}

impl PartialEq for BufferPool {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for BufferPool {}

impl BufferPool {
    pub fn new(capacity: usize) -> Self {
        Self {
            free: Mutex::new(Vec::with_capacity(capacity)),
            capacity: capacity.max(1),
        }
    }

    pub fn shared() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn take(&self, len: usize) -> Vec<u8> {
        let reused = {
            let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
            let at = free.iter().position(|buffer| buffer.capacity() >= len);
            at.map(|at| free.swap_remove(at))
        };
        match reused {
            Some(mut buffer) => {
                buffer.resize(len, 0);
                buffer
            }
            None => vec![0u8; len],
        }
    }

    pub fn give(&self, buffer: Vec<u8>) {
        if buffer.capacity() == 0 {
            return;
        }
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        if free.len() >= self.capacity {
            let smallest = free
                .iter()
                .enumerate()
                .min_by_key(|(_, held)| held.capacity())
                .map(|(at, _)| at);
            match smallest {
                Some(at) if free[at].capacity() < buffer.capacity() => {
                    free.swap_remove(at);
                }
                _ => return,
            }
        }
        free.push(buffer);
    }

    pub fn free_count(&self) -> usize {
        self.free
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

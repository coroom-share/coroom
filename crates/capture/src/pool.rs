use std::sync::{Mutex, PoisonError};

use crate::{CapturedFrame, FramePixels};

pub const POOL_CAPACITY: usize = 3;

static POOL: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

pub fn take(len: usize) -> Vec<u8> {
    let reused = {
        let mut free = POOL.lock().unwrap_or_else(PoisonError::into_inner);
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

pub fn give(buffer: Vec<u8>) {
    if buffer.capacity() == 0 {
        return;
    }
    let mut free = POOL.lock().unwrap_or_else(PoisonError::into_inner);
    if free.len() >= POOL_CAPACITY {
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

pub fn recycle_frame(frame: CapturedFrame) {
    if let FramePixels::Bgra { data, .. } | FramePixels::Rgba16F { data, .. } = frame.pixels {
        give(data);
    }
}

pub fn free_count() -> usize {
    POOL.lock().unwrap_or_else(PoisonError::into_inner).len()
}

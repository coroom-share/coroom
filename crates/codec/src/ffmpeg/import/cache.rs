#[cfg(target_os = "linux")]
pub(super) const MAPPED_CACHE: usize = 16;

#[cfg(target_os = "linux")]
pub(super) const MAPPED_IDLE_FRAMES: u64 = 64;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) struct MappedCache<K, V> {
    entries: Vec<(K, V, u64)>,
    capacity: usize,
    idle: u64,
    now: u64,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl<K: PartialEq, V> MappedCache<K, V> {
    pub(super) fn new(capacity: usize, idle: u64) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            capacity,
            idle,
            now: 0,
        }
    }

    pub(super) fn tick(&mut self) {
        self.now += 1;
        let (now, idle) = (self.now, self.idle);
        self.entries
            .retain(|(_, _, last_used)| now.saturating_sub(*last_used) <= idle);
    }

    pub(super) fn get(&mut self, key: &K) -> Option<&V> {
        let now = self.now;
        self.entries
            .iter_mut()
            .find(|(known, _, _)| known == key)
            .map(|(_, value, last_used)| {
                *last_used = now;
                &*value
            })
    }

    pub(super) fn insert(&mut self, key: K, value: V) {
        if self.entries.len() >= self.capacity
            && let Some(oldest) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, (_, _, last_used))| *last_used)
                .map(|(index, _)| index)
        {
            self.entries.swap_remove(oldest);
        }
        self.entries.push((key, value, self.now));
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DmaBufKey {
    planes: Vec<(u64, u32, u32)>,
    modifier: u64,
    fourcc: u32,
    size: (u32, u32),
}

#[cfg(target_os = "linux")]
impl DmaBufKey {
    pub(super) fn of(image: &crate::gpu::DmaBufImage) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let planes = image
            .planes
            .iter()
            .map(|plane| {
                let file = std::fs::File::from(plane.fd.try_clone().ok()?);
                let inode = file.metadata().ok()?.ino();
                (inode != 0).then_some((inode, plane.offset, plane.stride))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            planes,
            modifier: image.modifier,
            fourcc: image.fourcc,
            size: (image.width, image.height),
        })
    }
}

use std::io::IoSliceMut;
use std::net::SocketAddr;

use quinn::udp::RecvMeta;

use super::{HookedSocket, Segment, SegmentHook};

#[derive(Debug)]
pub(super) struct Pending {
    meta: RecvMeta,
    data: Vec<u8>,
}

impl<H: SegmentHook> HookedSocket<H> {
    pub(super) fn filter(
        &self,
        bufs: &mut [IoSliceMut<'_>],
        metas: &mut [RecvMeta],
        count: usize,
    ) -> usize {
        let mut extra: Vec<Pending> = Vec::new();
        let mut any = false;
        for (buf, meta) in bufs.iter_mut().zip(metas.iter_mut()).take(count) {
            if !self.hook.inspects(meta.addr) {
                continue;
            }
            any = true;
            self.filter_one(&mut buf[..meta.len], meta, &mut extra);
        }
        if any {
            self.hook.flush(&self.io);
        }
        if !extra.is_empty()
            && let Ok(mut pending) = self.pending.lock()
        {
            pending.extend(extra);
        }
        count + self.take_pending(&mut bufs[count..], &mut metas[count..])
    }

    fn filter_one(&self, buf: &mut [u8], meta: &mut RecvMeta, extra: &mut Vec<Pending>) {
        let stride = meta.stride.max(1);
        let len = buf.len();
        let mut runs: Vec<(SocketAddr, Vec<(usize, usize)>)> = Vec::new();
        let mut start = 0;
        while start < len {
            let end = (start + stride).min(len);
            let verdict = self
                .hook
                .segment(&self.io, meta.addr, meta.dst_ip, &mut buf[start..end]);
            let (from, skip) = match verdict {
                Segment::Quic => (meta.addr, 0),
                Segment::Consumed => {
                    start = end;
                    continue;
                }
                Segment::Deliver { from, skip } => (from, skip.min(end - start)),
            };
            let piece = (start + skip, end);
            match runs.last_mut() {
                Some((addr, pieces)) if *addr == from => pieces.push(piece),
                _ => runs.push((from, vec![piece])),
            }
            start = end;
        }
        let mut runs = runs.into_iter();
        let Some((addr, pieces)) = runs.next() else {
            meta.len = 0;
            return;
        };
        let new_stride = pieces[0].1 - pieces[0].0;
        let mut written = 0;
        for (from, to) in &pieces {
            buf.copy_within(*from..*to, written);
            written += to - from;
        }
        meta.addr = addr;
        meta.len = written;
        meta.stride = new_stride.max(1);
        for (addr, pieces) in runs {
            let stride = pieces[0].1 - pieces[0].0;
            let mut data = Vec::with_capacity(pieces.iter().map(|(a, b)| b - a).sum());
            for (from, to) in &pieces {
                data.extend_from_slice(&buf[*from..*to]);
            }
            extra.push(Pending {
                meta: RecvMeta {
                    addr,
                    len: data.len(),
                    stride: stride.max(1),
                    ecn: meta.ecn,
                    dst_ip: meta.dst_ip,
                },
                data,
            });
        }
    }

    pub(super) fn take_pending(
        &self,
        bufs: &mut [IoSliceMut<'_>],
        metas: &mut [RecvMeta],
    ) -> usize {
        let Ok(mut pending) = self.pending.lock() else {
            return 0;
        };
        let mut used = 0;
        for (buf, meta) in bufs.iter_mut().zip(metas.iter_mut()) {
            let Some(next) = pending.front() else {
                break;
            };
            if next.data.len() > buf.len() {
                let take = (buf.len() / next.meta.stride).max(1) * next.meta.stride;
                if take > buf.len() {
                    pending.pop_front();
                    continue;
                }
                let Some(front) = pending.front_mut() else {
                    break;
                };
                buf[..take].copy_from_slice(&front.data[..take]);
                front.data.drain(..take);
                front.meta.len = front.data.len();
                *meta = RecvMeta {
                    len: take,
                    ..front.meta
                };
                used += 1;
                continue;
            }
            let Some(next) = pending.pop_front() else {
                break;
            };
            buf[..next.data.len()].copy_from_slice(&next.data);
            *meta = next.meta;
            used += 1;
        }
        used
    }
}

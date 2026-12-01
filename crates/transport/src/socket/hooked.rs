use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::io::{self, IoSliceMut};
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, ready};

use quinn::udp::{RecvMeta, Transmit};
use quinn::{AsyncUdpSocket, UdpPoller};
use tokio::io::Interest;

use coroom_proto::relay::{DATA_HEADER, data_header};

use super::filter::Pending;
use super::{Divert, SegmentHook, UdpIo};

const MAX_GSO_BYTES: usize = 64_000;

pub struct HookedSocket<H> {
    pub(super) io: UdpIo,
    pub(super) hook: Arc<H>,
    pub(super) pending: Mutex<VecDeque<Pending>>,
}

impl<H: SegmentHook> fmt::Debug for HookedSocket<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HookedSocket")
            .field("io", &self.io)
            .field("hook", &self.hook)
            .finish_non_exhaustive()
    }
}

impl<H: SegmentHook> HookedSocket<H> {
    pub fn new(socket: std::net::UdpSocket, hook: Arc<H>) -> io::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            io: UdpIo::new(socket)?,
            hook,
            pending: Mutex::new(VecDeque::new()),
        }))
    }

    pub fn io(&self) -> &UdpIo {
        &self.io
    }

    fn send_diverted(
        &self,
        transmit: &Transmit<'_>,
        relay: SocketAddr,
        peer: u32,
    ) -> io::Result<()> {
        thread_local! {
            static WRAPPED: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let header = data_header(peer);
        let segment = transmit
            .segment_size
            .unwrap_or(transmit.contents.len())
            .max(1);
        let per_send = (MAX_GSO_BYTES / (segment + DATA_HEADER)).max(1);
        WRAPPED.with_borrow_mut(|wrapped| {
            let segments: Vec<&[u8]> = transmit.contents.chunks(segment).collect();
            for chunk in segments.chunks(per_send) {
                wrapped.clear();
                for part in chunk {
                    wrapped.extend_from_slice(&header);
                    wrapped.extend_from_slice(part);
                }
                self.io.send_transmit(&Transmit {
                    destination: self.io.map(relay),
                    ecn: transmit.ecn,
                    contents: wrapped,
                    segment_size: (chunk.len() > 1).then_some(segment + DATA_HEADER),
                    src_ip: transmit.src_ip,
                })?;
            }
            Ok(())
        })
    }
}

impl<H: SegmentHook> AsyncUdpSocket for HookedSocket<H> {
    fn create_io_poller(self: Arc<Self>) -> Pin<Box<dyn UdpPoller>> {
        Box::pin(Poller {
            socket: self,
            future: None,
        })
    }

    fn try_send(&self, transmit: &Transmit<'_>) -> io::Result<()> {
        match self.hook.divert(transmit.destination) {
            Divert::Direct => self.io.send_transmit(transmit),
            Divert::Relay { relay, peer } => self.send_diverted(transmit, relay, peer),
            Divert::Drop => Ok(()),
        }
    }

    fn poll_recv(
        &self,
        cx: &mut Context<'_>,
        bufs: &mut [IoSliceMut<'_>],
        meta: &mut [RecvMeta],
    ) -> Poll<io::Result<usize>> {
        loop {
            let waiting = self.take_pending(bufs, meta);
            if waiting > 0 {
                return Poll::Ready(Ok(waiting));
            }
            ready!(self.io.io.poll_recv_ready(cx))?;
            if let Ok(count) = self.io.io.try_io(Interest::READABLE, || {
                self.io.state.recv((&self.io.io).into(), bufs, meta)
            }) {
                let count = self.filter(bufs, meta, count);
                if meta.iter().take(count).any(|meta| meta.len > 0) {
                    return Poll::Ready(Ok(count));
                }
            }
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.io.io.local_addr()
    }

    fn may_fragment(&self) -> bool {
        self.io.state.may_fragment()
    }

    fn max_transmit_segments(&self) -> usize {
        self.io.state.max_gso_segments()
    }

    fn max_receive_segments(&self) -> usize {
        self.io.state.gro_segments()
    }
}

type Writable = Pin<Box<dyn Future<Output = io::Result<()>> + Send + Sync>>;

struct Poller<H> {
    socket: Arc<HookedSocket<H>>,
    future: Option<Writable>,
}

impl<H> fmt::Debug for Poller<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Poller").finish_non_exhaustive()
    }
}

impl<H: SegmentHook> UdpPoller for Poller<H> {
    fn poll_writable(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let future = this.future.get_or_insert_with(|| {
            let socket = Arc::clone(&this.socket);
            Box::pin(async move { socket.io.io.writable().await })
        });
        let result = ready!(future.as_mut().poll(cx));
        this.future = None;
        Poll::Ready(result)
    }
}

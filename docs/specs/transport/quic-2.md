# coroom-transport: quic

## quic::control

- `ControlStream { sender, receiver }`: greeted control stream; `peer_hello()`, `split()`.
- `ControlSender` (clonable): queue to a task that writes frames in order and finishes the stream
  when all senders drop (`spawn_writer`, also used by `signal`). `send` is non-blocking
  (`Protocol("the control queue is full")` or `Closed`); `send_wait` waits for room.
- `ControlReceiver::recv()`: next message, `None` on orderly close, `Closed` if the stream ends
  mid-frame. Cancel-safe (e.g. in `tokio::select!`).

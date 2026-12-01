# coroom desktop: `doctor`

## overview

`coroom doctor`: the state of the system (protocol, where the identity and credentials are kept,
capture, graphics adapter, input, audio, codecs and the zero-copy path) as text lines for the
terminal and for Settings → Diagnostics in the UI. It holds no secrets and does not identify the
user: it can be pasted when asking for help. Items carry no doc comments: documentation lives in
this spec.

- `report`: the lines of the report. It takes a few seconds: it probes the codecs for real (and
  refreshes the probe cache).
- `router_report` (`sections`): asks the router, without opening any port, whether it answers UPnP
  or NAT-PMP and which external address it gives (the router's WAN; one starting with
  100.64–100.127 means CGNAT), plus the gateway and the adapter's MTU.
- `zero_copy_report` (`sections`): which part of the zero-copy path this computer has: capture
  (PipeWire DMA-BUF with explicit modifiers, WGC D3D11 textures, or only the synthetic source in
  CPU memory), GPU encoders and what each imports, and presentation. `COROOM_ZERO_COPY=0` disables
  it and everything goes through CPU memory.

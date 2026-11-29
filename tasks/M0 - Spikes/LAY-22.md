---
id: LAY-22
title: "Spike: Rust serial streamer against a virtual Marlin and the real MK3S+"
type: spike
status: todo
priority: high
milestone: M0
area: printers
depends_on: [LAY-11]
---
**Time box:** 3 days. **Output:** a finding page under `docs/Architecture/Spikes/`, recorded fixtures, a verdict (works / caveats / no + plan B).

- [ ] Virtual Marlin on a pseudo-terminal (ok, resend, busy, checksum errors, banner on reset)
- [ ] Streamer state machine with line numbers and checksums, property tests
- [ ] Open the port without a DTR reset (Prusa Einsy). Detect a reset by its banner
- [ ] Identity by `/dev/serial/by-id` + `M115`
- [ ] Throughput: lines per second needed vs achieved on dense G-code (no stutter blobs)
- [ ] Priority lane latency for the emergency stop while streaming

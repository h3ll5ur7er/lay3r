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
- [ ] DTR behaviour on Linux: does the first open reset the Einsy? Is HUPCL cleared on close? Detect a reset by its banner
- [ ] Identity by `/dev/serial/by-id` + `M115`
- [ ] Throughput: lines per second needed vs achieved on dense G-code (no stutter blobs)
- [ ] Emergency stop latency measured at the printer while streaming (is `EMERGENCY_PARSER` in the Prusa and Ender firmware?)

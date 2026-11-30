---
id: LAY-24
title: "Spike: deviced IPC protocol and safety envelope"
type: spike
status: review
priority: high
milestone: M0
area: backend
---
**Time box:** 2 days. **Output:** a finding page under `docs/Architecture/Spikes/`, recorded fixtures, a verdict (works / caveats / no + plan B).

- [x] Versioned message protocol, the same over a Unix socket and over mutual TLS (ADR-011)
- [x] Pairing: a one-time code, certificate pinning on both sides
- [x] Artifact cache on the node. Streaming continues while the app is unreachable. Journal replay by sequence number
- [x] Memory budget (< 50 MB RSS): 17 MB on x86 with 4 printers. The Pi measurement is at the hand-off
- [x] Priority lane (emergency stop) under load
- [x] Envelope enforcement: max temperatures, blocked commands, no motion while printing
- [x] Two-tier envelope: root-owned hard limits, tighten-only owner limits (MB-9). Auditing comes with the app's Audit utility
- [x] Reconcile after an app restart while streaming continues

Result: [[Architecture/Spikes/Device-node-link]].

---
id: LAY-24
title: "Spike: deviced IPC protocol and safety envelope"
type: spike
status: todo
priority: high
milestone: M0
area: backend
---
**Time box:** 2 days. **Output:** a finding page under `docs/Architecture/Spikes/`, recorded fixtures, a verdict (works / caveats / no + plan B).

- [ ] Versioned message protocol on a Unix socket, handshake, `SO_PEERCRED`
- [ ] Priority lane (emergency stop) under load
- [ ] Envelope enforcement: max temperatures, blocked commands, no motion while printing
- [ ] Two-tier envelope: root-owned hard limits, tighten-only reload from the app, audited (MB-9)
- [ ] Reconcile after an app restart while streaming continues

---
id: LAY-20
title: "Spike: Bambu LAN control (A1 mini first, then X1C)"
type: spike
status: todo
priority: high
milestone: M0
area: printers
depends_on: [LAY-11]
---
Verify [[Architecture/Printer-protocols]] on real firmware. ADR-013: study the open re-implementations of `bambu_networking` (ClusterM/open-bamboo-networking and forks) as protocol documentation. The protocol study and a fake Bambu broker can be done in the cloud. The real printers need the local machine (hand-off, [[LAY-29]]).

**Time box:** 3 days. **Output:** a finding page under `docs/Architecture/Spikes/`, recorded fixtures, a verdict (works / caveats / no + plan B).

- [x] Protocol notes from the open re-implementations (LAN + cloud), with attribution: [[Architecture/Printer-protocols/Bambu-LAN]]
- [x] Fake Bambu printer (MQTT/TLS) for tests (`tests/bambu_fake.rs`). FTPS comes with the M2 adapter
- [ ] Firmware versions and Developer Mode behaviour (what is refused without it?)
- [x] Cloud MQTT transport: what works without Developer Mode? Control needs Bambu's signing key → monitor-only without Developer Mode (D-10, ADR-013)
- [ ] MQTT over TLS: connect, `pushall`, merge partial reports, sustained rate
- [ ] TLS certificate: CN = serial? Pin and re-check
- [ ] FTPS upload (implicit TLS, port 990): speed, path, clean-up
- [ ] `project_file` start with a sliced 3MF from Orca, AMS mapping
- [ ] Pause, resume, stop, speed levels, `gcode_line` temperature
- [ ] Discovery broadcasts (UDP 2021)
- [ ] Record traffic as fixtures for contract tests

Cloud part done: own MQTT 3.1.1 codec, report merging (`Twin`), `lay3r-probe bambu` (read-only). The real printers are part of the hand-off ([[Development/Hand-off]]).

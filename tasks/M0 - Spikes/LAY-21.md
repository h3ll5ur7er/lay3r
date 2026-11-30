---
id: LAY-21
title: "Spike: OrcaSlicer CLI headless on the Pi 5"
type: spike
status: done
priority: high
milestone: M0
area: slicing
depends_on: [LAY-11]
---
**Time box:** 2 days. **Output:** a finding page under `docs/Architecture/Spikes/`, recorded fixtures, a verdict (works / caveats / no + plan B).

- [ ] ARM64 binary, or build from source on the Pi 5. Size and dependencies
- [ ] CLI: slice an STL/3MF with printer + filament + process profiles, export G-code and a sliced 3MF
- [ ] Timings and peak RAM on 5 golden models (small, typical, large, multi-plate, broken mesh)
- [ ] Does the X1C/A1 mini accept the 3MF? (with [[LAY-20]])
- [ ] Sandbox: own user, no network, memory limit, timeout, kill on cancel
- [ ] Fallback: the same with the PrusaSlicer CLI

> [!NOTE]
> **Abandoned on 2026-11-30:** superseded by ADR-010 (our own Rust slicing core). The OrcaSlicer CLI is only used as a test oracle, see [[LAY-27]].

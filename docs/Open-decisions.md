# Open decisions

Decisions only the owner can make. Each one has the problem, the options, a recommendation and the reasoning. The answers go into ADRs and tasks.

[TOC]

## Open

### D-9 Which Pi becomes the device node? (not blocking yet)

**Problem:** [ADR-011](Architecture/Decisions/ADR-011-Device-node-on-the-network.md) puts `lay3r-deviced` on a small machine next to the printers.

**Options:** (a) **Pi 3 with 64-bit Raspberry Pi OS**: aarch64, 1 GB of RAM, USB 2. (b) Pi 2: armv7, 32-bit only, 1 GB of RAM. (c) The Pi 5 as the node (it has much more headroom than a node needs).

**Recommendation: (a) a Pi 3 with a 64-bit OS.** **Reasoning:** one ARM target (aarch64) for both the Pi 3 and the Pi 5 means one build and one test matrix. A Pi 2 works too (Rust targets armv7 well), but adds a second target for little gain. Keep the Pi 5 as a spare node or an all-in-one fallback (topology B).

### D-10 Bambu: Developer Mode per printer (input needed before the Bambu part of the hand-off)

**Problem:** The protocol study ([[Architecture/Printer-protocols/Bambu-LAN]]) shows that without Developer Mode, every command that *controls* a Bambu printer must be signed with Bambu's own app key. lay3r does not use extracted keys (ADR-013). So, per printer:

| Option | Result |
| --- | --- |
| **Developer Mode on** (with LAN-only mode) | Full control from lay3r. No Bambu cloud or Handy for that printer |
| Developer Mode off | lay3r shows status, temperatures and progress (monitor-only). Bambu Studio still starts the prints |

**Recommendation:** as in D-3: **the A1 mini with Developer Mode first**, while the X1C stays monitor-only until M2's soak test passes. **Reasoning:** the risk stays on the smaller printer, and you keep your current X1C workflow.

## Decided (2026-11-30)

| # | Question | Answer | Consequence |
| --- | --- | --- | --- |
| D-1 | Firmware of the Ender and the Prusa | **Stock** on both. The Ender has a Micro Swiss direct drive, a hardened steel nozzle and a bed levelling sensor | Both printers use the **Marlin serial adapter**. No Moonraker adapter (the task is closed). The stock Creality firmware probably lacks `EMERGENCY_PARSER` and `ADVANCED_OK`, so the adapter must work without them. The exact `M115` readings come with the hand-off |
| D-2 | Slicer | **No standalone CLI. A Rust core in-app** | [ADR-010](Architecture/Decisions/ADR-010-Native-Rust-slicing-core.md): our own `lay3r-slicer`, built incrementally. OrcaSlicer is only a test oracle |
| D-3 | Bambu communication | **Re-implement it from the open forks** | [ADR-013](Architecture/Decisions/ADR-013-Bambu-protocol-from-open-reimplementations.md). LAN first, cloud MQTT optional |
| D-4 | Access to the real hardware | Switch to a local machine after M1, or earlier when blocked | Work continues in the cloud. **When blocked by hardware, a hand-off document is written** and the owner sets up the local machine |
| D-5 | Server | Pi 5 (8 GB, no NVMe), or **a Proxmox VM + a thin Pi node** | [ADR-011](Architecture/Decisions/ADR-011-Device-node-on-the-network.md): topology A (VM + node) recommended |
| D-6 | Design direction | **"Basement" approved** | M1 builds on the mockups |
| D-7 | Repetier in parallel | **No** | Printers move to lay3r directly in M2 |
| D-8 | Licence | **AGPL** if it lets us use Orca as a reference | [ADR-012](Architecture/Decisions/ADR-012-Licence-AGPL.md): AGPL-3.0-or-later |

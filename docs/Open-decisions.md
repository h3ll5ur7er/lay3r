# Open decisions

Decisions only the owner can make. Each one has the problem, the options that make sense, a recommendation and the reasoning. Answers go into the ADRs and the tasks. Tracked as [[LAY-11]].

[TOC]

## D-1 What runs on the Ender 5 Pro, and on the Prusa? (blocks [[LAY-25]])

**Problem:** "Heavily modded" can mean Marlin 2.x (USB serial, like the Prusa) or Klipper (Moonraker HTTP API, often on its own Pi). The adapter, the delivery strategy and the Cynefin domain depend on it. The Prusa's firmware version decides whether `M155` auto-report is available.

**Options:** (a) Marlin 2.x → serial adapter, shared with the Prusa. (b) Klipper + Moonraker → Moonraker adapter, and lay3r becomes a Moonraker client. (c) Something else (RepRapFirmware, …).

**Recommendation:** just tell us what it runs, plus the board and the Prusa's firmware version (`M115` output from Repetier's console is perfect). If it is Marlin, **no change is needed**: two printers on one adapter is the cheapest path.

## D-2 Which slicing engine? (ADR-003, [[LAY-21]])

**Problem:** We do not write a slicer. Which CLI do we wrap first?

| Option | For | Against |
| --- | --- | --- |
| **OrcaSlicer CLI** | Profiles for all four printers. Writes the sliced 3MF the Bambu printers expect. Close to what Bambu Studio users know | CLI stability across versions. ARM64 Linux builds to verify |
| PrusaSlicer CLI | Very stable CLI, official ARM64 builds | No Bambu 3MF output, Bambu profiles are third-party. Bambu jobs would need their own path |
| Both from the start | Best coverage | Twice the adapter and profile work in M2 (YAGNI) |

**Recommendation: OrcaSlicer CLI**, with PrusaSlicer as the documented fallback adapter. **Reasoning:** one engine covers all four printers and the Bambu 3MF format, which halves the profile and testing work. The `SlicingEngine` seam keeps switching cheap if the M0 spike disappoints (Ri test T-03 survives).

## D-3 Bambu: LAN-only with Developer Mode? (blocks [[LAY-20]] and M2 for the X1C and the A1 mini)

**Problem:** Current Bambu firmware accepts print commands from third-party software only in **LAN-only mode with Developer Mode on**. That turns off Bambu cloud, Bambu Handy and remote access through Bambu's servers for that printer.

| Option | Result |
| --- | --- |
| **Developer Mode on both** | Full control from lay3r. No Bambu cloud or Handy, and lay3r (over your VPN) replaces them |
| Developer Mode on the A1 mini only, at first | The A1 mini is the probe. The X1C stays on cloud with Bambu Studio until lay3r has proven itself |
| Monitor-only for both | lay3r shows status, but Bambu Studio still sends the jobs. The workflow problem stays half-solved |
| Stay on old firmware | ⚠️ No security fixes. Not recommended |

**Recommendation: the A1 mini first, then the X1C after M2's soak test.** **Reasoning:** it makes the risky part (Complex domain, [[Architecture/Cynefin]]) a safe-to-fail probe. The X1C, your most capable printer, keeps its current workflow until lay3r has earned trust. The architecture supports both states per printer (capability set).

## D-4 How do we test against your real printers?

**Problem:** This development environment runs in the cloud. It cannot reach USB ports or your LAN. The M0 spikes and M2 need the real hardware.

| Option | How |
| --- | --- |
| **Remote Control on the basement machine** | You run Claude Code with Remote Control on the Pi or desktop that has the printers. I attach to a folder there and run spikes and tests directly, and you approve each attach |
| You run the spike binaries | I build `lay3r-spike` binaries with clear instructions. You run them and send back the logs (the recorded traffic is useful for contract tests anyway) |
| SSH or VPN into the server | Not available from this environment without more set-up. Not recommended |

**Recommendation: Remote Control on the basement machine**, with option 2 as the fallback. **Reasoning:** spikes are fast feedback loops, and a human relaying logs makes them slow. You still approve every attach.

## D-5 Pi 5 or the old desktop as the server?

**Problem:** Slicing is CPU- and RAM-heavy. Streaming G-code needs a calm, always-on machine.

**Options:** (a) **Pi 5 (8 GB) with NVMe storage**: silent, cheap to run, ARM64 (the slicer build needs verifying). (b) The old desktop: fast slicing on x86 where every slicer exists, but noisy and power-hungry when always on. (c) Pi for printers and streaming, plus the desktop as an optional slicing worker (V-05).

**Recommendation: (a) now, with (c) possible later.** **Reasoning:** the device host must be always on, and a Pi does that best. NVMe removes the SD-card risk (S-08). If the M0 spike shows slicing is too slow or Orca does not run on ARM64, the RemoteWorker adapter moves slicing to the desktop without changing the design. Which Pi 5 RAM size do you have?

## D-6 The design direction (see [[Design/Mockups]])

**Problem:** The look and feel is a big part of "use it every day".

**Options:** (a) **"Basement" as the default**: warm graphite dark theme, one hot-orange accent, Instrument Serif for display, layer-fill progress. The light "Studio" theme is available. (b) Light by default. (c) A different direction (please describe what you like or dislike).

**Recommendation: (a).** **Reasoning:** the workshop is in a basement, the app is often glanced at on a phone in the evening, and dark keeps the filament colours vivid. Please mark anything that feels off. The M1 clickable mock is the place to iterate.

## D-7 Running Repetier Server in parallel during the migration

**Problem:** A serial port can only be owned by one program. lay3r and Repetier cannot both talk to the same printer.

**Recommendation:** in M2, move **the Ender first** (after D-1), keep the Prusa on Repetier until the 24-hour soak test passes, then move it. Bambu Studio keeps working for the X1C under D-3. **Reasoning:** you always have a working fallback.

## D-8 Licence of lay3r

**Options:** MIT/Apache-2.0 (permissive, Rust convention), AGPL-3.0 (copyleft, same family as the slicers), or private.

**Recommendation: MIT OR Apache-2.0** if you plan to publish it, private otherwise. **Reasoning:** the slicer is a separate process (ADR-003), so the slicer's AGPL does not force lay3r's licence. A permissive licence keeps options open. Not urgent: it only matters before publishing.

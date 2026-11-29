# Roadmap

Each milestone is an epic folder in `tasks/`, and each task has a `milestone` field. Work stops at the end of every milestone for the owner's review.

[TOC]

## P1: Phase 1, architecture and design ✅ (in review)

Brainstorm, user stories, volatilities, iDesign architecture, residuality (Ri +0.76), Cynefin, call chains, STRIDE, mockups, coding guidelines. Tasks [[LAY-1]] to [[LAY-12]].

**Exit:** the owner has reviewed the architecture and the mockups and answered [[Open decisions]] D-1 to D-6.

## M0: Spikes and de-risking

Probe the *Complex* and risky parts before building on them. Each spike is time-boxed, produces a written finding in the wiki and recorded fixtures, and may change the architecture (v6).

| Task | Spike | Risk it retires |
| --- | --- | --- |
| [[LAY-20]] | Bambu LAN control on the A1 mini (and the X1C): Developer Mode, MQTT, FTPS, `project_file`, TLS pinning, recorded traffic | S-01, S-02, H-09/H-10 |
| [[LAY-21]] | OrcaSlicer CLI headless on the Pi 5 (ARM64): build or binary, timings, RAM, Bambu 3MF validity, sandbox | S-11 to S-13, H-07 |
| [[LAY-22]] | Rust serial streamer: virtual Marlin simulator + the real MK3S+ (DTR, resend, `busy`, throughput) | S-03 to S-05, H-12 |
| [[LAY-23]] | Browser: three.js plate editor + G-code preview of 100 MB in a worker, on a phone | S-34, UX |
| [[LAY-24]] | deviced IPC protocol: priority lane for the emergency stop, envelope enforcement, `SO_PEERCRED` | S-06, MB-8, H-08 |
| [[LAY-25]] | The Ender's firmware path (after D-1) | Disorder → a known domain |
| [[LAY-26]] | Profile import: Bambu Studio and PrusaSlicer bundles → Orca dialect, the "not mapped" report | ProfileEngine (Complex) |

**Exit:** every spike has a verdict (works / works with caveats / does not work, plus the plan B). Residuality round 2 is done. The skeleton workspace builds.

## M1: Clickable mock and proof of concept

The real Angular app against **simulated** printers and a fake slicing engine. The owner uses it for a week before real printers are connected (Cynefin probe for the UX).

[[LAY-30]] Rust workspace skeleton, call-rule check, OpenAPI. [[LAY-31]] Angular workspace and design system. [[LAY-32]] Workshop dashboard with the bed-clear gate. [[LAY-33]] Prepare (upload, plate). [[LAY-34]] Slice (fake) + preview. [[LAY-35]] Start sheet. [[LAY-36]] Printer detail. [[LAY-37]] Simulated fleet in deviced. [[LAY-38]] A week of usability use.

**Exit:** all the M1 user stories can be clicked end to end against simulators, with Playwright e2e tests and screenshots.

## M2: Integrated with real printers

[[LAY-40]] Serial adapter (Marlin/Prusa). [[LAY-41]] Bambu adapter. [[LAY-42]] Orca SlicingEngine adapter. [[LAY-43]] Profiles and import. [[LAY-44]] Accounts, roles, audit. [[LAY-45]] Notifications and the inbox. [[LAY-46]] OctoPrint-compatible upload. [[LAY-47]] Backup and restore. [[LAY-48]] Installer for the Pi. [[LAY-49]] 24-hour soak test. [[LAY-50]] Moonraker adapter (only if D-1 says Klipper).

**Exit:** Repetier Server and Bambu Studio are no longer needed day to day. The soak test lost 0 prints.

## M3: Advanced, optional features

[[LAY-60]] Filament library. [[LAY-61]] Camera live view. [[LAY-62]] AI failure detection. [[LAY-63]] Timelapse. [[LAY-64]] Browser CAD. [[LAY-65]] Tauri desktop. [[LAY-66]] Smart plugs. [[LAY-67]] Scheduling windows. [[LAY-68]] Spoolman / Home Assistant.

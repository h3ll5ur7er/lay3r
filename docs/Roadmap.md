# Roadmap

Each milestone is an epic folder in `tasks/`, and each task has a `milestone` field. Work stops at the end of every milestone for the owner's review.

[TOC]

## P1: Phase 1, architecture and design ✅

Brainstorm, user stories, volatilities, iDesign architecture, residuality (Ri +0.76), Cynefin, call chains, STRIDE, mockups, coding guidelines. Tasks [[LAY-1]] to [[LAY-12]].

Reviewed, and the decisions were taken on 2026-11-30 (iteration v6).

## M0: Spikes and de-risking

Probe the *Complex* and risky parts before building on them. Each spike is time-boxed, produces a written finding in the wiki and recorded fixtures, and may change the architecture (v6).

| Task | Spike | Where | Risk it retires |
| --- | --- | --- | --- |
| [[LAY-27]] | **Native Rust slicing core**: a vertical slice from STL to validated G-code, benchmarks | cloud | ADR-010, S-54 to S-56 |
| [[LAY-22]] | Rust serial streamer: virtual Marlin simulator, then the real MK3S+ and Ender (DTR, resend, `busy`, throughput) | cloud → local | S-03 to S-05, H-12 |
| [[LAY-24]] | deviced protocol: mutual TLS pairing, artifact cache, journal replay, priority lane, envelope | cloud | S-06, S-49, S-50, S-53, MB-8, H-08 |
| [[LAY-23]] | Browser: three.js plate editor + G-code preview of 100 MB in a worker, on a phone | cloud | S-34, UX |
| [[LAY-20]] | Bambu: protocol study from the open re-implementations, a fake broker, then the real A1 mini and X1C | cloud → local | S-01, S-02, S-57, H-09/H-10 |
| [[LAY-26]] | Profiles: vendor profiles for the four printers, import from Bambu Studio and PrusaSlicer | cloud | ProfileEngine (Complex) |
| [[LAY-29]] | **Hand-off** to the local machine when blocked by hardware (D-4) | – | – |

LAY-21 (OrcaSlicer CLI) and LAY-25 (Ender firmware) were closed by the decisions.

**Exit:** every spike has a verdict (works / works with caveats / does not work, plus the plan B). Residuality round 2 is done. The skeleton workspace builds.

## M1: Clickable mock and proof of concept

The real Angular app against **simulated** printers and a fake slicing engine. The owner uses it for a week before real printers are connected (Cynefin probe for the UX).

[[LAY-30]] Rust workspace skeleton, call-rule check, OpenAPI. [[LAY-31]] Angular workspace and design system. [[LAY-32]] Workshop dashboard with the bed-clear gate. [[LAY-33]] Prepare (upload, plate). [[LAY-34]] Slice (fake) + preview. [[LAY-35]] Start sheet. [[LAY-36]] Printer detail. [[LAY-37]] Simulated fleet in deviced. [[LAY-38]] A week of usability use.

**Exit:** all the M1 user stories can be clicked end to end against simulators, with Playwright e2e tests and screenshots.

## M2: Integrated with real printers

[[LAY-40]] Serial adapter (Marlin/Prusa). [[LAY-41]] Bambu adapter. [[LAY-42]] Native slicing core, stage 1. [[LAY-43]] Profiles and import. [[LAY-44]] Accounts, roles, audit. [[LAY-45]] Notifications and the inbox. [[LAY-46]] OctoPrint-compatible upload. [[LAY-47]] Backup and restore. [[LAY-48]] Installer for the Pi. [[LAY-49]] 24-hour soak test. ([[LAY-50]] Moonraker was closed, not needed.)

**Exit:** Repetier Server and Bambu Studio are no longer needed day to day. The soak test lost 0 prints.

## M3: Advanced, optional features

[[LAY-60]] Filament library. [[LAY-61]] Camera live view. [[LAY-62]] AI failure detection. [[LAY-63]] Timelapse. [[LAY-64]] Browser CAD. [[LAY-65]] Tauri desktop. [[LAY-66]] Smart plugs. [[LAY-67]] Scheduling windows. [[LAY-68]] Spoolman / Home Assistant.

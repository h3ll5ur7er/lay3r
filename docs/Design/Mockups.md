# Mockups

High-fidelity static mockups, made before any code, to find blind spots in the architecture and the UX ([[Architecture/Cynefin]]: the UX is *Complex*, so we probe). Sources are in `design/mockups/`. The vector art is generated from real procedural meshes by `design/mockups/tools/gen_art.py`, and the screenshots by `node design/mockups/tools/screenshot.js docs/images/mockups 2`.

[TOC]

## Workshop: the home screen

![Workshop, dark](../images/mockups/workshop.webp)

Four printers in four states: printing over LAN, printing by host streaming, **done and waiting for the bed to be cleared**, and ready. Progress is the object itself. "Needs you" collects everything that waits for a human.

![Workshop, light](../images/mockups/workshop-light.webp)

## Prepare

![Prepare](../images/mockups/prepare.webp)

Plate tabs for multi-plate 3MF files. Tools on the left with keyboard shortcuts. The right panel holds only the decisions most prints need: printer, filament (straight from the AMS), quality, infill and walls, supports, brim. "Also fits" shows that lay3r re-slices for other printers automatically.

## Preview

![Preview](../images/mockups/preview-sheet0.webp)

The G-code layer view with a layer slider and feature colours. "Where the time goes" and the **artifact fingerprint** explain what was produced and where it may go.

## Start: where should it print?

![Start sheet](../images/mockups/preview.webp)

The safety gate in practice: printers ranked by when the job would be done, honest re-slice costs, and a checklist where the human promise ("I'll confirm the bed is clear") sits next to the machine checks (filament, fingerprint).

## Printer

![Printer detail](../images/mockups/printer.webp)

The **live layer** comes from the G-code and the printer's position, so it needs no camera. Temperatures are shown with their history, and tuning stays within the printer's limits. **Stop job** and **Emergency stop** are separate, deliberate buttons.

## Add a printer

![Onboarding](../images/mockups/onboarding.webp)

Discovery on the LAN and USB. The access code is entered as digit boxes. lay3r explains in plain words what it found, such as "Developer mode is off", and adds the printer **monitor-only** instead of failing.

## Filament library (M3)

![Filament](../images/mockups/filament.webp)

## Phone

![Phone](../images/mockups/mobile.webp)

The PWA as a printer remote: the "done" toast carries the one action that matters, and the upload button sits in the middle of the tab bar.

## Blind spots found by the mockups

Drawing real screens with real data raised questions the architecture had not answered. Each one became a change in iteration 5 ([[Architecture/Iterations]]):

| # | Seen in | Blind spot | Change |
| --- | --- | --- | --- |
| MB-1 | Workshop, Prepare, Start | Every screen shows **loaded material** per printer and AMS slot, long before the filament library (M3) exists | FleetManager owns `LoadedMaterial` (type, colour, name, price per kg) from M1. Bambu fills it from the AMS report, serial printers by hand. In M3 it links to a spool |
| MB-2 | Start, Prepare "Also fits" | Users choose *intent* (Standard quality, 15 % infill), not a printer-specific profile. Re-slicing for another printer must keep the intent | A printer-agnostic **`PrintIntent`** in `contracts`. ProfileEngine resolves intent + printer + filament. PrintManager gets `Retarget` |
| MB-3 | Start ("fastest") | Ranking printers needs time until free + re-slice time + print time | `SchedulingEngine.Rank` is used by the UI, not only by the queue |
| MB-4 | Printer: live layer | The nozzle position is known for serial printers (line number) but **not reported by Bambu** | A `ReportsPosition` capability. Without it, the live layer shows the layer's progress estimated by time and labels it as estimated. `ToolpathEngine.LayerGeometry` serves layers on demand |
| MB-5 | Printer: events | A job timeline needs persisted milestones (layer changes, pauses, speed changes, who confirmed the bed) | `JobAccess` stores job events. Telemetry milestones are sampled, not every fact |
| MB-6 | Workshop "Needs you", phone inbox | The attention items are a *model*: raised, acknowledged, resolved, with an action | An **attention inbox** owned by SystemManager. Producers publish `AttentionNeeded` / `AttentionResolved` |
| MB-7 | Onboarding | "Monitor only" is too coarse. The UI shows individual abilities | `Capabilities` becomes a **set** of flags |
| MB-8 | Printer header | **Emergency stop must not wait** behind the streaming buffer in deviced | A **priority lane** in deviced, and a separate `EmergencyStop` verb. Latency is measured *at the printer* while streaming. Marlin needs `EMERGENCY_PARSER` for an immediate `M112`, which is checked at onboarding |
| MB-9 | Onboarding | Safety limits are visible and editable, but who may change them, and when do they take effect? | Two tiers. **Hard limits** live in deviced's root-owned config and cannot be changed from the app. The owner may only **tighten** them in the UI: confirmed, atomically reloaded, audited (STRIDE H-08 E) |
| MB-10 | Preview "€ 0.91" | Cost needs a price before the filament library exists | A price per kg on `LoadedMaterial` and on the filament profile |
| MB-11 | Workshop "queue runs until 02:10" | Needs a forecast across all printers | `SchedulingEngine.Forecast` |
| MB-12 | Instrument Serif "A1" | The display font misreads digits | Design rule: no display font for identifiers |

## How to judge them

Open `design/mockups/index.html` locally. Questions for the owner are in [[Open decisions]] (D-6).

# Cynefin

Each service is placed in a Cynefin domain, using Dave Snowden's framework. The domain says how we should **work** on the service, and above all which **constraints** it needs:

| Domain | Cause and effect | How we work | Constraints |
| --- | --- | --- | --- |
| **Clear** | Obvious | sense → categorise → respond: best practice | *Fixed* (rigid rules, checklists) |
| **Complicated** | Knowable by analysis or experts | sense → analyse → respond: good practice | *Governing* (policies, specifications, state machines) |
| **Complex** | Only visible in hindsight | probe → sense → respond: safe-to-fail experiments | *Enabling* (boundaries, attractors, feedback) |
| **Chaotic** | None perceivable | act → sense → respond: stabilise first | None yet. Act to create them |

The useful output is the **missing constraints** column. Every service in Complex or Chaotic needs constraints that turn the unknown into something we can safely probe. Each row was turned into a residue, a test rule or an M0 spike.

[TOC]

## Service by service

| Service | Domain | Why | Missing constraint found → added |
| --- | --- | --- | --- |
| **PrinterAccess: Bambu adapter** | **Complex** | Undocumented, reverse-engineered protocol. The vendor changes it with hostile intent (authorization control). Behaviour differs per model and firmware | (1) A **firmware compatibility matrix**: lay3r refuses control on untested firmware and falls back to `MonitorOnly` until it is verified. (2) **Recorded-traffic contract tests** per model and firmware. (3) Spike [[LAY-20]] as the first probe. (4) A *feature flag per command* so one broken command can be switched off |
| **PrinterAccess: Marlin/Prusa serial** | Complicated | The protocol is documented and well understood (OctoPrint and Repetier have a decade of it). The hard parts are known quirks | (1) An **explicit protocol state machine** (idle, sending, waiting-ok, resend, busy) with property tests. (2) A **"never reset" rule**: no DTR toggle, no blind reopen. (3) Capability probing (`M115`) before using `M155` or `ADVANCED_OK` |
| **PrinterAccess: Moonraker** (if the Ender runs Klipper) | Complicated | Documented JSON-RPC API | Pin the API version. Contract tests against a recorded session |
| **SlicingEngine** (`lay3r-slicer`, ADR-010) | **Complicated**, with Complex edges | Planar slicing, offsets and infill are well-understood algorithms (libslic3r and decades of papers). *Print quality* is only visible on real prints, and that part is Complex | (1) **Build by feature, behind capability flags.** Unfinished features are switched off, never faked. (2) **Differential testing** against OrcaSlicer as an oracle (layers, volume, time, bounds). (3) A **G-code validator** before every delivery. (4) **Golden prints** on real printers per milestone: the probe for the Complex part. (5) Algorithms are ported from libslic3r where they exist, not reinvented |
| **ProfileEngine** | **Complex** | Inheritance chains, vendor overrides and dialect translation interact. A setting that is "right" emerges from tuning on the real printer, and nobody can analyse that up front | (1) **Store the engine's native profile verbatim.** Translate only on import and *show what was not mapped*. Never round-trip silently. (2) **A typed core** (bed, nozzle, layer height, temperatures, flavour) that lay3r understands. Everything else is opaque pass-through. (3) Probe by test prints, with feedback recorded in the job history (outcome + profile version) |
| **CompatibilityEngine** | Complicated | Rules are knowable: bounds, nozzle, flavour, material | (1) **Rules answer with reasons**, not booleans, so the UI can explain. (2) The rule set is versioned. (3) The shared `Fingerprint` type (see [[Architecture/Residuality-analysis]]) |
| **SchedulingEngine** | Complicated (M2) → Complex (M3) | FIFO and next-compatible are analysable. Time windows and energy prices interact with human habits | (1) **A human gate**: no unattended automatic start until there is a camera bed check, and then only by opt-in per printer. (2) In M3, every scheduling decision is logged with its reason, so the policy can be tuned afterwards |
| **ToolpathEngine** | Complicated | G-code parsing is deterministic. ETA is a known estimation problem | Calibrate the ETA against the actual durations in the history (a feedback loop) |
| **MeshEngine** | Clear → Complicated | STL/OBJ are clear. 3MF has extensions (production, materials, Bambu metadata) | Hard limits (size, triangle count, compression ratio). Unknown 3MF extensions are passed through, never interpreted |
| **VisionEngine** (M3) | **Complex** | ML on noisy basement camera images. False positives and negatives emerge in use | (1) **Pause, never cancel.** (2) A human confirms. (3) Per-printer thresholds from feedback. (4) Shadow mode first: detect and log, but do not act |
| **PrintManager** | Complicated | The workflow is analysable, but has many states and failure paths | (1) An **explicit job state machine** with transitions as data (tested exhaustively). (2) **A job ends only on evidence** (printer report or human). Never on a timeout alone |
| **FleetManager** | Complicated | Merges telemetry into a twin, readiness rules | (1) **Every value carries a timestamp.** Stale beats wrong. (2) Readiness rules written as a table (state × event → state) |
| **LibraryManager** | Clear | Catalogues, search, tags. Best practice applies | Content-addressed storage (hash = identity) |
| **SystemManager** | Clear | Accounts, backups, housekeeping | **Checklists**: onboarding (thermal protection on, firmware up to date), backup verification (restore test monthly) |
| **WatchManager** (M3) | Complex | Camera, detection and human attention interact | Same as VisionEngine. Snapshot cadence adapts to who is watching |
| **Edge host** | Clear | HTTP, auth, mapping | OWASP ASVS level-1 checklist. Generated OpenAPI is the contract |
| **Web client (UX)** | **Complex** | Whether the UX is "intuitive and a masterpiece" only shows in daily use | (1) **Mockups first** ([[Design/Mockups]]) as a safe-to-fail probe. (2) The clickable M1 mock against fakes is used for a week *before* real printers. (3) Design tokens and a component library as enabling constraints for consistency |
| **Browser CAD** (M3) | **Complex** | Unknown which modelling tasks people really do. CAD scope can explode | (1) **Scope box**: primitives, booleans, text, templates, parameters. No sketch constraints solver in v1. (2) Use an existing kernel (Manifold WASM, OpenSCAD WASM). (3) Measure which templates get used |
| **Deviced in normal operation** | Complicated | Process supervision is well understood | systemd `Restart=on-failure`, a watchdog, **stream checkpoints** (last acknowledged line) |
| **A physical incident** (thermal runaway, smoke, crash) | **Chaotic** | No time to analyse | **Act first:** a big emergency stop on every printer screen (`M112` / Bambu stop), smart-plug cut-off (M3), notify. lay3r is *never* the only safety layer: firmware protection is a precondition of onboarding |
| **Disorder: "the Ender"** | Unknown until the owner answers | Marlin or Klipper decides the domain and the adapter | Decision in [[Open decisions]] |

## What changed because of this

All of these went into [[Architecture/Iterations]] (iteration 3):

1. The **firmware compatibility matrix** and `MonitorOnly` fallback for Bambu.
2. **Native profile pass-through** with a typed core, and visible "not mapped" lists on import.
3. **Human gates**: bed clear before any start, AI pauses but never cancels, no unattended auto-start.
4. **The emergency stop** is part of the M1 mockups. It is not a later feature.
5. The M0 spikes target exactly the Complex services: Bambu, profiles and slicer output, UX.

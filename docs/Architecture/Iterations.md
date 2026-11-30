# Iterations

The architecture was built in iterations. Each one used a different lens and left the design more resilient. The current version is **v5**, described in [[Architecture/Service-architecture]].

[TOC]

## v0: naive functional decomposition (the baseline)

```mermaid
flowchart LR
  SPA[Angular SPA] --> API[REST monolith]
  API --> MC[ModelController] & SS["SliceService<br/>(PrusaSlicer shell)"] & PS["PrinterService<br/>if bambu … else serial"] & JS["JobService (CRUD)"]
  MC & SS & PS & JS --> DB[(SQLite)]
```

What most first attempts look like: services named after functions, printer types as `if` branches, a single process. It is kept only as the baseline for the residual index (X = 3 of 21 test stressors survived).

## v1: decomposition by volatility (lens: iDesign)

- Listed 20 volatilities ([[Architecture/Volatilities]]) from the brainstorm and the user stories. V-05 was added in v2.
- Encapsulated them: PrintManager, FleetManager, LibraryManager and SystemManager. SlicingEngine, ProfileEngine, CompatibilityEngine, SchedulingEngine, ToolpathEngine and MeshEngine. Access services per resource. Utilities.
- Call rules enforced by crate dependencies (ADR-002).
- **Ri v0 → v1 = +0.38.**

## v2: residues from 48 stressors (lens: residuality)

The stressors and their attractors are in [[Architecture/Residuality-analysis]]. The structural changes:

| Change | Because of |
| --- | --- |
| **`lay3r-deviced`**: printer sessions in their own process (ADR-004) | S-06, S-47: a redeploy kills a 14-hour print |
| **Artifact fingerprint, checked twice** (ADR-006) | S-19, S-18, S-03 |
| **Capabilities negotiated per session** | S-01, S-44: Bambu authorization control |
| `Running(unobserved)`, boot reconciliation, "a job ends only on evidence" | S-21, S-07 |
| `AwaitingBedClear` readiness + human gate (ADR-007) | S-28 |
| Slicing location becomes a volatility (V-05). `RemoteWorker` | S-12, S-13 |
| Durable **WorkQueue** utility | S-22, S-10 |
| Atomic reservation + single writer per printer | S-20 |
| EventBus with sequence numbers and replay | S-23, S-35 |
| Safety envelope enforced in PrinterAccess | S-48, S-24 |
| Explicit housekeeping verbs `JobAccess::prune`, `LibraryAccess::prune` | Hidden coupling JA–SM in the incidence matrix |

## v3: constraints (lens: Cynefin)

From [[Architecture/Cynefin]]. The Complex services got enabling constraints:

- A Bambu **firmware compatibility matrix**, a `MonitorOnly` fallback and feature flags per command.
- **Native profile pass-through** with a typed core. Imports show what was not mapped.
- **Human gates**: bed clear before any start, AI pauses but never cancels, no unattended auto-start.
- An explicit job state machine and printer-readiness table, with transitions as data.
- An **emergency stop** as a first-class UI element. lay3r is never the only safety layer.

## v4: call chains and STRIDE (lens: flows and threats)

From [[Architecture/Call-chains]] and [[Architecture/STRIDE]]:

| Change | Found by |
| --- | --- |
| Readiness persisted through FleetAccess. Managers share through access, not calls | G-1 (CC-03) |
| `AwaitingConfirmation` for `print=true` uploads from desktop slicers | G-2 (CC-09), STRIDE H-03 E |
| Intent carried on the queued event `PrinterReady{startNext}` | G-3 (CC-11) |
| deviced as its own OS user, with read-only artifact access and hash verification | G-4, STRIDE H-08 |
| **The Audit utility** (append-only, hash-chained) | G-5 (CC-08) |
| A typed `Authority` passed to managers and checked again there | STRIDE H-04 |
| A sandboxed slicer: own user, no network, limits. Custom G-code only from owner-approved profiles | STRIDE H-07 |
| TOFU certificate pinning for Bambu | STRIDE H-09, H-10 |
| `SO_PEERCRED` and a versioned protocol on the deviced socket | STRIDE H-08 |

## v5: GUI mockups (lens: real screens with real data), current

From [[Design/Mockups]] (blind spots MB-1 to MB-12):

- `LoadedMaterial` in FleetManager from M1 (MB-1).
- A printer-agnostic **`PrintIntent`**, and PrintManager `Retarget` (MB-2).
- `SchedulingEngine.Rank` and `Forecast` used by the UI (MB-3, MB-11).
- A `ReportsPosition` capability. ToolpathEngine serves layer geometry on demand (MB-4).
- Persisted job events (MB-5).
- An **attention inbox** in SystemManager (MB-6).
- `Capabilities` as a set of flags (MB-7).
- A **priority lane** in deviced and an `EmergencyStop` verb (MB-8).
- A two-tier safety envelope: root-owned hard limits, tighten-only from the UI, audited and reloaded atomically (MB-9).

**Ri v0 → v5 = +0.76** (19 of 21 test stressors survived).

## v5.1: independent consistency review

A fresh reviewer, with none of the authoring context, checked every document against the others. The fixes:

- The bed-clear gate has **no opt-in exception**, desktop slicer uploads included (ADR-007).
- deviced publishes facts **through the EventBus** in every chain (CC-03, CC-06, CC-11), as ADR-005 requires.
- A **`ReservationToken`** is part of `deliver`/`start`.
- **One bed-clear path:** FleetManager `ConfirmBedClear`. CC-11 resumes CC-03 from the readiness and status checks, not from `Reserve`.
- Missing verbs and dependency edges added (`Status`, `Discover`, `RecordReadiness`, `Owner`, `Prune`, `StoreBlob`/`OpenBlob`, `Load`. SM→JA/LA, FM→POA, ME→LA, PE→PRA).
- Job states `AwaitingApproval` (guest requests) and `Paused(reason)` added.
- Blob stores get one root per kind, so deviced can read artifacts only.
- **Residuality hygiene:** test stressors (T-) were removed as design drivers, so Ri stays unbiased.
- **Technical corrections:** `M112` is immediate only with Marlin's `EMERGENCY_PARSER` (now an onboarding check, measured at the printer). VAPID is not a spoofing defence towards the user. On Linux, DTR rises on every open, so the defence is "open once, never reopen while printing".

## v6: the owner's decisions (lens: residuality round 2), current

The owner answered D-1 to D-8 ([[Open decisions]]):

| Change | Decision | ADR |
| --- | --- | --- |
| **Our own Rust slicing core** `lay3r-slicer` replaces the external OrcaSlicer CLI. Orca becomes a test oracle. The slicer declares its feature capabilities. A G-code validator checks every artifact | D-2 | ADR-010 (supersedes ADR-003) |
| **deviced as a device node** on a Pi next to the printers, with the app in a Proxmox VM. Mutual TLS pinned at pairing, a local artifact cache, a buffered journal | D-5 | ADR-011 |
| **AGPL-3.0-or-later** | D-8 | ADR-012 |
| **The Bambu protocol from open re-implementations**, LAN first and cloud optional, with no extracted keys | D-3 | ADR-013 |
| Both serial printers run stock Marlin-family firmware: one adapter, no Moonraker. Works without `EMERGENCY_PARSER` and `ADVANCED_OK` | D-1 | – |

Residuality round 2 (S-49 to S-58) added the internal three-layer structure of deviced (node link, sessions, protocol adapters), one shared mesh-import module, and engine-feature-driven UI ([[Architecture/Residuality-analysis]]). STRIDE H-07 changed from "hostile child process" to "hostile input to our own parser", and H-08 became a network hop with mutual TLS.

## v7: planned, after M0

Re-run the residuality analysis with what the spikes teach: real slicer timings, real serial quirks, real Bambu firmware behaviour. Promote the test set to the design set and write a new test set.

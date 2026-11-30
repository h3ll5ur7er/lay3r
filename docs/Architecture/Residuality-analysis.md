# Residuality analysis

This page tests the architecture with Barry O'Reilly's **residuality theory**. The method is to apply random stress to a naive architecture, see which **attractors** (stable bad states) the system falls into, and add **residues**: the parts of the design that survive the stress. Then the result is measured with stressors that were *not* used for the design.

The data lives in `tools/residuality/stressors.yaml`. The [[Architecture/Residuality-analysis/Incidence-matrix]] is generated from it with `python3 tools/residuality/residuality.py`, and CI runs `--check` on it.

[TOC]

## Method

1. **Naive architecture (v0):** functional decomposition. An Angular SPA calls a REST monolith with `ModelController`, `SliceService` (shells out to PrusaSlicer), `PrinterService` (Bambu and serial in one class, with `if printer.kind == …`), `JobService` (CRUD) and SQLite, all in one process.
2. **Volatility-based architecture (v1):** iDesign decomposition by [[Architecture/Volatilities]] ([[Architecture/Iterations]], iteration 1).
3. **Stress (design set):** 48 stressors from 14 categories: vendor, hardware, software, environment, capacity, security, safety, human, network, business, legal, dependency and operations. They were deliberately chosen to be uncomfortable, and many are not "requirements". For each one: what happens (the attractor) and what change makes the system survive it (the residue).
4. **Integrate the residues** into v2 and the later iterations (now v5).
5. **Incidence matrix:** stressors × components, to find sensitive components and hidden coupling.
6. **Measure (test set):** 21 fresh stressors, judged against v0, v1 and v5. The residual index is **Ri = (Y − X) / S**, where *X* is the number of test stressors the earlier architecture survives, *Y* the number the later one survives and *S* the number of test stressors. **Ri > 0** means the later architecture is more resilient to stress it was not designed for.

"Survives" means no contract change, no change to managers or clients, no physical hazard and at worst a visible, graceful degradation.

## Results

| Comparison | X | Y | S | **Ri** |
| --- | --- | --- | --- | --- |
| v0 naive → v1 volatility-based | 3 | 11 | 21 | **+0.38** |
| v0 naive → v5 current | 3 | 19 | 21 | **+0.76** |
| v1 → v5 (the residues' own contribution) | 11 | 19 | 21 | **+0.38** |

Volatility-based decomposition alone doubles the resilience. The residues from the stressors account for the other half. These are the two test stressors v5 does **not** survive, accepted on purpose:

- **T-04, a resin printer.** The job model is G-code-centric. Supporting MSLA would add a second artifact family (layer images) and a second preview. That is a new product line, not a change. It is accepted as out of scope.
- **T-19, multi-colour painting in the browser.** This is a large UX investment ([[Brainstorming]] B-10, *Won't*). For that rare case the desktop slicer and the OctoPrint-compatible upload (UC-22) remain the path.

## Residues that changed the architecture

The full list is in the YAML. These residues changed the *structure*, not just an implementation detail. Only design stressors (S-) drove them. Test stressors (T-) were judged only afterwards, to keep Ri unbiased:

| Stressor(s) | Attractor | Residue | Lands in |
| --- | --- | --- | --- |
| S-06, S-47 | A redeploy or crash kills a 14-hour host-streamed print | **`lay3r-deviced`**: device sessions in their own small, rarely-updated process (ADR-004) | Deployment, PrinterAccess |
| S-19, S-18, S-03 | The wrong artifact reaches the wrong printer, or the right one with the wrong nozzle | **Artifact fingerprint** (printer model, nozzle, flavour, bed), checked twice (ADR-006) | Contracts, CompatibilityEngine, PrinterAccess |
| S-01, S-44 | Bambu locks third-party control | **Capabilities negotiated per session**: first as levels (`Control`, `MonitorOnly`), refined into a capability *set* by the mockups (iteration 5). The UI renders from capabilities | PrinterAccess, FleetManager, Web |
| S-21, S-07 | A lost connection is taken as a failed print, and the queue starts the next job onto a full bed | **`Running(unobserved)`** and boot-time reconciliation. A job ends only on evidence | PrintManager, FleetManager |
| S-28 | Remote start onto an occupied bed | **Readiness state `AwaitingBedClear`**, plus an explicit human confirmation | FleetManager, PrintManager, Web |
| S-12, S-13 | No slicer on ARM, or the Pi melts | **Slicing location is a volatility (V-05).** `RemoteWorker` adapter. The slicer runs niced with limits | SlicingEngine |
| S-22, S-10 | Lost or zombie slices | **Durable WorkQueue** utility, with slicing as a server-side job attached to a persisted draft | Utilities, PrintManager |
| S-20 | Interleaved streams | **Atomic reservation** in JobAccess. Single writer per printer in deviced | JobAccess, PrinterAccess |
| S-23, S-35 | Telemetry storms, slow phones | **EventBus with sequence numbers and replay**, coalesced deltas | Utilities, Edge |
| S-48, S-24 | Dangerous G-code reaches a heater | **Safety envelope** enforced in PrinterAccess, the last gate before the wire | PrinterAccess |

## Reading the incidence matrix

**PrinterAccess is the hotspot (20 of 48 stressors, 42 %).** That is expected: it is the boundary to a hostile, physical, vendor-controlled world. We did not try to make the number smaller by spreading it out, because that would spread the risk. We made the component *strong*:

- One adapter per protocol family, each in its own session task with supervision. A panic in the Bambu adapter cannot touch the Prusa stream (T-18).
- It runs in `lay3r-deviced`, the smallest and most stable process.
- It gets the heaviest testing: a virtual Marlin printer on a pseudo-terminal, a fake Bambu broker and FTPS server, recorded real traffic as contract tests, and property tests for the resend state machine. See [[Development/Coding-guidelines]].

**FleetManager and the Web client (9 each)** follow because they *show* what PrinterAccess knows. The matrix confirmed one more coupling: PA–Web is co-affected without a dependency (see below).

**Hidden coupling found, and the residue for each:**

| Pair | Why they change together | Residue |
| --- | --- | --- |
| CE – PA | Both check the fingerprint (defence in depth). Two rule copies can drift | One `Fingerprint::admits(&PrinterProfile)` in `contracts`, used by both. A test asserts both paths reject the same mismatch corpus |
| PA – Web, FM – Web | The UI must know what a printer can do (pause? tune speed? camera?) | The UI renders **only from `Capabilities`**, never from the printer model. No `if bambu` in the client. Linted |
| FM – PM | Readiness and job state meet through events | Event payloads are versioned contracts in `contracts`, with consumer-driven contract tests |
| JA – PA | Reservation (business) and single writer (wire) are two locks | JobAccess is the authority. `deliver/start` carry the `JobId`, and deviced rejects a job that does not hold the printer's reservation token |
| ME – SE | MeshEngine and the slicer both parse 3MF and can disagree | Since ADR-010, **one shared mesh-import module** (fuzzed) used by both. Slicer errors map to the same error taxonomy |
| SE – WQ | Limits are split between the queue (concurrency) and the process (memory, time) | SlicingEngine owns the process limits. WorkQueue owns only concurrency and retries |
| ARA – FA | Backups contain the secrets | The Vault owns the export policy. The vault key is excluded unless the owner opts in |
| FM – NA | Attention events become notifications | Only through SystemManager subscribing on the bus. FleetManager never knows about channels |
| JA – SM | Housekeeping deletes old artifacts | Made explicit: SystemManager calls `JobAccess::prune` and `LibraryAccess::prune`. The retention rules stay with the owners of the data. *This one was fixed during the analysis and no longer shows as hidden* |

## Criticality

Residuality theory looks for a system that sits between too rigid (everything coupled, so one stressor cascades) and too loose (nothing connected, so nothing works). Signals for v5:

- **Mean blast radius 2.2 components per stressor**, and 11 of 48 stressors are confined to a single component. Stress mostly stays local.
- **Density 0.08** of the stressor × component matrix. Sparse, but not empty.
- No stressor reaches more than 4 components. The widest are S-09 (disk full) and S-46 (AMS mapping). Both are cross-cutting by nature.

## Round 2: the owner's decisions (iteration 6)

The owner chose our own Rust slicer (ADR-010), a device node on a Pi next to the printers with the app in a Proxmox VM (ADR-011), and Bambu communication re-implemented from open projects (ADR-013). These are new structure, so they got new stressors **S-49 to S-58** (VM reboot, network partition, a dead node SD card, a weak Pi, rogue node or app, dangerous G-code from our own slicer, quality lag behind Orca, a panicking slicer, a blocked Bambu cloud, clock skew).

What the matrix says afterwards:

- **PrinterAccess rises to 48 %** of all stressors. The node topology adds network and partition stress on top of the protocol stress. The residue is an internal split of deviced into three layers that change for different reasons: the **node link** (mutual TLS, artifact cache, journal, replay), **printer sessions** (one supervised task per printer) and **protocol adapters** (Marlin serial, Bambu LAN or cloud). They live in separate modules with their own tests, so a node-link change cannot touch the serial state machine.
- **New hidden coupling SE – Web** (S-55, S-13): the UI must know which slicer features exist. The residue is the same as for PA – Web: the UI renders **only from the engine's declared feature capabilities**.
- **ME – SE grows to 3**: the mesh parser and the slicer now live in the same process. The residue: one shared, fuzzed mesh-import module that both use, instead of two parsers.
- **The residual index is unchanged** (Ri v0 → current = +0.76). The test set was re-judged against v6 with the same result. The two accepted failures stay accepted.

## Next stress round

The architecture will be stressed again after **M0**, with what the spikes teach about the real printers and the real slicer. The YAML gets the new stressors, and Ri is recomputed. The test set is then promoted to the design set, and a new test set is written.

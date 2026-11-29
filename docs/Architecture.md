# Architecture

How lay3r is built, and why. The architecture follows **iDesign** (decomposition by volatility). It is stress-tested with **residuality theory**, given constraints with **Cynefin**, threat-modelled with **STRIDE** per hop, and checked against **GUI mockups**. Each lens is one iteration, recorded in [[Architecture/Iterations]].

[TOC]

## At a glance

- **Clients:** the Angular PWA (desktop, phone, kiosk), a Tauri shell, an OctoPrint-compatible upload API for desktop slicers.
- **Managers (workflows):** PrintManager, FleetManager, LibraryManager, SystemManager, and WatchManager in M3.
- **Engines (activities):** Slicing (OrcaSlicer CLI as a sandboxed guest), Profile, Compatibility, Scheduling, Toolpath, Mesh, and Vision in M3.
- **Access (resources):** Printer (in its own process, `lay3r-deviced`), Fleet, Job, Library, Profile, Identity, Notification, Archive, and later Inventory, Camera and Power.
- **Utilities:** Security & Vault, EventBus, WorkQueue, Audit, Diagnostics, Clock, Configuration.

## Reading order

[SUBPAGES]

1. [[Architecture/Printer-protocols]]: the hostile, physical world we integrate with.
2. [[Architecture/Volatilities]]: what will change.
3. [[Architecture/Service-architecture]]: the services, the call rules and the deployment.
4. [[Architecture/Residuality-analysis]] and its [[Architecture/Residuality-analysis/Incidence-matrix]]: 48 stressors, the residues and Ri = +0.76.
5. [[Architecture/Cynefin]]: the domain per service, and the missing constraints.
6. [[Architecture/Call-chains]]: 12 call chains, and the gaps they found.
7. [[Architecture/STRIDE]]: threats per hop.
8. [[Architecture/Decisions]]: the ADRs.
9. [[Architecture/Iterations]]: v0 → v5.

## Key decisions in one line each

| | |
| --- | --- |
| Decompose by volatility, and enforce call rules with crate dependencies | ADR-002 |
| Do not write a slicer: OrcaSlicer CLI as a sandboxed external process | ADR-003 (proposed) |
| Printer sessions in a separate, small, stable process | ADR-004 |
| Every artifact carries a fingerprint, checked twice | ADR-006 |
| A human confirms the bed is clear before every start | ADR-007 |

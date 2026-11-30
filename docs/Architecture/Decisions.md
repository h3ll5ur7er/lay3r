# Decisions

Architecture Decision Records. Each one has a status: *proposed*, *accepted*, *superseded* or *rejected*. Decisions that only the owner can make are collected in [[Open decisions]].

| ADR | Decision | Status |
| --- | --- | --- |
| [ADR-001](Decisions/ADR-001-Toolstack.md) | Angular + Rust + Tauri | accepted |
| [ADR-002](Decisions/ADR-002-iDesign-with-enforced-call-rules.md) | iDesign, with call rules enforced by crate dependencies | accepted |
| [ADR-003](Decisions/ADR-003-Slicer-as-external-process.md) | Slicer as a sandboxed external process, OrcaSlicer CLI by default | superseded by ADR-010 |
| [ADR-004](Decisions/ADR-004-Device-host-process.md) | Printer sessions in a separate `lay3r-deviced` process | accepted |
| [ADR-005](Decisions/ADR-005-Access-publishes-facts.md) | PrinterAccess publishes facts to the bus | accepted |
| [ADR-006](Decisions/ADR-006-Artifact-fingerprint.md) | Artifact fingerprint, checked twice | accepted |
| [ADR-007](Decisions/ADR-007-Human-gate-before-start.md) | A human bed-clear gate before every start | accepted |
| [ADR-008](Decisions/ADR-008-SQLite-and-content-addressed-blobs.md) | SQLite + content-addressed blob store | accepted |
| [ADR-009](Decisions/ADR-009-Genbeya-for-docs-and-tracking.md) | Genbeya for the wiki and the tasks | accepted |
| [ADR-010](Decisions/ADR-010-Native-Rust-slicing-core.md) | A native Rust slicing core, with OrcaSlicer as the test oracle | accepted |
| [ADR-011](Decisions/ADR-011-Device-node-on-the-network.md) | deviced as a device node on another machine (Proxmox VM + Pi), mutual TLS | accepted |
| [ADR-012](Decisions/ADR-012-Licence-AGPL.md) | Licence AGPL-3.0-or-later | accepted |
| [ADR-013](Decisions/ADR-013-Bambu-protocol-from-open-reimplementations.md) | The Bambu protocol from open re-implementations; LAN first, cloud optional | accepted |

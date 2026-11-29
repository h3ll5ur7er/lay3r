# lay3r

A self-hosted 3D-printing workshop in the browser. Upload a model from any device, slice it on a server in the basement (Raspberry Pi 5 or an old PC), and send or stream it to Bambu Lab (LAN) and USB-serial (Marlin/Klipper) printers. No slicer needs to be installed on the devices you use.

**Status:** Phase 1 (architecture and design) is done and in review. No product code yet.

- Wiki: [docs/Home.md](docs/Home.md). Start with the [Vision](docs/Vision.md), the [Architecture](docs/Architecture.md), the [Mockups](docs/Design/Mockups.md) and the [Open decisions](docs/Open-decisions.md).
- Tasks: [`tasks/`](tasks), one folder per milestone, managed with [Genbeya](https://genbeya.fyi).
- Mockups: open [`design/mockups/index.html`](design/mockups/index.html) in a browser.

![Workshop mockup](docs/images/mockups/workshop.webp)

Planned toolstack: Angular, Rust (axum, tokio, sqlx/SQLite), Tauri. See [ADR-001](docs/Architecture/Decisions/ADR-001-Toolstack.md).

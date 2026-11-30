# Volatilities

iDesign says: **decompose by volatility, not by function**. A volatility is an area that is likely to change, either *over time for the same user* or *between users at the same time*. Each one is encapsulated in exactly one service, so that a change in one area does not ripple through the system.

The volatilities below were found while writing the [[Brainstorming]] and the [[User stories]], and later while stress-testing in [[Architecture/Residuality-analysis]].

[TOC]

## Candidate list

| ID | Volatility | Axis | Examples of change | Encapsulated in |
| --- | --- | --- | --- | --- |
| V-01 | **Printer protocol** | both | Bambu MQTT/FTPS, Marlin serial, Prusa quirks (DTR reset), Klipper/Moonraker, PrusaLink, future printers, Bambu firmware changes | PrinterAccess (one adapter per protocol family) |
| V-02 | **Transport** | both | USB CDC serial, TCP+TLS, MQTT, FTPS, HTTP, WebSocket, local IPC to the device host | Inside each PrinterAccess adapter. Never exposed |
| V-03 | **Job delivery strategy** | between printers | Upload and start (Bambu, Moonraker), host streaming, SD upload then print, resumable streaming | PrinterAccess (each adapter announces the strategies it can do). PrintManager chooses among them |
| V-04 | **Slicing engine** | over time | Our native Rust core (ADR-010) grows feature by feature. Fake engine in M1. WASM in the browser, or a remote worker later | SlicingEngine (adapter per engine, feature capabilities) |
| V-05 | **Where slicing runs** (added in iteration 2) | over time | On the Pi, on a faster LAN machine (worker), in the Tauri app | SlicingEngine (local process or remote worker adapter) |
| V-06 | **Profile dialects** | both | Orca JSON with inheritance, PrusaSlicer INI, Bambu Studio presets, our "quick tweaks" | ProfileEngine (resolution and translation), ProfileAccess (storage) |
| V-07 | **Artifact format** | between printers | `.gcode.3mf` for Bambu, `.gcode` for Marlin, `.bgcode` for new Prusas, thumbnails per firmware | SlicingEngine (packaging step per target) |
| V-08 | **Model file formats** | over time | STL, 3MF (plates, colours), OBJ, later STEP and SCAD | MeshEngine |
| V-09 | **Compatibility and safety rules** | over time | Bed sizes, nozzles, filament types, AMS mapping, temperature envelopes, forbidden commands | CompatibilityEngine (UX checks) + PrinterAccess (final gate, ADR-006) |
| V-10 | **Scheduling policy** | over time | FIFO per printer, "next free compatible", quiet hours, finish-by, energy price | SchedulingEngine |
| V-11 | **Progress and ETA estimation** | between printers | Bambu reports `mc_remaining_time`, serial needs byte-offset → layer → time mapping, Klipper reports its own | ToolpathEngine |
| V-12 | **Storage technology** | over time | SQLite + filesystem today. Maybe Postgres, S3 or a NAS later | The ResourceAccess services (no SQL outside them) |
| V-13 | **Notification channels** | both | Web push, ntfy, Telegram, e-mail, Home Assistant | NotificationAccess (adapter per channel) |
| V-14 | **Inventory source** | over time | Internal filament library ↔ Spoolman | InventoryAccess |
| V-15 | **Camera protocols** | between printers | Bambu RTSPS (X1C), Bambu JPEG/TLS (A1 mini), MJPEG/RTSP webcams, USB UVC | CameraAccess |
| V-16 | **Failure detection model** | over time | Obico-style CNN (ONNX), a vendor model, a future VLM | VisionEngine |
| V-17 | **Power control devices** | both | Shelly, Tasmota, Home Assistant switch | PowerAccess |
| V-18 | **Authentication** | both | Local passwords, trusted-LAN kiosk, API keys for slicers, later OIDC (Authelia, Authentik) | Security utility + IdentityAccess |
| V-19 | **Client form factor** | both | Desktop browser, phone PWA, basement kiosk tablet, Tauri desktop | Clients (one Angular app with responsive shells). The API does not care |
| V-20 | **Print workflow** | over time | Direct print → queue → approval for guests → automatic start with a camera bed check | PrintManager (workflow); its activities live in engines |
| V-21 | **Deployment topology** | between users | Proxmox VM + Pi device node (ADR-011), all-in-one Pi 5, x86 desktop, Docker, Tauri embedded | Hosting. Every service contract is message-shaped and can be remoted |

## Not volatilities (deliberately)

These change rarely, or only together with everything else. Encapsulating them would be speculative (YAGNI):

- **The domain nouns.** Printer, job, model, plate, profile and spool are stable. They are data contracts, not services.
- **The core loop** prepare → slice → print → watch. It is the reason the product exists.
- **The UI framework.** Angular is a decision (ADR-001). Switching would be a rewrite of the client anyway.
- **Units and G-code basics.** Millimetres, °C and the `G0`/`G1` semantics.

## Volatility → service map

```mermaid
flowchart LR
  subgraph Volatilities
    V01[V-01 Protocol]:::v
    V03[V-03 Delivery]:::v
    V04[V-04 Engine]:::v
    V05[V-05 Slice location]:::v
    V06[V-06 Profile dialect]:::v
    V07[V-07 Artifact format]:::v
    V08[V-08 Model formats]:::v
    V09[V-09 Compat & safety]:::v
    V10[V-10 Scheduling]:::v
    V11[V-11 ETA]:::v
    V20[V-20 Workflow]:::v
  end
  V01 & V03 --> PA[PrinterAccess]
  V04 & V05 & V07 --> SE[SlicingEngine]
  V06 --> PE[ProfileEngine]
  V08 --> ME[MeshEngine]
  V09 --> CE[CompatibilityEngine]
  V10 --> SCH[SchedulingEngine]
  V11 --> TE[ToolpathEngine]
  V20 --> PM[PrintManager]
  classDef v fill:#fff4e5,stroke:#e07a2e
```

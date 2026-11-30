# Service architecture

The current service architecture of lay3r (**v5**, see [[Architecture/Iterations]] for how it got here). It follows **iDesign** (Juval Löwy, *Righting Software*). Each service encapsulates one or more [[Architecture/Volatilities]], and calls run only along the allowed directions.

[TOC]

## Layers at a glance

```mermaid
flowchart TB
  subgraph Clients
    WEB["Web client<br/>(Angular PWA)"]
    TAURI["Desktop client<br/>(Tauri shell)"]
    OCTO["OctoPrint-compat API<br/>(desktop slicers)"]
    HA["Home Assistant bridge (M3)"]
  end
  EDGE["Edge host: HTTP · WebSocket · auth · DTO mapping"]
  subgraph Managers
    PM[PrintManager]
    FM[FleetManager]
    LM[LibraryManager]
    SM[SystemManager]
    WM["WatchManager (M3)"]
  end
  subgraph Engines
    SE[SlicingEngine]
    PE[ProfileEngine]
    CE[CompatibilityEngine]
    SCH[SchedulingEngine]
    TE[ToolpathEngine]
    ME[MeshEngine]
    VE["VisionEngine (M3)"]
  end
  subgraph ResourceAccess
    PA[PrinterAccess]
    FA[FleetAccess]
    JA[JobAccess]
    LA[LibraryAccess]
    PRA[ProfileAccess]
    IA[IdentityAccess]
    NA[NotificationAccess]
    ARA[ArchiveAccess]
    INA["InventoryAccess (M3)"]
    CA["CameraAccess (M3)"]
    POA["PowerAccess (M3)"]
  end
  subgraph Resources
    DEV[("Device host process<br/>serial ports · Bambu LAN")]
    DB[(SQLite)]
    BLOB[("Blob store<br/>content-addressed")]
    EXT[("ntfy · Telegram · SMTP · Web Push")]
    BAK[(USB / NAS)]
  end
  subgraph Utilities
    U1[Security & Vault]
    U2[EventBus]
    U3[WorkQueue]
    U4[Diagnostics]
    U5[Clock]
    U6[Configuration]
    U7[Audit]
  end
  WEB & TAURI & OCTO & HA --> EDGE
  EDGE --> PM & FM & LM & SM & WM
  PM --> SE & PE & CE & SCH & TE
  PM --> PA & JA & FA & LA & PRA
  FM --> CE & TE
  FM --> PA & FA & PRA & POA
  LM --> ME & PE
  LM --> LA & PRA & JA & INA
  SM --> IA & ARA & NA & JA & LA
  WM --> VE & CA & PA
  SE --> PRA & LA
  ME --> LA
  PE --> PRA
  PA --> DEV
  FA & JA & PRA & IA --> DB
  LA --> DB & BLOB
  JA --> BLOB
  NA --> EXT
  ARA --> BAK
```

The utilities are used by every layer. They are left out of the arrows to keep the diagram readable.

## Services

### Clients and edge

| Service | Responsibility | Encapsulates |
| --- | --- | --- |
| **Web client** | Angular PWA. Every screen in [[Design/Mockups]]. Holds no business rules. Renders 3D, G-code preview and live state | V-19 form factor |
| **Desktop client** | A Tauri shell around the same Angular build. Mode A: thin client to a server. Mode B: starts an embedded host for USB printing on the go (M3) | V-19, V-21 |
| **OctoPrint-compat API** | The subset of the OctoPrint REST API that slicers use. Translates to PrintManager calls | B-160 |
| **Edge host** | Axum: REST (OpenAPI) and a WebSocket live channel. Authentication, authorisation by role, input validation, DTO ↔ contract mapping, rate limits. Contains no workflow | Transport to clients |

### Managers: the *workflows* (V-20)

| Manager | Use cases | Owns the state machine of |
| --- | --- | --- |
| **PrintManager** | UC-03, 05, 07, 08, 09 (reprint), 20, 22 | **Job**: `(AwaitingApproval) → Draft → Slicing → Sliced → (AwaitingConfirmation) → Queued → Dispatching → Running ⇄ Paused(reason: user / attention) → Finished / Failed / Cancelled`, plus `Running(unobserved)` and `Interrupted`. `AwaitingApproval` is for guest requests (UC-20), and `Paused(attention)` for runouts and detections. Printer **reservation** (one active job per printer). **Retarget**: re-slice the same PrintIntent for another printer |
| **FleetManager** | UC-06, 10, 11, 14, 25 | **Printer twin**: the live, merged and time-stamped state of each printer, its readiness (`Ready / Busy / AwaitingBedClear / Error / Offline`) and its loaded material |
| **LibraryManager** | UC-01, 02 (persisted plates), 12, 13, 15 | Models, plates, profiles and spools as catalogues. History queries |
| **SystemManager** | UC-19, 21, 23 | Accounts and roles, notification preferences, the **attention inbox** ("Needs you": raised and resolved by events), backups, storage housekeeping, health |
| **WatchManager** (M3) | UC-16, 17, 18 | Camera sessions, detection and timelapse runs |

Managers talk to each other **only through the EventBus** (queued, fire and forget). There are no direct manager-to-manager calls. Examples: `PrintManager` publishes `JobFinished`, and `FleetManager` moves the printer to `AwaitingBedClear`. `SystemManager` turns attention events into notifications.

### Engines: the *activities* that change for reasons of their own

| Engine | Activity | Adapters / strategies |
| --- | --- | --- |
| **SlicingEngine** | Plate + resolved profile → **artifact** (G-code or sliced 3MF) + estimates + fingerprint. Declares its **feature capabilities** (supports, ironing, …), and the UI only offers those | `Native` (the in-process Rust core `lay3r-slicer`, ADR-010), `Fake` (M1), `RemoteWorker` (M3). OrcaSlicer CLI only as a test oracle in CI |
| **ProfileEngine** | Resolves a printer-agnostic **PrintIntent** (quality, strength, supports, brim) with the vendor and user profiles of *one* printer into the engine's native settings. Validates values. Translates foreign dialects on import | `OrcaDialect`, `PrusaIniDialect`, `BambuDialect` |
| **CompatibilityEngine** | "Can this plate/artifact/filament go to this printer?" Bed bounds, nozzle, flavour, material, AMS mapping. It answers with **reasons**, not booleans | Rule set, versioned |
| **SchedulingEngine** | Picks the next job for a printer, or a printer for a job. **Ranks candidate printers** for the Start sheet (time until free + re-slice + print) and forecasts when the queue runs dry | `Fifo`, `NextCompatible`, `TimeWindow` (M3) |
| **ToolpathEngine** | G-code analysis: layer index (byte offsets), time per layer, extrusion, thumbnails. Progress → ETA. Serves **layer geometry on demand** (preview on phones, live layer view) | `Marlin`, `BambuReported`, `KlipperReported` |
| **MeshEngine** | Parses and validates models (STL/3MF/OBJ), extracts plates and metadata, renders thumbnails server-side | `stl`, `threemf`, `obj`, `step` (M3) |
| **VisionEngine** (M3) | Image → failure probability | `OnnxSpaghetti` |

### ResourceAccess: *atomic business verbs*, never CRUD on tables

| Access | Verbs (examples) | Resource |
| --- | --- | --- |
| **PrinterAccess** | `Discover`, `Probe(endpoint, credentials)`, `Connect`, `Status`, `Capabilities`, `Deliver(artifact, strategy, token)`, `Start(token)`, `Pause`, `Resume`, `Abort`, `EmergencyStop` (priority lane), `Tune`, `Execute(command)`, `Jog`, telemetry stream | **Device host process** (`lay3r-deviced`) holding the serial ports and the Bambu sessions (ADR-004) |
| **FleetAccess** | `Register`, `Describe`, `Readiness`, `RecordReadiness`, `RecordLoadedMaterial`, `RecordMaintenance`, `Retire` | SQLite + Vault |
| **JobAccess** | `Draft`, `AttachArtifact`, `Enqueue`, `Reserve(printer)` → `ReservationToken`, `Owner`, `RecordTransition`, `RecordEvent`, `RecordOutcome`, `History`, `Prune` | SQLite + blob store |
| **LibraryAccess** | `StoreBlob`, `OpenBlob`, `Catalogue`, `Find`, `Tag`, `SavePlate`, `SaveDesign`, `Prune` | SQLite + blob store |
| **ProfileAccess** | `Load` (vendor + user), `SaveUserProfile`, `Versions`, `Bundle` | SQLite (+ vendor files read-only) |
| **IdentityAccess** | `Enrol`, `Verify`, `Grant`, `IssueApiKey`, `Revoke` | SQLite |
| **NotificationAccess** | `Notify(recipient, message)`, `Inbox` | Web Push, ntfy, Telegram, SMTP |
| **ArchiveAccess** | `Snapshot`, `Restore`, `Prune` | USB stick, NAS share |
| **InventoryAccess** (M3) | `Spools`, `Consume`, `Weigh`, `Assign` | SQLite, or Spoolman over HTTP |
| **CameraAccess** (M3) | `Snapshot`, `OpenStream` | RTSPS, Bambu JPEG/TLS, MJPEG, UVC |
| **PowerAccess** (M3) | `PowerOn`, `PowerOff`, `Reading` | Shelly, Tasmota, HA |

### Utilities

| Utility | What it does |
| --- | --- |
| **Security & Vault** | Password hashing (Argon2id), sessions, API keys, role checks, encryption of secrets at rest (access codes) |
| **EventBus** | In-process pub/sub with **sequence numbers** and a bounded replay buffer, so a reconnecting client catches up from `since=<seq>` |
| **WorkQueue** | Durable background jobs (slicing, thumbnails, backups) with retry, cancel and progress. Survives restarts |
| **Diagnostics** | `tracing` logs, metrics, health probes |
| **Audit** | Append-only, hash-chained audit log: who did what to which printer or job, and when. Used by every manager (call chain gap G-5) |
| **Clock** | Time source and timers, replaceable in tests (no `Instant::now()` in logic) |
| **Configuration** | Typed settings from file and environment |

## Call rules

These rules are **enforced by the Cargo dependency graph**. Each layer is a crate that may only depend on the crates below. A CI check (`cargo deny` bans + a small `xtask arch` test) fails on a violation.

| From ↓ may call → | Manager | Engine | ResourceAccess | Utility | EventBus publish |
| --- | --- | --- | --- | --- | --- |
| Client / Edge | ✅ | ❌ | ❌ | ✅ | subscribe only |
| Manager | ❌ (bus only) | ✅ | ✅ | ✅ | ✅ |
| Engine | ❌ | ❌ | ✅ | ✅ | ❌ |
| ResourceAccess | ❌ | ❌ | ❌ | ✅ | ✅ *facts only* (ADR-005) |
| Utility | ❌ | ❌ | ❌ | ❌ | – |

> [!NOTE]
> **ADR-005 is a deliberate deviation.** Printers push telemetry. PrinterAccess publishes *facts* ("nozzle is 214.6 °C at t", "line 81 212 acknowledged") to the bus. It never calls a manager and never publishes decisions. Managers subscribe and decide.

## Contracts (sketch)

The contracts are Rust traits in `lay3r-contracts`. The DTOs are generated to TypeScript for the client from OpenAPI. Contracts are **async and message-shaped** (no shared references, no callbacks), so any service can be moved out of process (V-21).

```rust
/// PrinterAccess — business verbs on a physical printer. Implemented once per protocol family.
#[async_trait]
pub trait PrinterAccess: Send + Sync {
    async fn probe(&self, endpoint: &Endpoint, credentials: Option<Secret>) -> Result<PrinterIdentity, AccessError>;
    async fn status(&self, printer: PrinterId) -> Result<Timestamped<PrinterState>, AccessError>;
    /// A *set* (Status, Temperatures, Upload, Start, PauseStop, Tune, ReportsPosition, Ams, Camera, …).
    /// The UI renders only from this set, never from the printer model.
    async fn capabilities(&self, printer: PrinterId) -> Result<Capabilities, AccessError>;
    /// Moves the artifact to where the printer can execute it, using one of the strategies the
    /// printer declared in its capabilities. Idempotent per (printer, job).
    /// deviced rejects the call unless `token` is the printer's current reservation (JobAccess is the authority).
    async fn deliver(&self, printer: PrinterId, job: JobId, artifact: ArtifactRef,
                     strategy: DeliveryStrategy, token: ReservationToken) -> Result<Delivery, AccessError>;
    async fn start(&self, printer: PrinterId, job: JobId, options: StartOptions,
                   token: ReservationToken) -> Result<(), AccessError>;
    async fn pause(&self, printer: PrinterId, job: JobId) -> Result<(), AccessError>;
    async fn resume(&self, printer: PrinterId, job: JobId) -> Result<(), AccessError>;
    async fn abort(&self, printer: PrinterId, job: JobId) -> Result<(), AccessError>;
    async fn tune(&self, printer: PrinterId, tuning: Tuning) -> Result<(), AccessError>;
    /// Bypasses every queue in deviced (priority lane): M112 on Marlin (immediate only with
    /// EMERGENCY_PARSER, checked at onboarding), `stop` on Bambu (same as Abort; M3 adds a smart-plug cut).
    async fn emergency_stop(&self, printer: PrinterId, authority: Authority) -> Result<(), AccessError>;
    /// Raw command, checked against the printer's SafetyEnvelope before it reaches the wire.
    async fn execute(&self, printer: PrinterId, command: Command, authority: Authority)
        -> Result<CommandReply, AccessError>;
}

/// SlicingEngine — implemented in-process by lay3r-slicer (ADR-010); the trait keeps engines swappable.
#[async_trait]
pub trait SlicingEngine: Send + Sync {
    async fn slice(&self, request: SliceRequest, progress: ProgressSink, cancel: CancelToken)
        -> Result<SliceResult, SliceError>;   // SliceResult { artifact, estimates, fingerprint, warnings }
}
```

## Deployment

**Topology A (recommended, ADR-011):** the app in a Proxmox VM, and the device node on a small Pi next to the printers.

```mermaid
flowchart LR
  subgraph VM["Proxmox VM (x86_64)"]
    APP["lay3r (app)<br/>Edge · Managers · Engines (incl. lay3r-slicer) · Access"]
  end
  subgraph NODE["Pi 3 next to the printers (aarch64)"]
    DEVD["lay3r-deviced<br/>printer sessions · artifact cache · journal<br/>(small, rarely updated)"]
  end
  APP <-- "mutual TLS (pinned at pairing), versioned protocol" --> DEVD
  USB1[[Prusa MK3S+]] -- USB --- DEVD
  USB2[[Ender 5 Pro]] -- USB --- DEVD
  DEVD -- "MQTT/TLS · FTPS (LAN)" --- X1C[[X1C]] & A1[[A1 mini]]
  PHONE([Phone PWA]) & LAPTOP([Laptop browser]) -- "HTTPS (LAN or VPN)" --> APP
```

- **Two processes** (ADR-004), **possibly on two machines** (ADR-011). `lay3r-deviced` holds every printer session and the G-code streams. It has a small, stable code base and is updated rarely. The app can be restarted, updated or crash, and the VM can reboot, **without killing a host-streamed print**: the node streams from its local artifact cache.
- **Topology B:** both processes on the Pi 5, over a local socket with the same protocol. **Topology C:** one PC, or the Tauri app with deviced embedded.
- **Slicing is in-process** in the app (`lay3r-slicer`, ADR-010), parallel per layer with `rayon`, at low priority. There is no external slicer binary.
- Binaries for `x86_64`, `aarch64` (Pi 3/4/5) and `armv7` (Pi 2, deviced only). Docker is optional for the app. The node runs natively (USB).

## Data ownership

| Data | Owner (writes) | Readers |
| --- | --- | --- |
| Printer registry, envelopes, secrets | FleetAccess | PrintManager, FleetManager |
| Live printer state | PrinterAccess (facts) → FleetManager (twin) | Everyone via bus/twin |
| Jobs, artifacts, history | JobAccess | PrintManager, LibraryManager (history) |
| Models, plates, designs | LibraryAccess | PrintManager, SlicingEngine |
| Profiles | ProfileAccess | ProfileEngine, SlicingEngine |
| Users, roles, keys | IdentityAccess | Security utility, SystemManager |
| Audit log | Audit utility (append-only) | SystemManager (viewer) |

## Crate layout

```text
backend/
  crates/
    contracts/            # traits + DTOs, no dependencies on implementations
    utilities/{bus,security,workqueue,diagnostics,audit,clock,config}
    access/{printer,fleet,job,library,profile,identity,notification,archive}
    engines/{slicing,profile,compatibility,scheduling,toolpath,mesh}
    managers/{print,fleet,library,system}
    hosts/{edge,deviced}  # binaries
    sim/                  # printer simulators: virtual Marlin (pty), fake Bambu MQTT/FTPS
  xtask/                  # arch rules, codegen
frontend/                 # Angular workspace (app + design system library)
desktop/                  # Tauri shell
```

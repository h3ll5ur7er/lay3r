# Call chains

The user stories run as **call chains** through the services: who calls whom, in which order, and on whose authority. Every arrow is a **hop**. Hops that cross a trust boundary are numbered `H-nn`, and each one has a STRIDE analysis in [[Architecture/STRIDE]].

The chains also validate the architecture. Every chain follows the call rules in [[Architecture/Service-architecture]]: clients call managers, managers call engines and access, there are no manager-to-manager calls and no upward calls. Three chains surfaced design gaps. They are marked 🔎 and listed at the end.

[TOC]

## Trust boundaries

| TB | Boundary | Hops |
| --- | --- | --- |
| TB-1 | Browser ↔ Edge (LAN or VPN) | H-01, H-02 |
| TB-2 | App process ↔ `lay3r-deviced` (Unix socket) | H-08 |
| TB-3 | deviced ↔ network printers (LAN) | H-09, H-10, H-11, H-13 |
| TB-4 | deviced ↔ USB serial printers (physical) | H-12 |
| TB-5 | SlicingEngine ↔ slicer child process | H-07 |
| TB-6 | Access ↔ disk (SQLite, blob store, backup target) | H-06, H-15 |
| TB-7 | NotificationAccess ↔ internet providers | H-14 |
| TB-8 | Desktop slicer ↔ Edge (API key) | H-03 |
| – | In-process: Edge → Manager → Engine/Access, and the bus | H-04, H-05, H-16 |

## CC-01 Upload a model (UC-01)

**Actor:** maker. **Authority:** session (maker role).

```mermaid
sequenceDiagram
  autonumber
  actor U as Maker
  participant W as Web
  participant E as Edge
  participant LM as LibraryManager
  participant ME as MeshEngine
  participant LA as LibraryAccess
  U->>W: drop benchy.3mf
  W->>E: H-01 POST /uploads (resumable chunks)
  E->>LM: H-04 Ingest(upload, authority)
  LM->>LA: H-06 StoreBlob(stream) → hash
  LM->>ME: H-05 Inspect(hash)
  ME->>LA: H-06 OpenBlob(hash)
  ME-->>LM: plates, bounds, warnings, thumbnail
  LM->>LA: H-06 Catalogue(model, thumbnail)
  LM-->>E: ModelRef
  LM--)E: H-16 bus: ModelIngested
  E-->>W: 201 + model
```

## CC-02 Slice (UC-03)

**Actor:** maker. The browser may close after step 3. The slice continues in the WorkQueue.

```mermaid
sequenceDiagram
  autonumber
  participant W as Web
  participant E as Edge
  participant PM as PrintManager
  participant JA as JobAccess
  participant CE as CompatibilityEngine
  participant PE as ProfileEngine
  participant PRA as ProfileAccess
  participant SE as SlicingEngine
  participant TE as ToolpathEngine
  participant S as orca-slicer (child)
  W->>E: H-01 POST /jobs {plate, printerProfile, filament, preset, tweaks}
  E->>PM: H-04 Prepare(draft, authority)
  PM->>JA: H-06 Draft(job)
  PM->>CE: H-05 CheckPlate(plate, printerProfile)
  CE-->>PM: ok / reasons
  PM->>PM: WorkQueue.submit(slice job)
  PM-->>W: 202 job (Slicing)
  PM->>PE: H-05 Resolve(printer, filament, process, tweaks)
  PE->>PRA: H-06 Load(vendor + user profiles)
  PE-->>PM: ResolvedProfile (native + typed core + hash)
  PM->>SE: H-05 Slice(request, progress, cancel)
  SE->>S: H-07 spawn with args, sandbox, limits
  S-->>SE: artifact file + stdout progress
  SE-->>PM: SliceResult {artifact, estimates, fingerprint, warnings}
  PM->>TE: H-05 Analyse(artifact) → layer index
  PM->>JA: H-06 AttachArtifact(job, artifact, index)
  PM--)E: H-16 bus: JobSliced(seq)
  E--)W: H-02 live update
```

## CC-03 Start a print on a Bambu printer (UC-05)

**Actor:** maker. **Precondition:** a sliced job, and the printer's readiness is `Ready`. The bed was confirmed clear through FleetManager (`ConfirmBedClear`, see CC-11), which is the only path out of `AwaitingBedClear` (ADR-007).

```mermaid
sequenceDiagram
  autonumber
  participant W as Web
  participant E as Edge
  participant PM as PrintManager
  participant FA as FleetAccess
  participant PA as PrinterAccess (client)
  participant CE as CompatibilityEngine
  participant JA as JobAccess
  participant D as lay3r-deviced
  participant BUS as EventBus
  participant B as X1C
  W->>E: H-01 POST /jobs/{id}/start {printer, amsMapping}
  E->>PM: H-04 Start(job, printer, authority)
  PM->>FA: H-06 Describe(printer) + Readiness(printer) = Ready?
  PM->>PA: Status(printer) (age ≤ 5 s)
  PM->>CE: H-05 CheckDispatch(fingerprint, printer, loaded material, mapping)
  PM->>JA: H-06 Reserve(printer, job) → token (atomic)
  PM->>PA: Deliver(job, artifact, UploadAndStart, token)
  PA->>D: H-08 deliver{job, artifact path, token}
  D->>D: check token, fingerprint, envelope
  D->>B: H-10 FTPS upload (TLS, pinned cert)
  D->>B: H-09 MQTT project_file (ams_mapping)
  B--)D: H-09 report: gcode_state=PREPARE → RUNNING
  D--)BUS: H-08 fact: PrintStarted(job)
  BUS--)PM: subscribe
  PM->>JA: H-06 RecordTransition(Running, actor)
```

## CC-04 Start a print on a serial printer by host streaming (UC-05)

Steps 1 to 6 are the same as in CC-03. Step 7 is `Deliver(job, artifact, HostStream, token)`. Then:

```mermaid
sequenceDiagram
  autonumber
  participant PA as PrinterAccess (client)
  participant D as lay3r-deviced
  participant P as Prusa MK3S+
  PA->>D: H-08 deliver{job, artifact, HostStream, token}
  D->>P: H-12 M115 (identity matches the registered board?)
  P-->>D: FIRMWARE_NAME:Prusa-Firmware 3.x …
  D->>D: fingerprint ✓, envelope ✓, checkpoint = 0
  loop every line
    D->>P: H-12 N<n> <gcode>*<checksum>
    P-->>D: ok | Resend: n | busy
  end
  D--)PA: H-08 facts: progress(line, layer), temps
  P-->>D: ok (last line)
  D--)PA: H-08 fact: PrintFinished(job)
```

## CC-05 Live monitoring (UC-06)

```mermaid
sequenceDiagram
  autonumber
  participant P as Printer
  participant D as lay3r-deviced
  participant BUS as EventBus
  participant FM as FleetManager
  participant TE as ToolpathEngine
  participant E as Edge
  participant W as Web (phone)
  P--)D: H-09/H-12 report (delta / temps / ok)
  D--)BUS: H-08 fact: Telemetry{printer, values, t}
  BUS--)FM: subscribe
  FM->>TE: H-05 Estimate(progress, layer index) → ETA
  FM--)BUS: TwinChanged{printer, delta, seq}
  BUS--)E: H-16 (filtered by role)
  E--)W: H-02 WS delta (coalesced, ≤ 2/s per printer)
  W->>E: H-02 reconnect since=seq
  E-->>W: replay or full snapshot
```

## CC-06 Pause, resume or cancel (UC-07)

```mermaid
sequenceDiagram
  autonumber
  participant W as Web
  participant E as Edge
  participant PM as PrintManager
  participant JA as JobAccess
  participant PA as PrinterAccess
  participant D as lay3r-deviced
  participant BUS as EventBus
  W->>E: H-01 POST /jobs/{id}/cancel (confirmed)
  E->>PM: H-04 Cancel(job, authority)
  PM->>JA: H-06 Owner(job). Is it the caller's job, or is the caller the owner?
  PM->>PA: Abort(printer, job)
  PA->>D: H-08 abort{job}
  D->>D: job is the one running? (no blind abort)
  D->>D: Bambu: MQTT stop / serial: stop stream + M104 S0 M140 S0 M107 + park
  D--)BUS: H-08 fact: PrintAborted
  BUS--)PM: subscribe
  PM->>JA: H-06 RecordTransition(Cancelled, actor, reason)
```

## CC-07 Add a Bambu printer (UC-10)

```mermaid
sequenceDiagram
  autonumber
  participant W as Web
  participant E as Edge
  participant FM as FleetManager
  participant PA as PrinterAccess
  participant D as lay3r-deviced
  participant FA as FleetAccess
  participant B as A1 mini
  W->>E: H-01 GET /printers/discover
  E->>FM: H-04 Discover()
  FM->>PA: Discover()
  PA->>D: H-08 discover
  B--)D: H-11 SSDP NOTIFY (serial, model, IP)
  D-->>PA: candidates
  PA-->>FM: candidates
  FM-->>E: candidates
  E-->>W: candidates
  W->>E: H-01 POST /printers {serial, ip, accessCode}
  E->>FM: H-04 Register(candidate, secret, authority=owner)
  FM->>PA: Probe(endpoint, credentials)
  PA->>D: H-08 probe
  D->>B: H-09 TLS handshake (record cert fingerprint, TOFU) + MQTT pushall
  B-->>D: report: firmware, nozzle, AMS, LAN/developer mode
  D-->>FM: identity + capabilities (Control / MonitorOnly)
  FM->>FA: H-06 Register(printer, cert pin, secret → Vault)
  FM->>PA: Connect(printer, endpoint, credentials, envelope)
  PA->>D: H-08 open session
```

## CC-08 Terminal command (UC-11)

```mermaid
sequenceDiagram
  autonumber
  participant W as Web
  participant E as Edge
  participant FM as FleetManager
  participant FA as FleetAccess
  participant PA as PrinterAccess
  participant D as lay3r-deviced
  participant P as Ender 5 Pro
  W->>E: H-01 POST /printers/{id}/commands "M104 S215"
  E->>FM: H-04 Execute(printer, command, authority)
  FM->>FA: H-06 Describe(printer) → envelope
  FM->>PA: Execute(command, authority)
  PA->>D: H-08 execute
  D->>D: envelope: S215 ≤ max 260 ✓, idle or allowed while printing ✓
  D->>P: H-12 N.. M104 S215*cs
  P-->>D: ok
  D-->>W: reply (via PA → FM → Edge)
  FM->>FM: Audit utility: append(actor, printer, command, reply)
```

## CC-09 Upload from a desktop slicer (UC-22) 🔎

```mermaid
sequenceDiagram
  autonumber
  participant S as Orca on laptop
  participant E as Edge (OctoPrint shim)
  participant PM as PrintManager
  participant TE as ToolpathEngine
  participant JA as JobAccess
  participant SM as SystemManager
  participant NA as NotificationAccess
  S->>E: H-03 POST /api/files/local (X-Api-Key, file, print=true)
  E->>PM: H-04 ImportArtifact(file, target printer from key/route, authority)
  PM->>TE: H-05 Analyse(file) → fingerprint from the G-code header
  PM->>JA: H-06 Draft + AttachArtifact (state Sliced)
  PM->>PM: print=true → state AwaitingConfirmation (never a direct start)
  PM--)SM: bus: AttentionNeeded(job, "confirm bed clear")
  SM->>NA: H-14 Notify(maker, push)
```

🔎 **Gap found:** a desktop slicer cannot confirm that the bed is clear. The `print=true` flag must not bypass the safety gate. Residue: the job enters `AwaitingConfirmation`, and the maker confirms on the phone. There is no opt-in that skips this: ADR-007 has no exceptions.

## CC-10 Sign in (UC-19)

```mermaid
sequenceDiagram
  autonumber
  participant W as Web
  participant E as Edge
  participant SM as SystemManager
  participant IA as IdentityAccess
  W->>E: H-01 POST /session {user, password}
  E->>E: rate limit per IP + user
  E->>SM: H-04 SignIn(credentials)
  SM->>IA: H-06 Verify(user, password) (Argon2id)
  IA-->>SM: principal + roles
  SM-->>E: session
  E-->>W: Set-Cookie (HttpOnly, Secure, SameSite=Strict)
```

## CC-11 Print finished → bed clear → next job (UC-06, UC-08) 🔎

```mermaid
sequenceDiagram
  autonumber
  participant D as lay3r-deviced
  participant BUS as EventBus
  participant PM as PrintManager
  participant JA as JobAccess
  participant FM as FleetManager
  participant FA as FleetAccess
  participant SM as SystemManager
  participant NA as NotificationAccess
  participant E as Edge
  participant W as Web
  D--)BUS: H-08 fact: PrintFinished(job)
  BUS--)PM: subscribe
  PM->>JA: H-06 RecordOutcome(job, success, duration)
  PM--)FM: bus: JobFinished
  FM->>FA: H-06 RecordReadiness(printer, AwaitingBedClear)
  PM--)SM: bus: JobFinished
  SM->>NA: H-14 Notify(maker, "Benchy is done on the X1C")
  W->>E: H-01 POST /printers/{id}/bed-clear {startNext: job}
  E->>FM: H-04 ConfirmBedClear(printer, startNext, authority)
  FM->>FA: H-06 RecordReadiness(printer, Ready)
  FM--)PM: bus: PrinterReady(printer, startNext=job)
  PM->>PM: CC-03 from Describe/Readiness onwards (status ≤ 5 s, CheckDispatch, Reserve, Deliver)
```

🔎 **Gap found:** "confirm bed clear" and "start the next queued job" are one human action in the UI (see the mockups). The architecture needs FleetManager to carry the intent (`startNext`) on the event, because it cannot call PrintManager directly. That stays within the rules: it is a queued manager-to-manager message.

## CC-12 Failure detected (M3, UC-17)

```mermaid
sequenceDiagram
  autonumber
  participant WM as WatchManager
  participant CA as CameraAccess
  participant VE as VisionEngine
  participant PA as PrinterAccess
  participant SM as SystemManager
  WM->>CA: H-17 Snapshot(printer) every n s while printing
  WM->>VE: H-05 Assess(image, printer thresholds)
  VE-->>WM: p(spaghetti)=0.93
  WM->>PA: Pause(printer, job) (never Abort)
  WM--)SM: bus: AttentionNeeded(snapshot)
```

## Gaps found by the chains

| # | Chain | Gap | Residue |
| --- | --- | --- | --- |
| G-1 | CC-03 | PrintManager needs readiness, but the twin lives in FleetManager. A direct call would break the rules | Readiness is **persisted** through `FleetAccess`. Freshness comes from `PrinterAccess.Status`. Managers share through resource access, not through calls |
| G-2 | CC-09 | `print=true` from desktop slicers would bypass the bed-clear gate | `AwaitingConfirmation` state, per-printer opt-in trust (audited) |
| G-3 | CC-11 | "Clear + start next" is one human action that spans two managers | Intent on the queued event `PrinterReady{startNext}` |
| G-4 | CC-03/04 | deviced must read the artifact without being able to write the blob store | deviced runs as its own OS user with **read-only** access to `blobs/artifacts`. The app passes a content hash, and deviced verifies it |
| G-5 | CC-08 | The audit write was missing from the first draft of the chain. Writing it through IdentityAccess would have made every manager depend on it | **Audit becomes a utility**: an append-only, hash-chained log. Every command-like manager operation ends with `audit.append(...)`. A test asserts it per endpoint |

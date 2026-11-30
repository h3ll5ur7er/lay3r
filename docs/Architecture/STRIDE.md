# STRIDE

A threat analysis for **every hop** of the [[Architecture/Call-chains]]. For each hop: **S**poofing, **T**ampering, **R**epudiation, **I**nformation disclosure, **D**enial of service and **E**levation of privilege. Each threat has a mitigation and a status.

In lay3r, "things that break in potentially dangerous ways" includes **physical harm**: heaters, moving axes, unattended operation. A threat that ends at a printer is rated at least **High** unless the firmware already prevents it.

**Status:** ✅ designed (in the architecture) · 🧪 verify in M0 · 📋 implementation rule (enforced by tests) · ⚠️ accepted risk.

[TOC]

## Assumptions and scope

- The home LAN is **semi-trusted**. It contains IoT devices, guests' phones and the kids' tablets. Being on the LAN is *not* authentication.
- Remote access goes over a VPN (Tailscale/WireGuard). Direct port forwarding is unsupported, and lay3r warns about it (S-25).
- Physical access to the server or a printer is out of scope.
- **Firmware thermal protection is a precondition.** lay3r adds safety layers. It never replaces the firmware's own protection.

## H-01 Browser → Edge (REST over HTTPS, TB-1)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | A device on the LAN impersonates a user, or reuses a stolen session | Sessions in HttpOnly, Secure, SameSite=Strict cookies with rotation. Argon2id passwords, login rate limit and lockout. HTTPS with a local CA or a Tailscale cert. A plain-HTTP "LAN mode" only when the owner explicitly enables it, with a warning | High | ✅ |
| T | A request is modified in transit. Cross-site request forgery from another tab | TLS. SameSite=Strict, plus an `Origin` check on every unsafe method. No state change on GET | High | ✅ 📋 |
| R | "I didn't cancel that print" | The Audit utility logs every command-like call with user, device and IP (G-5) | Medium | ✅ |
| I | Model files, camera snapshots and the network layout leak to a guest | Role checks per endpoint. Guests see their own requests and the dashboard only (no files, no terminal). Error messages without internals | Medium | 📋 |
| D | Huge uploads, slice storms, login brute force | Chunk and size limits, a per-user slice quota, rate limits, a bounded WorkQueue | Medium | ✅ |
| E | A maker calls owner endpoints (terminal, envelope edits) | Authorisation in the Edge **and** an `Authority` value passed to managers, which check again (defence in depth). Deny by default | High | ✅ 📋 |

## H-02 Browser ⇄ Edge (WebSocket live channel, TB-1)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Cross-site WebSocket hijacking (CSWSH) from a malicious page | Check `Origin` on the upgrade. Session cookie with SameSite=Strict. A one-time ticket from the REST API for the upgrade | High | ✅ |
| T | Commands injected through the socket | The socket is **server → client only**, apart from `subscribe`/`since`. Commands always go over REST (H-01) | Medium | ✅ |
| R | – | No commands, so nothing to repudiate | – | – |
| I | Telemetry and snapshots for printers the user may not see | Bus events are filtered by role before fan-out (H-16) | Low | 📋 |
| D | Many open sockets or slow consumers | A per-client bounded buffer. Slow clients get coalesced snapshots or are dropped. Connections are limited per user | Medium | ✅ |
| E | – | – | – | – |

## H-03 Desktop slicer → Edge (OctoPrint-compatible API, TB-8)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | A stolen API key is used from another device | Per-user keys, scoped (upload only), revocable, shown once and stored hashed. Optional IP pinning | Medium | ✅ |
| T | A G-code file crafted to exceed the printer's limits | Fingerprint from the header and the envelope check in deviced (H-08). Imported files go through ToolpathEngine analysis | High | ✅ |
| R | Uploads without attribution | The key maps to a user, and uploads are audited | Low | ✅ |
| I | `/api/version` reveals the software | It returns only what slicers need | Low | ⚠️ |
| D | Upload floods | Rate limit per key, size limit | Low | ✅ |
| E | **`print=true` starts a print without the bed-clear confirmation** | The job goes to `AwaitingConfirmation`, and a human confirms. No opt-in exception (ADR-007, gap G-2) | **High** | ✅ |

## H-04 Edge → Managers (in-process)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Edge code passes the wrong principal | `Authority` is an unforgeable type created only by the auth middleware (newtype with a private constructor) | Medium | 📋 |
| T | Unvalidated DTOs reach the domain | DTO → contract mapping validates. Contracts use typed values (`Temperature`, `PrinterId`), not strings | Medium | 📋 |
| R | – | Covered by the Audit utility in the managers | – | – |
| I | Internal errors bubble up to the client | Error taxonomy: managers return domain errors, and the Edge maps them to problem+json without internals | Low | 📋 |
| D | A long manager call blocks the async runtime | Blocking work goes through the WorkQueue or `spawn_blocking`. Timeouts on every manager call | Medium | 📋 |
| E | A manager trusts that the Edge checked authorisation | Managers re-check `Authority` against job ownership (CC-06) | Medium | ✅ |

## H-05 Manager → Engine (in-process)

Engines are pure activities. The main threats are **tampering through inputs** and **DoS through cost**.

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| T | A rule bug lets an incompatible artifact pass | Defence in depth: deviced re-checks (H-08). Shared `Fingerprint::admits` with a mismatch corpus test | High | ✅ 📋 |
| D | A pathological mesh or G-code makes analysis explode | Time and size budgets per call. Engines are cancellable | Medium | 📋 |
| others | Not applicable in-process | – | – | – |

## H-06 Access → SQLite and blob store (TB-6)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | – | – | – | – |
| T | Path traversal from file names in uploads or 3MF archives. SQL injection | **Content-addressed blobs**: the path is the hash, never a user string. Original names are metadata only. `sqlx` with bound parameters only. A lint bans string-built SQL | High | ✅ 📋 |
| R | A history entry is edited afterwards | Job transitions are append-only rows | Low | ✅ |
| I | Access codes and API keys readable in the DB or a backup | Vault: secrets encrypted with a key outside the DB (`/etc/lay3r/vault.key`, 0600). Key hashes only for API keys | High | ✅ |
| D | Disk full (S-09). Corruption after a power loss (S-07) | Quotas and a free-space preflight. SQLite WAL with `synchronous=NORMAL`, integrity check at boot | Medium | ✅ |
| E | Other local users read the files | Data directory 0700, owned by the `lay3r` user. deviced gets read-only access to artifacts only (G-4) | Medium | 📋 |

## H-07 SlicingEngine ← untrusted model files (in-process, formerly TB-5)

With [ADR-010](Decisions/ADR-010-Native-Rust-slicing-core.md) the slicer is our own Rust code, running in the app process. The external process boundary is gone. The threat moves to **parsing untrusted STL/3MF/OBJ** and to **generating safe G-code**.

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| T | **Settings that inject custom G-code.** Model metadata that sets start G-code | **Start and end G-code come only from owner-approved printer profiles.** Custom G-code fields from imported profiles or 3MF metadata need owner approval and are never taken silently | **High** | ✅ 📋 |
| T | **The slicer emits dangerous G-code** (moves outside the volume, travel through the part, absurd extrusion) | A G-code validator in ToolpathEngine checks every artifact before delivery (ADR-010). Differential tests against OrcaSlicer. The envelope in deviced remains the last gate | **High** | ✅ 🧪 |
| I | Path tricks in 3MF archives | Names from archives never become paths (content-addressed blobs, ADR-008) | Medium | ✅ |
| D | Pathological meshes (millions of triangles, zip bombs, degenerate geometry) exhaust CPU or RAM, or panic | Limits on size, triangles and compression ratio before parsing. Slicing runs in the WorkQueue with a time budget and cooperative cancellation. **Fuzzing** of the STL/3MF parsers and the layer pipeline (`cargo fuzz`). No `unwrap` on input-derived data | Medium | 📋 🧪 |
| E | A memory-safety bug in a parser gives code execution | Safe Rust only (`#![forbid(unsafe_code)]` in `lay3r-slicer` and its parsers). Dependencies vetted with `cargo deny` | Low | 📋 |

## H-08 App ⇄ lay3r-deviced (mutual TLS over the LAN, or a local socket, TB-2)

The **most safety-critical hop**: everything that reaches a heater passes here. Since [ADR-011](Decisions/ADR-011-Device-node-on-the-network.md) it can cross the network (Proxmox VM → Pi node).

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Another device on the LAN (or another local process) connects to deviced and sends commands. A rogue "app" or a rogue "node" | **Mutual TLS 1.3** with certificates pinned at pairing. The owner enters a one-time code shown by `lay3r-deviced --pair`. **SPAKE2** means no offline guessing, the code is single-use, and the confirmation binds both fingerprints (relays detected). Proven in [[Architecture/Spikes/Device-node-link]]. Local topology: a socket in `/run/lay3r/`, mode 0660, plus `SO_PEERCRED` | High | ✅ |
| T | Commands or artifacts modified on the way. A stale command replayed after a restart | Messages carry a `JobId`, a reservation token and a monotonic sequence. deviced rejects starts without a valid token and **verifies the artifact hash** before streaming | High | ✅ |
| R | deviced acted, but the app has no record | deviced keeps its own small append-only journal (commands, starts, aborts, resets) and the app reconciles from it | Medium | ✅ |
| I | Telemetry, file names and camera frames readable on the LAN | Encrypted by mutual TLS | Low | ✅ |
| D | The app floods deviced (an emergency stop stuck behind an upload). A protocol version mismatch after an update | **Separate control and bulk connections** (1.6 ms emergency stop during a 20 MB upload). | A bounded command queue per printer. A versioned protocol with a handshake: on mismatch deviced stays in monitor mode, and running streams continue | Medium | ✅ |
| E | The app (larger attack surface) is compromised and uses deviced to overheat a printer | **The safety envelope is enforced in deviced** (max temperatures, forbidden commands, no motion while printing) whatever the app says. Two tiers: **hard limits** live in a root-owned deviced config and cannot be changed through the app. The owner can only **tighten** limits in the UI (atomic reload, audited, MB-9) | **High** | ✅ 🧪 |

## H-09 deviced → Bambu MQTT (TLS, TB-3)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | A rogue device on the LAN poses as the printer (ARP spoofing, DHCP change) | TLS certificate **pinned on first use** and bound to the serial number (CN). A changed pin raises an alarm and stops control | High | ✅ 🧪 |
| T | Reports manipulated to fake "bed clear" or "finished" | TLS. The human bed-clear confirmation is not derived from reports | Medium | ✅ |
| R | – | deviced journal | Low | ✅ |
| I | The access code is sent over the LAN | Only inside TLS | Low | ✅ |
| D | The broker is overloaded (the printer's MQTT is weak). Reconnect storms | **One** MQTT session per printer, shared by all features. Exponential back-off. `pushall` at most every 5 minutes | Medium | ✅ |
| E | Other LAN clients with the access code control the printer (Bambu's model: anyone with the code) | ⚠️ We cannot fix this. Recommend an IoT VLAN with the printers reachable only from the lay3r host. Documented in the setup guide | Medium | ⚠️ |

## H-10 deviced → Bambu FTPS (implicit TLS, port 990)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Rogue FTPS endpoint | Same pinned certificate as MQTT | High | 🧪 |
| T | The file is altered on the printer's storage before the start | Upload, then the printer verifies the MD5 in the 3MF. We start right after the upload. The window is small | Low | ⚠️ |
| I | – | TLS | – | – |
| D | The SD card fills up on the printer | Delete our uploads after the print. Check free space via the report | Low | 📋 |
| E | Overwriting other files on the SD card | Unique file names in a `lay3r/` folder. Never delete files we did not create | Low | 📋 |

## H-11 Bambu SSDP discovery → deviced (UDP broadcast)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Fake announcements lure lay3r to a rogue host | Discovery only *suggests*. Registration needs the access code, and the TLS pin is shown to the owner | Low | ✅ |
| D | Broadcast floods | Rate-limited listener, deduplicated by serial number | Low | 📋 |

## H-12 deviced ⇄ serial printer (USB, TB-4)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | **The wrong printer sits behind the port** after a re-plug (S-03) | `/dev/serial/by-id` plus `M115` identity check before every delivery | **High** | ✅ |
| T | Line noise corrupts commands (S-04) | Line numbers and checksums on every line. Resend handling. Property tests | High | ✅ 📋 |
| R | Unclear whether a line was executed after a disconnect | Checkpoint of the last acknowledged line in the journal | Medium | ✅ |
| I | – | – | – | – |
| D | **Opening the port resets the board** (DTR, S-05). Host stutter causes blobs (T-06) | deviced opens each port once and keeps it open for its lifetime. **Never reopen while possibly printing.** HUPCL cleared, so a close does not reset. Note: Linux raises DTR on open, so the first open may reset (to verify in [[LAY-22]]). deviced at high priority, slicer niced | **High** | ✅ 🧪 |
| E | Dangerous G-code (EEPROM, heater limits) | The envelope check in deviced before the wire (H-08 E) | High | ✅ |

## H-13 deviced ⇄ Moonraker (HTTP/WS, TB-3), only if the Ender runs Klipper

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Moonraker without auth on the LAN can be driven by anyone | Recommend Moonraker's API key plus `trusted_clients` = the lay3r host only | Medium | ⚠️ |
| T/E | – | Envelope check in deviced as for serial | High | ✅ |
| D | – | Back-off, single session | Low | ✅ |

## H-14 NotificationAccess → internet providers (TB-7)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| S | Fake "print failed" messages to the user | Out of our hands for third-party channels (VAPID only authenticates our server to the push service, not the message to the user). Every message links back into lay3r, where the truth is shown | Low | ⚠️ |
| I | Notification content (model names, snapshots) leaks to providers | Text only by default. Snapshots only on the self-hosted channel (web push, a self-hosted ntfy). Tokens are kept in the vault | Medium | ✅ |
| D | A provider is down and blocks the workflow | Notifications are fire and forget through the WorkQueue with retry. They never block a manager | Low | ✅ |

## H-15 ArchiveAccess → USB stick or NAS (TB-6)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| T | Restoring a tampered backup | Signed manifest (HMAC with the vault key). Restore shows what will change | Medium | 📋 |
| I | Backups contain secrets (S-26) | The vault key is excluded by default, so secrets in the backup stay encrypted | High | ✅ |
| D | The NAS is gone and backups fail silently | Failed backups raise attention. A monthly restore test (checklist) | Medium | ✅ |

## H-16 EventBus → Edge → subscribers (in-process fan-out)

| | Threat | Mitigation | Risk | Status |
| --- | --- | --- | --- | --- |
| I | Events reach clients that may not see them | Every event carries a visibility (`Public`, `Owner`, `JobOwner(user)`). Filtering happens in the Edge before serialisation | Medium | 📋 |
| D | A slow subscriber blocks publishers | Bounded broadcast channels. Lagging subscribers resync from a snapshot. Publishers never wait | Medium | ✅ |
| T | A manager acts on a fact from an untrusted source | Only the managers and the fact publishers named in ADR-005 (PrinterAccess, and CameraAccess from M3) can publish, through typed publisher handles. Clients cannot publish | Low | ✅ |

## H-17 to H-19 (M3): camera, Spoolman, smart plugs

Analysed when M3 starts. Known items:

- **H-17 Camera:** the camera image is privacy-sensitive (it is a basement, but also a home). Streams only on demand, never to notification providers, and visible to the roles the owner chooses. Image decoders run in the VisionEngine sandbox.
- **H-18 Spoolman:** an API without auth on the LAN. Run it read-only by default.
- **H-19 Smart plugs:** **switching a printer off mid-print is itself a hazard** (a nozzle cooling on the part is harmless, but a hot bed relay may not be). Only "off after cool-down", or an emergency cut-off by explicit owner action.

## Top risks and their owners

| # | Risk | Hop | Mitigation status | Owner task |
| --- | --- | --- | --- | --- |
| 1 | App compromise used to overheat a printer | H-08 | Envelope in deviced ✅. Root-owned hard limits, tighten-only from the UI 🧪 | [[LAY-24]] |
| 2 | Wrong printer behind a USB port | H-12 | Identity check ✅ | [[LAY-22]] |
| 3 | DTR reset kills a print | H-12 | DTR off 🧪 | [[LAY-22]] |
| 4 | Remote start onto an occupied bed | H-01, H-03 | Human gate ✅ | [[LAY-32]], [[LAY-35]] |
| 5 | Rogue printer endpoint on the LAN | H-09, H-10 | TOFU pinning 🧪 | [[LAY-20]] |
| 6 | Our slicer emits unsafe G-code, or its parsers fail on hostile files | H-07 | G-code validator, differential tests, fuzzing 🧪 | [[LAY-27]] |
| 7 | Rogue node or rogue app on the LAN | H-08 | Mutual TLS pinned at pairing 🧪 | [[LAY-24]] |

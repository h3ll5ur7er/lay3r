# Device node link

**Question ([[LAY-24]], ADR-004, ADR-011):** can the app and a device node on another machine (Proxmox VM ⇄ Pi) talk safely and robustly? That means only paired peers, no lost or doubled facts across VM reboots, an emergency stop that never waits, and a footprint a Pi 2/3 can carry.

**Verdict: ✅ yes.** All of it works over real sockets in tests. Running it on the actual Pi is part of the hand-off ([[LAY-29]]).

[TOC]

## What was built

| Crate | Role |
| --- | --- |
| `backend/crates/node` (`lay3r-node`) | The node core, sans-IO: the **protocol** (versioned, length-prefixed JSON), the **journal** (sequence numbers, replay, gap detection), the **artifact cache** (chunked upload, incremental SHA-256, files named by hash), **printer sessions** (streamer + envelope + reservation per printer), and the **two-lane inbox** |
| `backend/hosts/deviced` (`lay3r-deviced`) | The binary: **mutual TLS 1.3** with pinned self-signed certificates (rustls with *ring*, which cross-compiles well to ARM), **SPAKE2 pairing**, a control/bulk connection model, journal broadcast, `--simulate N` virtual printers, `--report-rss` |

## Evidence (tests)

| Test | Shows |
| --- | --- |
| `pair_then_run_a_job_over_mutual_tls` | Pairing, then Hello → upload on the bulk connection → Deliver → Start → journal `Finished`, all over TLS |
| `a_wrong_code_fails_and_burns_the_code` | A wrong code fails, and the code is **single-use**: one online guess per code, no offline guessing (SPAKE2) |
| `an_unpaired_app_gets_nothing` | A certificate that is not paired gets no access |
| `a_node_with_another_certificate_is_refused_by_the_app` | The app's pin protects against a rogue node (S-53) |
| `a_returning_app_continues_exactly_where_it_left` | The app disconnects mid-print (a VM reboot, S-49). The node keeps printing. On return the journal replays from `since`: **no gap, no duplicate** |
| `emergency_stop_is_not_blocked_by_a_large_upload` | The emergency stop is accepted in **≈ 1.6 ms during a 20 MB upload** |
| Node tests (9) | Idempotent start, the reservation token, busy printers, the envelope checking every program line, no manual moves while printing, corrupted uploads rejected, abort makes the printer safe |
| Pairing tests (4) | Same code in any format pairs. A wrong code fails on both sides. **A relay with another certificate is detected**, because the confirmation binds both fingerprints |

## Findings that changed the design

1. **The priority lane needs its own connection.** A priority queue inside the node cannot help if the emergency stop sits behind 100 MB of upload in the same TCP stream (head-of-line blocking). Apps therefore use a **control** connection and a **bulk** connection. Measured: 1.6 ms during a 20 MB upload.
2. **Stream from disk, never hold a job in memory.** With 4 simulated printers each streaming a 200k-line job, the first version used **68 MB**, over the 50 MB budget for a 1 GB Pi. The node held every job twice: as bytes, and as one string per line. Now artifacts are written to the cache directory as they arrive (hashed incrementally), and the streamer pulls lines lazily. The 256-line history is all it keeps for resends. **Result: 17.4 MB** for 4 printers.
3. **The SPAKE2 confirmation binds both TLS fingerprints.** Without this, a man in the middle could relay the PAKE between two TLS sessions.

## Measurements

| What | Value (x86 dev container) | Note |
| --- | --- | --- |
| Emergency stop during a 20 MB upload | 1.6 ms | Loopback. The LAN adds about 1 ms |
| RSS, 4 printers streaming | 17.4 MB | Grows slowly until the journal holds 50 000 entries. Reduce to 10 000 on a Pi 2 |
| Release binary | 27 MB | With debug info. Stripped it is much smaller |

## Still open

- The real serial port I/O (a thread per port, `/dev/serial/by-id`, DTR) is part of the hand-off.
- The journal is in memory. Persisting it (append-only file) would survive a *node* restart (S-51).
- Cross-compiling for `aarch64` and `armv7`, and measuring on the Pi 3 (D-9).
- Pairing UI in the app: show the node's fingerprint, enter the code.

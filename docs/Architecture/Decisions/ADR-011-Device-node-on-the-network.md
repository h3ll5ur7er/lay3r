# ADR-011 The device node may run on another machine

- **Status:** accepted (owner decision D-5, 2026-11-30)
- **Context:** The owner runs Proxmox. The compute-heavy part of lay3r (web, slicing, database) fits a VM. The printers' USB cables end at a small, old Raspberry Pi (2 or 3) near the printers. A Pi 5 (8 GB, SD card only) is also available.
- **Decision:** `lay3r-deviced` (ADR-004) is a **device node** that can run on another machine:
  - **Topology A (recommended):** `lay3r` in a Proxmox VM (x86_64). `lay3r-deviced` on a Pi 3 (aarch64) or a Pi 2 (armv7) with the USB printers attached, and it also talks to the Bambu printers on the LAN.
  - **Topology B:** everything on the Pi 5. **Topology C:** everything on one PC, or Tauri embedded. All three use the same binaries and protocol.
  - **The node caches artifacts locally** before a print starts. A host-streamed print continues if the VM reboots or the network fails (new stressors N-1, N-2).
  - **The transport is mutual TLS** with certificates pinned when the node is paired. The owner enters a one-time pairing code shown by the node (`lay3r-deviced pair`). The protocol is versioned and message-based, as before.
  - **The node buffers telemetry and journal entries** while the app is unreachable, and replays them by sequence number when it is back.
  - **Two connections per app** (spike [[LAY-24]]): a *control* connection for commands and the journal, and a *bulk* connection for artifact uploads, so the emergency stop never waits behind upload bytes (head-of-line blocking).
  - **Pairing uses SPAKE2.** The confirmation binds both TLS certificate fingerprints, so the short code cannot be guessed offline and relays are detected.
  - **Jobs stream from the on-disk cache.** A node never holds a job in memory (measured: 17 MB for 4 streaming printers).
- **Consequences:** TB-2 becomes a network boundary ([[Architecture/STRIDE]] H-08 updated). There are cross-compilation targets for `aarch64-unknown-linux-gnu` and `armv7-unknown-linux-gnueabihf`. A Pi 2 has 1 GB of RAM, so deviced must stay small (a budget of < 50 MB RSS with 4 printers, verified in a spike).

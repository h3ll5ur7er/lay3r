# lay3r

**lay3r** is a self-hosted 3D-printing workshop in the browser. It runs on a Raspberry Pi 5 or an old desktop PC in the basement. You upload a model, slice it on the server, and send it to a printer. You can do that from any device on the network, and none of them needs a slicer installed.

> [!NOTE]
> Status: **Phase 1, architecture and design**, is complete and waiting for review. No product code exists yet. The next milestone is [[Roadmap|M0, spikes and de-risking]].

[TOC]

## The workshop

| Printer | Connection | Firmware / protocol |
| --- | --- | --- |
| Bambu Lab X1 Carbon | LAN (Wi-Fi/Ethernet) | MQTT over TLS on port 8883 and FTPS on port 990, in LAN-only mode with Developer Mode on |
| Bambu Lab A1 mini | LAN (Wi-Fi) | Same as the X1C. The camera uses a different protocol |
| Prusa MK3S+ | USB serial, connected to the server | Prusa firmware (a Marlin 1.x derivative) |
| Creality Ender 5 Pro, heavily modded | USB serial, connected to the server | Marlin 2.x or Klipper. **Open question**, see [[Open decisions]] |

## Where to start

- [[Vision]]: the problem, the goals and what lay3r is not.
- [[Brainstorming]]: every feature idea, prioritised.
- [[User stories]]: the use cases with acceptance criteria.
- [[Architecture]]: volatilities, the iDesign service architecture, residuality, Cynefin, call chains and STRIDE.
- [[Design]]: the design language and the GUI mockups.
- [[Development]]: coding guidelines and the repository layout.
- [[Roadmap]]: milestones M0 to M3 and how they are tracked as tasks.
- [[Open decisions]]: the decisions only the owner can make.

## Process

Architecture work is iterative. Each iteration is recorded in [[Architecture/Iterations]], and each decision is recorded as an ADR in [[Architecture/Decisions]]. The task board in `tasks/` follows the work. Each milestone is an epic folder.

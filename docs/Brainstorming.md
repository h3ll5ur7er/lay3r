# Brainstorming

Every feature idea for lay3r, grouped by theme. The owner already named three: the filament library, browser CAD and webcam features. Everything else came from walking through a print from idea to finished part, then through a week of running four printers.

**Priority** uses MoSCoW for the whole product (**M**ust, **S**hould, **C**ould, **W**on't for now). **Stage** is the milestone that first delivers it. ⭐ marks ideas that change the architecture even when they ship late, because they reveal a volatility. Those were carried into [[Architecture/Volatilities]].

[TOC]

## 1. Prepare: model → plate

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-01 | Upload STL, 3MF, OBJ (drag and drop, phone share sheet, paste URL) | M | M1 | 3MF keeps the colours, plates and per-object settings |
| B-02 | 3D viewer with orbit, lay on face, rotate, scale, mirror | M | M1 | In the browser with three.js. No install |
| B-03 | Auto-arrange and auto-orient on the plate | S | M2 | The slicer CLI already arranges. Orientation uses the slicer's `--orient` |
| B-04 | Several objects and copies per plate | S | M2 | |
| B-05 | Multi-plate projects (MakerWorld/Printables 3MF) ⭐ | S | M2 | Plates become a first-class concept |
| B-06 | STEP import | C | M3 | Needs a CAD kernel (OpenCascade). Same kernel as browser CAD |
| B-07 | Import by URL from Printables, Thingiverse or MakerWorld | C | M3 | The model is downloaded on the server. Licence metadata is kept |
| B-08 | Mesh repair (non-manifold, holes) | S | M2 | The slicer does it. We show the warnings |
| B-09 | Cut, split into parts, add mouse ears or a brim | C | M3 | |
| B-10 | Paint supports and seams | W | – | Big UX investment. Use the desktop slicer for that rare case |
| B-11 | Modifier meshes and per-object settings | C | M3 | |

## 2. Slice

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-20 | Server-side slicing with one click: printer, filament, quality | M | M1 (fake), M2 (real) | Core promise ⭐ (the slicer is a volatility) |
| B-21 | Profiles: printer, filament, process. Vendor defaults plus your own | M | M2 | ⭐ Profile formats differ between slicers |
| B-22 | Import profiles from Bambu Studio, OrcaSlicer and PrusaSlicer | S | M2 | You keep years of tuning |
| B-23 | Quick tweaks: layer height, infill, supports, brim, walls | M | M1 | The "simple mode" most prints need |
| B-24 | Expert mode: any setting of the engine | C | M3 | Generated from the engine's setting schema |
| B-25 | Time, filament and cost estimate before printing | M | M2 | |
| B-26 | G-code layer preview with feature colours, travel moves and a layer slider | M | M1 | Can run in the browser on any device |
| B-27 | Slice queue with progress and cancel | M | M2 | A Pi 5 is slow, so the UI must say so honestly |
| B-28 | Slice once, print anywhere compatible (same printer model) | S | M2 | ⭐ Artifact compatibility rules |
| B-29 | Offload slicing to a faster machine on the LAN (worker) | C | M3 | ⭐ Where slicing runs is a volatility |
| B-30 | Calibration wizards: temperature tower, flow, pressure advance, retraction | C | M3 | Generated models plus guided result entry |

## 3. Print

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-40 | Send to printer: Bambu by upload and start, serial by host streaming | M | M2 | ⭐ Delivery strategy differs per printer |
| B-41 | Upload to the printer's SD card and print from there (serial) | S | M2 | Survives a server reboot. Slow over 115200 baud |
| B-42 | Safety check before start: "bed is clear" confirmation, camera snapshot, filament match | M | M1 | Remote start must be deliberate |
| B-43 | Pause, resume, cancel, change speed, change temperature during the print | M | M2 | |
| B-44 | Print queue per printer, or "next free compatible printer" | S | M2 | ⭐ Scheduling policy |
| B-45 | Quiet hours / "finish by 7:00" / cheap-energy scheduling | C | M3 | |
| B-46 | Print history with outcome (success, failed, why), photo and re-print | S | M2 | |
| B-47 | Pre-print routine per printer (preheat, bed mesh, purge) | C | M3 | Usually in the start G-code. Exposed as a toggle |
| B-48 | Bambu AMS slot mapping to the plate's filaments | S | M2 | ⭐ Multi-material |
| B-49 | Recover after a power loss or server restart | S | M2 | Prusa power panic only covers SD prints |

## 4. Fleet and printers

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-60 | Fleet dashboard: every printer, state, progress, ETA, temperatures, loaded filament | M | M1 | Home screen |
| B-61 | Add a printer: Bambu by IP, serial number and access code; serial by port, auto-detected | M | M2 | ⭐ Protocols |
| B-62 | Stable printer identity across USB re-plugs (by-id path / serial number) | M | M2 | `/dev/ttyUSB0` moves around |
| B-63 | Manual control: jog, home, preheat, fans, load and unload filament | S | M2 | |
| B-64 | Terminal: raw G-code console with history and autocomplete | S | M2 | Admin only, with safety filters |
| B-65 | Macros: user-defined buttons (e.g. "PLA preheat", "park") | C | M3 | |
| B-66 | Temperature graphs (live and per print) | S | M2 | |
| B-67 | Maintenance tracker: print hours per nozzle, lubrication and belt reminders | C | M3 | |
| B-68 | Smart plug power control (Shelly, Tasmota, Home Assistant): power on before a job, off after cool-down | C | M3 | ⭐ Another device class |
| B-69 | Klipper/Moonraker printer support | S | M2 (if the Ender runs Klipper) | ⭐ |
| B-70 | Printer firmware info and warnings (e.g. Bambu firmware with authorization control) | S | M2 | |

## 5. Material: filament library (owner idea)

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-80 | Spool registry: material, brand, colour, diameter, price, purchase date | S | M3 | |
| B-81 | Remaining weight, subtracted automatically by the slicer estimate per print | S | M3 | Corrected by weighing |
| B-82 | Temperature ranges, drying instructions, bed type per filament | S | M3 | Linked to filament *profiles* |
| B-83 | Loaded spool per printer or AMS slot. Warns when a job needs more than is left | S | M3 | A minimal "loaded material" exists from M1, see [[Architecture/Iterations]] |
| B-84 | QR or NFC label per spool. Scan with the phone to load or assign | C | M3 | |
| B-85 | Bambu RFID spool data read from the AMS | C | M3 | |
| B-86 | Cost per print (material + energy + wear) | C | M3 | |
| B-87 | Low-stock alerts and a reorder list | C | M3 | |
| B-88 | Interoperate with **Spoolman** (an existing open-source spool manager) | C | M3 | ⭐ The inventory source is a volatility |
| B-89 | Dryer and humidity tracking | W | – | |

## 6. Design: browser CAD (owner idea)

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-100 | Primitives (box, cylinder, sphere, text) with boolean operations | C | M3 | Manifold (WASM) as the kernel |
| B-101 | Parametric templates: boxes with lids, cable clips, spacers, labels | C | M3 | Most household prints are one of these |
| B-102 | OpenSCAD customizer for `.scad` files (sliders from parameters) | C | M3 | Huge existing ecosystem |
| B-103 | Sketch and extrude (2D → 3D) | C | M3 | |
| B-104 | Send the design straight to Prepare | C | M3 | Integrates with the model library |

## 7. Watch: camera features (owner idea)

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-120 | Live view per printer (Bambu built-in camera, USB or IP webcams for the others) | S | M3 | ⭐ Camera protocols differ |
| B-121 | AI failure detection (spaghetti, detachment, blobs) with pause and notify | C | M3 | Human-in-the-loop first |
| B-122 | Timelapse, layer-triggered for serial printers | C | M3 | |
| B-123 | First-layer check | C | M3 | |
| B-124 | Snapshot at the end of a print, saved in the history | S | M3 | |
| B-125 | "Is the bed empty?" camera check before a remote start | C | M3 | Strengthens B-42 |

## 8. People, access and notifications

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-140 | Login, owner/admin account | M | M2 | |
| B-141 | Roles: admin, maker (can print), guest (can request) | S | M2 | |
| B-142 | Print requests: kids or guests submit a model, an admin approves | C | M3 | |
| B-143 | Audit log: who started, paused or cancelled what | S | M2 | |
| B-144 | Notifications: done, failed, needs attention. Through web push, ntfy, Telegram or e-mail | S | M2 | ⭐ Channels |
| B-145 | Remote access guide: Tailscale/WireGuard. No port forwarding | M | M2 | |
| B-146 | Installable PWA for phones, used as a "printer remote" | S | M2 | |

## 9. Integrations

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-160 | **OctoPrint-compatible upload API**, so desktop slicers can send to lay3r as a "physical printer" | S | M2 | Cheap: a small API, and it keeps the desktop slicer workflow |
| B-161 | Home Assistant: MQTT discovery of printers as devices | C | M3 | |
| B-162 | Webhooks and an open REST API (OpenAPI) | S | M2 | The Angular client uses the same API |
| B-163 | Prometheus metrics | C | M3 | |

## 10. Operations

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-180 | One-line install on Raspberry Pi OS and Debian. Docker image as an alternative | M | M2 | |
| B-181 | Backup and restore (database + library) to a USB stick or NAS | S | M2 | Pi SD cards die |
| B-182 | Storage housekeeping: quotas and clean-up of old G-code and timelapses | S | M2 | |
| B-183 | System health: CPU temperature, throttling, disk, memory | S | M2 | |
| B-184 | Self-update with rollback | C | M3 | |
| B-185 | Tauri desktop app: thin client to a server, or embedded server for local USB printing | C | M3 | Owner request |

## 11. Delight

| # | Idea | Prio | Stage | Notes |
| --- | --- | --- | --- | --- |
| B-200 | Progress shown as the object itself filling up layer by layer | M | M1 | Signature element, see [[Design/Design-language]] |
| B-201 | Statistics: hours printed, kg of filament, success rate per printer | C | M3 | |
| B-202 | "Printed this year" review | W | – | |
| B-203 | Keyboard shortcuts and a command palette (`Ctrl+K`) | S | M1 | Power users |
| B-204 | Sound and haptic cues on the phone for "done" | C | M3 | |

## What the brainstorm taught the architecture

1. **"Send to printer" is not one thing.** It means upload and start (Bambu), host streaming (serial Marlin), SD upload (serial Marlin) or an HTTP upload (Moonraker, PrusaLink). The delivery strategy belongs to the printer, not to the job.
2. **The slicer is a guest.** It will be swapped or upgraded, and it may run elsewhere. Its profiles are its own dialect.
3. **"Loaded material" exists long before the filament library.** The dashboard, the safety check and compatibility all need it. See iteration 4 in [[Architecture/Iterations]].
4. **Many device classes are coming:** printers, cameras, smart plugs, maybe scales. All of them are "devices on a transport with a quirky protocol".
5. **Safety is a feature.** It is not part of the error handling.

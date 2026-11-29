# User stories

The major use cases of lay3r, written as user stories with acceptance criteria. Each story has an ID (`UC-nn`) that the [[Architecture/Call-chains]] and the tasks refer to. The brainstorm items each story covers are listed as `B-nn` (see [[Brainstorming]]).

[TOC]

## Actors

| Actor | Who | Trust |
| --- | --- | --- |
| **Owner** | Runs the server and administers it. Primary daily user | Full |
| **Maker** | A household member who may print | Can prepare and start prints and control their own jobs |
| **Guest** | A visitor or a child | Can browse and *request* a print. An owner or maker approves it |
| **Desktop slicer** | Bambu Studio, Orca or PrusaSlicer on a laptop, uploading through the OctoPrint-compatible API | API key, maker rights |
| **Printer** | X1C, A1 mini (LAN), MK3S+ and Ender 5 Pro (USB). An external system | Untrusted input, physically dangerous output |
| **Slicer engine** | An external process (e.g. OrcaSlicer CLI) | Untrusted output, see [[Architecture/STRIDE]] |
| **Clock** | Timers for schedules, timeouts and housekeeping | System |

## Core loop: prepare → slice → print → watch

### UC-01 Upload a model
*As a maker, I want to drop a model file onto lay3r from any device, so that I can prepare it without a slicer on that device.* (B-01)

- **Given** an STL, 3MF or OBJ of up to 500 MB, **when** I drop it on any screen or share it from my phone, **then** it uploads with visible progress and opens in Prepare.
- Uploads resume after a dropped connection. The same file uploaded twice is recognised by its content hash and not stored twice.
- A broken or unsupported file gets a human message ("This 3MF is damaged: …"), never a stack trace.
- The model lands in the **library** with a thumbnail, whatever happens next.

### UC-02 Place models on the plate
*As a maker, I want to see the model on the bed of the chosen printer and orient, scale and arrange it, so that it fits and prints well.* (B-02 to B-05)

- The plate matches the selected printer's bed (180×180 for the A1 mini, 256×256 for the X1C, 250×210 for the MK3S+, 220×220 for the Ender 5 Pro, from the profile).
- Tools: lay on face, rotate, scale (uniform or by axis), mirror, duplicate, auto-arrange.
- Objects outside the printable volume are highlighted, and **Slice** says why it is disabled.
- A multi-plate 3MF shows its plates as tabs.

### UC-03 Slice
*As a maker, I want to slice with one click using sensible defaults for printer, filament and quality, so that I don't think about 400 settings.* (B-20, B-23, B-25, B-27)

- I pick a **printer** (or "any compatible"), a **filament** (preselected from what is loaded) and a **quality preset** (e.g. 0.20 mm Standard). Quick tweaks: supports, infill %, brim, walls.
- Slicing runs on the server and shows progress, an honest time estimate and **Cancel**.
- The result shows print time, filament length and weight, cost (M3) and warnings from the engine.
- Closing the browser does not lose the slice. I find it again under Jobs.

### UC-04 Preview the G-code
*As a maker, I want to scrub through the layers before I print, so that I catch missing supports or bad bridges.* (B-26)

- A layer slider and a move slider. Colour by feature type, speed or width. Travel moves can be toggled.
- It runs smoothly on a phone for a typical print (≈ 20 MB of G-code). For very large files it falls back to a coarser view.

### UC-05 Start a print
*As a maker, I want to send the sliced job to a printer and start it safely, so that it prints without me walking to the basement.* (B-40 to B-42, B-48)

- Only **compatible** printers can be chosen: same printer model and nozzle as the slice, filament type loaded or mapped (AMS).
- Before the start, lay3r asks me to confirm the **bed is clear**. In M3 it shows a camera snapshot. The printer's state is fresh, not older than 5 s.
- The delivery method is the printer's: for Bambu, upload over FTPS and start over MQTT. For serial printers, stream from the host or upload to SD first.
- After **Start** I see "Uploading → Heating → Printing" and can cancel at any stage.
- Two people cannot start jobs on the same printer at the same time. The second gets "Printer busy (started by Alex 10 s ago)".

### UC-06 Watch prints live
*As the owner, I want a live view of every printer, so that I know at a glance what is going on.* (B-60, B-66, B-200)

- The dashboard shows per printer: state, progress, layer x/y, time left and ETA, nozzle and bed temperatures, loaded filament colour and the current job thumbnail.
- Updates arrive within 1 s. A printer whose data is stale is marked as stale, never shown as fine.
- It works on a phone over the VPN with low bandwidth (deltas, not full state).

### UC-07 Control a running print
*As a maker, I want to pause, resume, cancel or tune a running print, so that I can react to problems.* (B-43)

- Pause, resume and cancel are available for my own jobs (and for every job if I am the owner). Cancel asks for confirmation.
- Speed (50 to 166 %), nozzle and bed temperature and fan can be tuned live within the printer's safety envelope.
- Every action is in the audit log.

### UC-08 Queue jobs
*As the owner, I want to queue jobs per printer or for "the next free compatible printer", so that the farm keeps printing.* (B-44, B-45)

- A queued job starts only after a person has confirmed the bed is clear for that printer. Automatic starts never happen unattended in M2.
- Jobs can be reordered, moved to another compatible printer and removed.
- M3: time windows (quiet hours, "finish by").

### UC-09 Review history and reprint
*As a maker, I want to see what I printed, how it went and print it again, so that repeat parts take one click.* (B-46)

- Every job has its model, settings, printer, filament, duration, outcome and end photo (M3).
- **Print again** reuses the sliced artifact if the target printer is compatible. Otherwise it re-slices with the same settings.
- I can mark an outcome as *failed*, with a reason (adhesion, spaghetti, layer shift, other).

## Fleet

### UC-10 Add and configure a printer
*As the owner, I want to add my printers once and have them stay connected, so that I never fiddle with ports again.* (B-61, B-62, B-69, B-70)

- **Bambu:** lay3r discovers printers on the LAN (SSDP). I enter the access code from the printer's screen. lay3r checks that LAN mode and Developer Mode are on and tells me in plain words if not.
- **Serial:** lay3r lists USB serial devices with their stable IDs (`/dev/serial/by-id/...`), probes them (`M115`) and proposes the model. Connecting never resets the printer during a print (the DTR problem, see [[Architecture/Printer-protocols]]).
- Each printer has a name, a colour, a printer profile (bed, nozzle, G-code flavour) and a **safety envelope** (max temperatures, forbidden commands).

### UC-11 Manual control and terminal
*As the owner, I want to jog, home, preheat, load filament and type G-code, so that I can maintain the printers remotely.* (B-63, B-64, B-65)

- Manual moves are disabled while a print runs.
- The terminal shows the printer's replies. Dangerous commands (e.g. `M502` factory reset, `M500` save EEPROM, temperatures above the envelope) need an extra confirmation, and only the owner role can send them.
- Commands sent and the printer's responses are logged.

### UC-12 Profiles
*As the owner, I want to manage printer, filament and process profiles, and import mine from Bambu Studio, Orca or PrusaSlicer, so that lay3r slices exactly like my desktop does today.* (B-21, B-22)

- Vendor profiles for all four printers come built in.
- I can import a profile bundle or a single profile. lay3r shows which settings it could not map.
- User profiles inherit from vendor profiles, and only the differences are stored.

## Material (M3)

### UC-13 Keep a filament library
*As the owner, I want a registry of all spools with remaining weight, price and temperatures, so that I know what I have and what a print costs.* (B-80 to B-88)

- Add a spool by scanning its QR or NFC label, or by hand: material, brand, colour, diameter, net weight, empty spool weight, price, linked filament profile.
- Remaining weight goes down by the slicer's estimate when a job completes, and by the printed fraction when a job fails. Weighing the spool corrects it.
- A warning before the start when the loaded spool has less than the job needs, plus a margin.

### UC-14 Load a spool into a printer
*As a maker, I want to tell lay3r which spool is in which printer or AMS slot, so that slicing and consumption tracking are right.* (B-83, B-85)

- Possible from the printer page, from the spool page and by scanning the spool's label next to the printer.
- For Bambu AMS slots with RFID, lay3r suggests the matching spool.

## Design (M3)

### UC-15 Create a simple model in the browser
*As a maker, I want to make a quick part (box, spacer, label, bracket) right in lay3r, so that I don't need a CAD program for trivial things.* (B-100 to B-104)

- Start from a template or a blank canvas. Primitives, booleans, text and parameters with sliders.
- The result is saved to the library as 3MF with its parametric source, so it can be edited again later.
- **Print** opens Prepare with the design on the plate.

## Watch (M3)

### UC-16 Watch the camera
*As the owner, I want a live picture of each printer, so that I can check a print from the couch.* (B-120, B-124)

- The X1C streams over RTSPS and the A1 mini over its JPEG protocol. Other printers use a USB or IP camera.
- The video is only fetched while someone watches. The dashboard uses snapshots every few seconds.

### UC-17 Detect failures
*As the owner, I want lay3r to notice spaghetti and pause the printer, so that a failed print doesn't waste a night and a spool.* (B-121)

- Detection runs locally. A confident detection **pauses** the print and notifies me with a snapshot. It never cancels automatically.
- I can mark a detection as false, and that feeds the threshold per printer.

### UC-18 Timelapse
*As a maker, I want a timelapse of my print, so that I can share it.* (B-122)

## People and operations

### UC-19 Sign in and roles
*As the owner, I want accounts with roles, so that guests cannot start prints and every action is traceable.* (B-140, B-141, B-143)

- The first start creates the owner account (setup wizard). Passwords are hashed with Argon2. Sessions use HttpOnly, SameSite=Strict cookies.
- Optional: trust the LAN for read-only viewing (a kiosk tablet in the basement).

### UC-20 Request a print (guest)
*As a guest, I want to request a print of a model, so that the owner can print it for me.* (B-142)

### UC-21 Get notified
*As the owner, I want a push message when a print finishes, fails or needs attention, so that I don't keep checking.* (B-144)

- Channels: web push (PWA), ntfy, Telegram and e-mail, configured per user and per event type.

### UC-22 Send from a desktop slicer
*As a maker who still slices on the laptop for special cases, I want to send to lay3r as if it were OctoPrint, so that I keep one queue and one history.* (B-160)

- lay3r implements the subset of the OctoPrint API that slicers use (`/api/version`, `/api/files/local` upload with `print=true`), authenticated with a per-user API key.

### UC-23 Back up and restore
*As the owner, I want automatic backups of the database, profiles and library, so that a dead SD card costs me nothing.* (B-181)

### UC-24 Run on the desktop (Tauri)
*As the owner, I want a desktop app that either connects to my server or runs a local one for a USB printer on the go, so that I can use lay3r without the basement server.* (B-185)

### UC-25 Power printers on and off
*As the owner, I want lay3r to switch a printer's smart plug on before a job and off after it has cooled down, so that the old printers don't idle all day.* (B-68)

## Coverage

| Milestone | Stories |
| --- | --- |
| M1 (clickable mock, fake back ends) | UC-01, 02, 03, 04, 05, 06, 07, 09, 10 (UI only) |
| M2 (real printers) | UC-01 to UC-12, UC-19, UC-21, UC-22, UC-23 |
| M3 (advanced) | UC-13 to UC-18, UC-20, UC-24, UC-25 |

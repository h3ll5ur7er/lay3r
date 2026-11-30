# Printer protocols

What we know about talking to each printer, and what still has to be verified. The architecture treats every row of this page as a **volatility**: it lives inside one adapter of PrinterAccess (see [[Architecture/Service-architecture]]).

> [!WARNING]
> Bambu's LAN protocol is undocumented and reverse-engineered by the community. Bambu has restricted it before. Each claim below marked **verify** is a task in [[Roadmap|M0]] ([[LAY-20]]).

[TOC]

## Bambu Lab X1C and A1 mini (LAN)

| Aspect | Detail | Status |
| --- | --- | --- |
| Mode | **LAN-only mode** with **Developer Mode** enabled, on firmware with Bambu's *authorization control* (since early 2025). Without Developer Mode, third-party control commands are rejected and only Bambu Connect / Bambu Studio may control the printer. Developer Mode turns off the cloud features, Bambu Handy included | verify per firmware version |
| Status and control | MQTT 3.1.1 over TLS, port **8883**. User `bblp`, password = the 8-character LAN access code. Topics `device/<serial>/report` (printer → us) and `device/<serial>/request` (us → printer). `{"pushing":{"command":"pushall"}}` asks for the full state. After that, reports are partial deltas that must be merged | verify |
| TLS | The printer presents a certificate issued by Bambu's own CA, with the serial number as the CN. It is not trusted by a default trust store. We **pin** it on first use (TOFU) and alarm when it changes | verify |
| File upload | FTPS with implicit TLS, port **990**, same credentials. It writes to the SD card (X1C) or the internal storage/SD (A1 mini) | verify |
| Start | `{"print":{"command":"project_file","param":"Metadata/plate_1.gcode","url":"file:///sdcard/<name>.3mf","subtask_name":…,"use_ams":…,"ams_mapping":[…],"bed_leveling":true,"timelapse":false,…}}` | verify field set per model |
| Job format | **Sliced 3MF** (`.gcode.3mf`): a ZIP with `Metadata/plate_N.gcode`, its MD5, plate JSON and thumbnails. Plain `.gcode` is possible (`gcode_file` command), but some features need the 3MF | verify which slicers write a 3MF the printer accepts |
| Control | `pause`, `resume`, `stop`, `print_speed` (levels 1 to 4), `gcode_line` (raw G-code, e.g. temperatures) | verify |
| Camera | X1C: RTSPS on port **322** (`/streaming/live/1`) when "LAN live view" is enabled. A1 mini: a proprietary JPEG-frame stream over TLS on port **6000** | verify (M3) |
| Discovery | SSDP-style broadcasts on UDP **2021** with the serial number, model and IP | verify |
| AMS | Reported in `print.ams`: trays with type, colour and RFID data. The X1C has an AMS (owner to confirm). An AMS lite is optional on the A1 mini | owner to confirm |

## Prusa MK3S+ (USB serial)

| Aspect | Detail |
| --- | --- |
| Link | USB CDC serial through the Einsy board's ATmega32U2 at **115200 baud**, 8N1 |
| Reset on connect | Opening the port raises **DTR**, which resets the ATmega2560. **That kills a running SD print.** Linux raises DTR on every open, so the main defence is to **open once and never reopen while a print may be running**. deviced keeps the port open for its whole lifetime and clears HUPCL so that a close does not reset either. The board's start-up banner reveals a reset. This is a well-known pitfall and the reason for the residue in [[Architecture/Residuality-analysis]] (S-05). Exact behaviour to verify in [[LAY-22]] |
| Flow control | Line-based "send one line, wait for `ok`". Lines carry numbers and checksums (`N123 G1 X10*57`). The printer asks with `Resend: N` after a checksum error. `busy: processing` keeps us waiting during long moves. `echo:` and `//action:` lines are out-of-band |
| Robust streaming | Learned in [[Architecture/Spikes/Serial-streaming]]: line noise produces **stray `ok`s** (a `*` flipped into a newline gives an `Unknown command` + `ok`). So resends are served from a history of sent lines, `Error … Last Line` counts as a resend request, and every job ends with an `M400` sentinel plus a mis-numbered probe that reveals the printer's real last line |
| Telemetry | `M105` polling (or `M155 S2` auto-report where supported), `M27` SD progress, `M73` to show our progress on the LCD |
| Identity | `M115` returns the firmware name, version and capabilities. The USB serial number identifies the board |
| SD print | Upload with `M28`/`M29` over 115200 baud ≈ 5 to 10 KB/s (a 10 MB file takes about 20 min). Printing from SD survives a host crash and allows Prusa's power-panic recovery |
| Format | Plain ASCII G-code (`.gcode`). Binary G-code (`.bgcode`) is only for newer Prusa printers |

## Creality Ender 5 Pro, heavily modded (USB serial)

| Variant | What changes |
| --- | --- |
| **Marlin 2.x** | Same protocol family as Prusa. Possibly `ADVANCED_OK` (reports free buffer slots, so several lines can be in flight), `M155` auto-report, host action commands. The STM32-based 4.2.x boards do **not** reset on DTR |
| **Klipper** | Then we do not talk G-code over serial at all. We talk HTTP and WebSocket JSON-RPC to **Moonraker**: upload `/server/files/upload`, start `printer.print.start`, subscribe to `printer.objects.subscribe`. Klipper runs on its own host (often a Pi), and lay3r becomes a client of it |

> [!IMPORTANT]
> **Decided (D-1):** the Ender runs **stock Creality firmware** (Marlin), with a Micro Swiss direct drive, a hardened steel nozzle and a bed levelling sensor. It shares the Marlin serial adapter with the Prusa. Assume stock Creality builds have **no `EMERGENCY_PARSER`, no `ADVANCED_OK` and maybe no `M155`**: the adapter must work with plain ping-pong and `M105` polling. Depending on the board (1.1.x ATmega with CH340, or 4.2.x STM32), the DTR reset applies too. To check with `M115` at hand-off.

## Cross-cutting rules that follow

1. **Never trust a stale state.** Every telemetry value carries a timestamp. The UI shows it as stale after 5 s (serial) or 10 s (MQTT).
2. **Pin the device's identity.** Bambu by certificate and serial number, USB by the `/dev/serial/by-id` path and `M115`. A different printer on "the same" port is a different printer.
3. **The artifact must match the printer.** The sliced artifact carries a fingerprint (printer model, nozzle, G-code flavour), and the adapter refuses a mismatch. See ADR-006 in [[Architecture/Decisions]].
4. **The safety envelope is checked in the adapter**, the last place before the wire: max temperatures and forbidden commands per printer.
5. **The emergency stop is only as fast as the firmware.** Marlin acts on `M112` immediately only when built with `EMERGENCY_PARSER`. Otherwise it waits behind the commands already in the printer's buffer. Onboarding checks this (`M115` capabilities), and the latency is measured at the printer. On Bambu, `stop` is the same command as stopping a job.

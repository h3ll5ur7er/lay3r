# Hand-off

**Switching to the local machine with the printers ([[LAY-29]], decision D-4).**

Everything that can be built and proven without hardware is done (see [[Architecture/Spikes]]). The remaining M0 questions need the real printers. This page says what to set up, which commands to run, and what to bring back. Plan for 1–2 hours, with someone at the printers.

[TOC]

## What is ready

| Tool | What it does |
| --- | --- |
| `lay3r-probe serial <port>` | Prusa and Ender: does opening the port reset the board, firmware and capabilities (`M115`), protocol round trips. **No heating, no motion** |
| `lay3r-probe bambu <ip> <serial> <access-code>` | X1C and A1 mini: TLS fingerprint, MQTT login, firmware versions, live state, whether Developer Mode is on. **Read-only, sends no print commands** |
| `lay3r-slice-dev <model.stl> --printer mk3s\|ender5 --print <port>` | **The first real print by lay3r**: slices with our own core, validates, asks you to confirm the bed is clear, streams over USB. While printing: `p` pause, `r` resume, `a` abort (heaters off, lift, motors off), `!` emergency stop |
| `lay3r-probe virtual-printer` | A simulated printer on a pseudo-terminal, to rehearse all of the above without hardware |

## Set up once

1. **A Linux machine** with USB cables to the MK3S+ and the Ender, on the same LAN as the Bambu printers. Any of these works: the desktop, a Proxmox VM with USB passthrough, the Pi 5, or a Pi 3 with 64-bit Raspberry Pi OS. (The final topology from D-9 can come later in M2.)
2. Packages, Rust, your user in the `dialout` group (log out and in again afterwards), and Claude Code:

   ```bash
   sudo apt install -y git build-essential pkg-config python3-pil
   ```

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   ```bash
   sudo usermod -aG dialout "$USER"
   ```

3. Get the code and build the tools. On a Pi 3 the build takes a while, so start it first:

   ```bash
   git clone https://github.com/h3ll5ur7er/lay3r.git && cd lay3r && git checkout claude/jolly-thompson-mv08a6
   ```

   ```bash
   cd backend && cargo build --release -p lay3r-deviced -p lay3r-slice-dev
   ```

4. **Bambu printers (D-10):** write down the IP, the serial number and the access code (printer screen: Settings → LAN Only / Network). For the A1 mini, turn on **LAN Only** and **Developer Mode** if you follow the recommendation. The X1C can stay as it is: it will show as monitor-only.

## The session

Run from `backend/`. Each step records a transcript in `fixtures/transcripts/` for the contract tests.

1. **Find the serial ports:**

   ```bash
   ls -l /dev/serial/by-id/
   ```

2. **Probe each serial printer** (idle, bed empty, no heating):

   ```bash
   mkdir -p fixtures/transcripts && ./target/release/lay3r-probe serial /dev/serial/by-id/<prusa-port> --reopen --out fixtures/transcripts/mk3s-probe.jsonl
   ```

   ```bash
   ./target/release/lay3r-probe serial /dev/serial/by-id/<ender-port> --reopen --out fixtures/transcripts/ender5-probe.jsonl
   ```

   If `reset on open` says **YES**, that is expected for the Einsy board on the first open. `reset on re-open` should say **no**.

3. **Probe each Bambu printer** (read-only, 30 s):

   ```bash
   ./target/release/lay3r-probe bambu <a1-ip> <a1-serial> <a1-code> --out fixtures/transcripts/a1mini-probe.jsonl
   ```

   ```bash
   ./target/release/lay3r-probe bambu <x1c-ip> <x1c-serial> <x1c-code> --out fixtures/transcripts/x1c-probe.jsonl
   ```

4. **First golden print: a 20 mm calibration cube** (≈ 16 min, 3.5 g of PLA, 215 °C / 60 °C, 0.2 mm, 2 walls, 15 % infill). PLA loaded, bed clean, **someone watching the first layer**:

   ```bash
   ./target/release/lay3r-slice-dev fixtures/models/calibration-cube-20.stl --printer mk3s --print /dev/serial/by-id/<prusa-port>
   ```

   Then the same on the Ender with `--printer ender5`. If the first layer looks too close or too far, type `a` and Enter to abort. The Ender profile only homes (`G28`) and does no bed mesh: tell me if your firmware expects `G29` or `M420 S1`.

## What to bring back

- The terminal output of every step (paste it into a comment or a file in `fixtures/transcripts/`), and the `.jsonl` transcripts. Commit them.
- Photos of the two cubes (top, sides, first layer). These are the first data points of the golden-print set (ADR-010).
- Anything odd: noises, stalls, unexpected resets, error lines.

Then start Claude Code in the repository on that machine and say "continue from the hand-off". I will turn the transcripts into contract tests, fix what the hardware revealed, and continue with M1 and M2 against the real printers.

## Safety rules

- The probes do not heat and do not move. Only `--print` does, and only after you type `yes`.
- Stay with the printer during every print in this session. Firmware thermal protection stays the real safety layer.
- The emergency stop `!` halts the firmware. The printer then needs a reset (power or knob).

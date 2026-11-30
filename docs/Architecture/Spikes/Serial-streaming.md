# Serial streaming

**Question ([[LAY-22]]):** can lay3r stream G-code to stock Marlin-family firmware (Prusa MK3S+, Ender 5 Pro) so reliably that no line is ever lost or executed twice, even over a noisy USB line?

**Verdict for the cloud part: ✅ yes, against a simulator.** The host protocol is a sans-IO state machine, and it is proven against a virtual Marlin with **200 000 random noise scenarios**: corrupted lines, lost transmissions, lost replies, both firmwares, windows of 1 to 3. In every one, every program line was executed **exactly once, in order**. The hardware questions (DTR behaviour, throughput, `EMERGENCY_PARSER`) move to the hand-off ([[LAY-29]]).

[TOC]

## What was built

| Crate | Role |
| --- | --- |
| `backend/crates/access/printer` (`lay3r-printer-access`) | `marlin::Streamer`: the host protocol. `envelope::Envelope`: the two-tier safety envelope (MB-9) |
| `backend/crates/sim` (`lay3r-sim`) | `VirtualMarlin`: Prusa and Creality behaviour, written independently of the host side so it can act as the oracle |

The streamer has no I/O. deviced feeds it received lines (`on_line`), asks what to send (`poll_transmit`) and reports silence (`on_timeout`). This is what makes 200 000 scenarios run in 15 seconds.

## What the property test found

The test (`tests/stream_against_sim.rs`) found **three real defects in the first design** within seconds. Each one is a situation that happens on real USB lines:

1. **A stray `ok` from line noise.** A single bit flip turns `*` (0x2A) into a newline (0x0A). The firmware then sees two lines: the command without its checksum (rejected, with a resend request) and the checksum digits as a line of their own. Real Marlin answers that line with `Unknown command` **and an `ok`**. That extra `ok` can acknowledge a line the firmware never executed, and the firmware later asks for a line the host had already forgotten. Result: an endless resend loop. **Fix:** a **history** of the last 256 sent lines that answers every resend request, as OctoPrint does.
2. **A lost `Resend:` line.** The `Error: … Last Line: n` line that comes before it carries the same information, so it is now treated as the resend request. The request is handled once, whichever of the two lines arrives.
3. **The end of the job is not observable.** If the very last line is lost and a stray or delayed `ok` is mistaken for its acknowledgement, nothing follows that would expose the gap. **Fix:** a numbered `M400` sentinel ends every job. Then a deliberately mis-numbered probe (`N<n+1000> M105`) makes the firmware report `Last Line: n`. The job is *finished* only if that is the sentinel. Otherwise the missing lines are resent from the history.

The test also found a fidelity bug in the simulator itself (long commands such as `G28` and `M109` must queue later commands, not drop an `ok`). It was fixed so the simulator behaves like the firmware's command buffer.

## Protocol rules (as built)

- `M110 N0` first. Every line has a line number and a checksum.
- On a resend request (from `Error … Last Line` or `Resend:`): acknowledge the lines in flight below *n*, resend from the history, and skip the one `ok` that follows.
- On a timeout: resend the oldest unacknowledged line. That is safe because the firmware rejects duplicates and asks for the next line. `busy: processing` postpones the timeout.
- A `start` banner in the middle of a job means a **reset**: the job fails, and nothing more is sent.
- Halts and thermal errors stop the stream. `//action:pause` (filament runout) pauses it.
- Priority commands (tune, pause sequences) go before the next program line. **The emergency stop jumps every queue** and is sent unnumbered as `M112`. Whether the firmware acts on it immediately depends on `EMERGENCY_PARSER` (checked at the hand-off).
- **The envelope** refuses temperatures above the limits and blocked commands (`M500`, `M502`, `M997`, …). The owner can only tighten the limits.

## Serial port layer and probe tool

- `hosts/deviced/src/serial.rs`: the TTY is opened with `std::fs` and configured through termios, with no `unsafe`. Raw 8N1, `CLOCAL`, **`HUPCL` cleared** (closing does not drop DTR), and reads that return after 100 ms. A reader thread splits lines.
- `tests/serial_pty.rs`: **a full job streamed over a real pseudo-terminal** to the virtual Marlin. Every line arrives exactly once, in order.
- `lay3r-probe serial <port> [--reopen] [--out transcript.jsonl]` answers the hardware questions below and records a transcript for contract tests. It does not heat or move. `lay3r-probe virtual-printer` serves a simulated printer on a pseudo-terminal, so the probe and deviced can be tried without hardware. Against it the probe measures 1 681 round trips/s.

## Open for the hand-off (real hardware)

| Question | Why it matters |
| --- | --- |
| Does the first open of the port reset the Einsy (Prusa) and the Creality board? Is HUPCL cleared on close? | S-05: never lose a print to a reconnect |
| Throughput: lines per second achieved with window 1 vs 2–3, on dense G-code (curves with 0.3 mm segments) | Stutter blobs if the host is slower than the printer |
| `M115` output and capabilities of both firmwares (`EMERGENCY_PARSER`, `AUTOREPORT_TEMP`, `ADVANCED_OK`) | Emergency-stop latency, temperature polling |
| Real noise: hours of streaming on the actual USB cables, counting resends | Confirms the simulator's fault model |

## How to run

```bash
cd backend && cargo test -p lay3r-printer-access -p lay3r-sim
```

```bash
cd backend && PROPTEST_CASES=200000 cargo test --release -p lay3r-printer-access --test stream_against_sim
```

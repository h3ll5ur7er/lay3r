# Vision

## The problem today

- Two separate tool chains: Repetier Server for the Prusa and the Ender, and Bambu Studio for the X1C and the A1 mini.
- Every device that prepares a print needs a slicer installed, configured and kept in sync. That means profiles, printer definitions and versions on every machine.
- Printer state, history and material live in several places, and some only in someone's head.

## The goal

One place in the house for everything about printing:

1. **Upload, slice, print.** Upload a model from any browser, a phone included. It is sliced on the server with the right profile and goes to the chosen printer in under a minute of human time.
2. **One view of the fleet.** Bambu and USB printers look and behave the same in the UI. The protocol differences stay hidden.
3. **Daily-driver quality.** The owner uses lay3r every day, so it has to be fast, calm, beautiful and trustworthy. It must not look like an engineering prototype.
4. **Safe by default.** A remote start must never surprise anyone. A print on the wrong printer, an occupied bed or a typo in a G-code macro must not cause damage.
5. **Local first.** No cloud account and no internet connection are needed. Remote access goes over the owner's VPN.

## Success measures

| Measure | Target |
| --- | --- |
| Clicks from "file on phone" to "printing" with defaults | 5 or fewer |
| Time to slice a typical part (50k triangles) on a Pi 5 | 60 s or less, and the UI tells you how long it will take |
| Telemetry latency from printer to browser | 1 s or less on the LAN |
| Host-streamed prints lost to the software (not the printer) | 0 in M2 soak tests (24 h) |
| Repetier Server and Bambu Studio still needed day to day | No, after M2 |

## Non-goals (for now)

- Matching every feature of OrcaSlicer or PrusaSlicer. Our own slicing core ([[Architecture/Decisions/ADR-010-Native-Rust-slicing-core]]) covers the household 80 % first and grows from there.
- A cloud service or multi-tenant SaaS.
- Resin printers, lasers and CNC. The architecture must not rule them out, see [[Architecture/Residuality-analysis]].
- Replacing printer firmware safety. Thermal runaway protection stays in the firmware.

# Notices and attribution

lay3r is licensed under AGPL-3.0-or-later (see `LICENSE`, ADR-012).

## Third-party material in this repository

| Material | Licence | Where |
| --- | --- | --- |
| Genbeya agent skill and AGENTS.md block | MIT-0 | `.claude/skills/genbeya`, `.agents/skills/genbeya`, `AGENTS.md` |
| Instrument Sans, Instrument Serif, JetBrains Mono | SIL OFL 1.1 | `design/mockups/assets/fonts/` |
| Lucide icons (subset) | ISC | `design/mockups/assets/icons.js` |

## Algorithms ported or adapted

Code ported or adapted from other projects carries a header comment naming the source. It is listed here:

| lay3r file | Source project | Licence |
| --- | --- | --- |
| `backend/crates/slicer` (flow model, wall spacing) | Slic3r / PrusaSlicer flow math (`Flow::spacing`): re-implemented from the published formula, no code copied | AGPL-3.0 (reference) |
| `docs/Architecture/Printer-protocols/Bambu-LAN.md` (protocol facts) | open-bamboo-networking by ClusterM (research notes and sources, read as documentation, no code copied) | AGPL-3.0-or-later (reference) |
| `backend/crates/engines/toolpath` (junction deviation) | Marlin planner (`junction_deviation`): re-implemented from the documented model | GPL-3.0 (reference) |

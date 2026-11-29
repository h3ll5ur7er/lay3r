# Design language

[TOC]

## Principles

1. **The object is the interface.** People think in parts ("the gear cup"), not in job IDs. Every job is shown as its model. Progress is the model itself, filling up layer by layer.
2. **Calm by default, loud only when needed.** A printing workshop is mostly fine. Neutral surfaces carry the normal state. Colour is spent on what matters: heat, attention and the filament itself.
3. **Honest data.** Every number has a source and an age. Stale values look stale. Estimates say they are estimates ("about 50 s on the Pi").
4. **Safety is visible.** Bed-clear confirmations, fingerprints and limits are shown as calm, first-class UI, never buried in error dialogs.
5. **One gesture for the common path.** Drop file → Slice → Print. Done → "Bed is clear — start next". Everything else is one level deeper.
6. **Same app on every screen.** Desktop, phone PWA, kiosk tablet and Tauri share one Angular code base with responsive shells. They are not separate apps.

## Colour

| Token | Basement (dark, default) | Studio (light) | Used for |
| --- | --- | --- | --- |
| `--bg` / `--surface` | `#121110` / `#1a1917` | `#f3f0ea` / `#fbfaf7` | Warm graphite and paper. Never blue-black, never pure white |
| `--text` | `#efebe4` | `#1c1a17` | |
| `--hot` | `#ff6a3d` | `#e5512a` | **The only accent.** Heat, "live", the primary action |
| `--wait` | `#f2bf4b` | `#b9861a` | Needs a human (bed clear, low filament) |
| `--ok` | `#7fd3a6` | `#2f9e6b` | Ready, verified |
| `--bad` | `#ff5d63` | `#d9363e` | Errors, the emergency stop |
| Filament colours | from the printer or the spool | same | **Identity**: each printer shows the colour it has loaded |

The G-code feature colours (outer wall, inner wall, infill, skirt, travel) form their own tuned set, so the preview reads as one family and not as a rainbow.

## Type

| Role | Typeface | Why |
| --- | --- | --- |
| UI | **Instrument Sans** (400 to 700) | Precise, friendly, slightly condensed. Lets dense panels breathe |
| Display | **Instrument Serif** (incl. italic) | Big percentages, greetings and page titles. The editorial touch that keeps lay3r from looking like every dashboard |
| Data | **JetBrains Mono** | Temperatures, layers, durations. Tabular figures that do not jitter as values tick |

> [!WARNING]
> Instrument Serif draws a "1" that looks like an "l" ("A1" reads as "Al"). Never use the display face for names or identifiers, only for numbers and prose headings. Found in the mockups.

All three are SIL OFL fonts and are bundled with the app, so no font CDN is needed.

## Signature elements

- **Layer-fill progress.** The job's own model, flat-shaded in the filament colour, fills from the bottom. The unprinted part is a ghost silhouette, and the current layer is a thin, glowing hot line. Used on cards, the printer page and the phone.
- **The live layer.** A top-down view of the layer being printed, rebuilt from the G-code and the printer's position. This is real data, available without a camera.
- **Fingerprint tags.** Small tags (`X1C · 0.4 mm · Bambu 3MF · sha 9f3c…`) make "this file belongs to that printer" visible.
- **The bed.** A soft, gridded build plate with the printer's name printed on the edge, like a real PEI sheet.

## Shape, space and motion

- Radii: 22 (sheets), 16 (cards), 11 (controls), 8 (small). Hairline borders. Depth comes from tone, not from shadows. Only floating elements cast a shadow.
- An 8 px spacing grid. Cards use 16 to 18 px padding. Pages use a 32 px gutter on desktop and 14 to 18 px on phones.
- Motion (M1): numbers *tick*, they don't jump. The layer fill rises with a 300 ms ease. Live dots breathe slowly (2 s). Everything respects `prefers-reduced-motion`.

## Accessibility

- Contrast is at least 4.5:1 for text in both themes. State is never shown by colour alone: every pill has a word, and dots sit next to labels.
- The whole app works from the keyboard, with a command palette (`⌘K`). Visible focus rings use the `--hot` colour.
- Touch targets are at least 40 px on the phone.

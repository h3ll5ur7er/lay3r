# Coding guidelines

How we write code for lay3r. This page applies to people and coding agents alike. It is short on purpose. Where a rule can be checked by a tool, the tool enforces it, so the review can focus on design.

[TOC]

## Craft principles

| Principle | What it means here |
| --- | --- |
| **TDD** | Red → green → refactor. A test exists before the code that makes it pass. Bugs get a failing test first. For protocol work, the test runs against the **simulator** (virtual Marlin on a pseudo-terminal, fake Bambu MQTT/FTPS), not real hardware |
| **SRP** | One reason to change per module. In iDesign terms, one volatility per service. Within a crate, one concept per module |
| **OCP** | New printers, slicers and channels arrive as **new adapters** behind an existing trait. Adding the Moonraker adapter must not touch FleetManager |
| **LSP** | Every `PrinterAccess` adapter passes the same contract test suite (`contracts/tests/printer_access.rs`). If an adapter cannot honour a verb, it says so in `Capabilities`. It never pretends |
| **ISP** | Small traits shaped by their consumers. Managers depend on the verbs they use, not on an "everything" trait |
| **DIP** | Managers depend on traits in `contracts`, never on adapters. Wiring happens only in the host crates (`edge`, `deviced`) |
| **DRY / WET** | Duplicated *knowledge* is a bug: the fingerprint rule exists once (`Fingerprint::admits`). Duplicated *code* may stay until the third time (the rule of three). Tests may repeat themselves for readability |
| **YAGNI** | Build what the current milestone needs. Volatilities get an **interface** early (cheap) and the **second implementation** only when it is needed. Example: `RemoteWorker` is a trait slot in M2 and code in M3 |
| **KISS** | Choose the boring option. SQLite before Postgres. A single binary per process. No microservices |
| **Boy scout rule** | Leave the code a little cleaner, within the scope of the task |

## Rust (backend)

- **Toolchain:** stable, pinned in `rust-toolchain.toml`. `cargo fmt`. `cargo clippy --all-targets -- -D warnings -W clippy::pedantic`, with a few documented allowances.
- **Errors:** `thiserror` for typed errors inside the crates. `anyhow` only in binaries and tests. **No `unwrap()`/`expect()` outside tests**, except for proven invariants with a comment. Clippy's `unwrap_used` is denied in library crates.
- **Types:** newtypes for units and IDs (`Celsius`, `Millimetres`, `PrinterId`, `JobId`). Raw `f32` temperatures do not cross module boundaries. Use typestate where a sequence matters (`Connection<Probed>` → `Connection<Ready>`).
- **Async:** `tokio`. Never block the runtime: blocking I/O goes through `spawn_blocking` or a dedicated thread (serial I/O runs on its own thread in deviced). Every await on I/O has a timeout. Cancellation through `CancellationToken`.
- **Time:** only through the `Clock` utility. No `SystemTime::now()` in logic, so tests control time.
- **Safety-critical code** (`access/printer`, `hosts/deviced`): no `unsafe`, no panics on input from devices, property tests (`proptest`) for parsers and the streaming state machine, fuzzing (`cargo fuzz`) for the G-code and MQTT parsers.
- **SQL** only in `access/*` crates, with `sqlx` compile-time checked queries. Migrations are reversible.
- **Dependencies:** `cargo deny` for licences, advisories and bans. deviced keeps a deliberately small dependency set.
- **Architecture check:** `cargo xtask arch` verifies the iDesign call rules from the crate graph. CI fails on a violation.

## Angular (frontend)

- **Current Angular**, standalone components, **signals** for state, zoneless change detection, `OnPush` everywhere, the new control flow (`@if`, `@for`).
- **No business rules in the client.** Components render state and send intents. The generated API client (from OpenAPI) is the only way to talk to the backend.
- **Structure:** `core/` (API, live channel, auth), `design-system/` (tokens and primitives: button, pill, card, seg, slider, layer-progress), `features/<area>/` (smart container + dumb presentational components), `shared/`.
- **Capabilities drive the UI.** Never `if (printer.model === 'X1C')`. A lint rule forbids comparing against printer models in templates and components.
- **3D and G-code** work runs in Web Workers (parsing, geometry). three.js only behind a `Viewport` component.
- **Styling:** design tokens from [[Design/Design-language]] as CSS custom properties. No hard-coded colours outside the token file. Both themes are tested.
- **Accessibility:** axe checks in the component tests. Keyboard paths are part of the e2e tests.

## Tests

| Level | Tooling | What |
| --- | --- | --- |
| Unit | `cargo test`, Vitest | Engines (pure), state machines, parsers, components |
| Property and fuzz | `proptest`, `cargo fuzz` | Serial resend logic, the G-code parser, MQTT report merging |
| Contract | Shared suites in `contracts` | Every adapter of a trait passes the same suite. Event payloads have consumer-driven tests |
| Integration | Simulators | deviced ↔ virtual Marlin (pseudo-terminal), deviced ↔ fake Bambu (MQTT + FTPS), SlicingEngine ↔ the real Orca CLI on golden models |
| Recorded traffic | Fixtures | Real Bambu and Prusa sessions recorded in M0 and replayed in CI (S-02) |
| End-to-end | Playwright | Main user journeys against the simulated fleet, plus screenshots for visual review |
| Soak | Simulator + hardware | 24-hour streaming soak in M2 (target: 0 lost prints) |

A test name says what the behaviour is: `rejects_artifact_for_other_nozzle`, not `test_fingerprint_3`.

## Workflow

- Branch per task: `LAY-<n>-short-name`. Commits are small and named after their task: `LAY-22: Resend after checksum error`.
- **Definition of done:** tests are green (including the architecture check). The docs and wiki are updated if behaviour or architecture changed. The task is ticked and moved to `review`. UI changes come with before and after screenshots. The author has self-reviewed the diff.
- Architecture changes get an entry in [[Architecture/Iterations]] and, when they decide something, an ADR.
- No secrets in the repository. The Bambu access codes used in tests are fake.

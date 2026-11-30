# Development

[SUBPAGES]

- [[Development/Coding-guidelines]]: craft principles, Rust and Angular rules, tests, workflow.
- [[Development/Hand-off]]: the switch to the local machine with the printers (M0 hardware checks).

## Repository layout (target)

```text
.genbeya.yml, AGENTS.md, CLAUDE.md   project tracking and agent instructions
docs/                                 the wiki (this)
tasks/                                the task board, one folder per milestone
design/mockups/                       Phase 1 static mockups (open index.html)
tools/residuality/                    residuality data + generator
backend/                              Rust workspace (from M0), see Architecture/Service-architecture
frontend/                             Angular 22 workspace (M1 started): see frontend/README.md
desktop/                              Tauri shell (M3)
```

## Useful commands (today)

```bash
python3 tools/residuality/residuality.py
```

This regenerates the incidence matrix after editing `tools/residuality/stressors.yaml`.

```bash
python3 design/mockups/tools/gen_art.py
```

This regenerates the mockup artwork.

```bash
node design/mockups/tools/screenshot.js docs/images/mockups 2
```

This renders the mockups to PNG with Playwright. Convert them to WebP before committing.

## M1 progress

The Workshop dashboard runs as the real Angular app against the simulated fleet: live progress, the bed-clear gate, pause and resume, and the phone layout. It has unit tests (Vitest) and end-to-end tests on desktop and phone (Playwright).

![Workshop in the Angular app](images/app/m1-workshop.webp)

![Workshop on a phone](images/app/m1-workshop-phone.webp)

# Development

[SUBPAGES]

- [[Development/Coding-guidelines]]: craft principles, Rust and Angular rules, tests, workflow.

## Repository layout (target)

```text
.genbeya.yml, AGENTS.md, CLAUDE.md   project tracking and agent instructions
docs/                                 the wiki (this)
tasks/                                the task board, one folder per milestone
design/mockups/                       Phase 1 static mockups (open index.html)
tools/residuality/                    residuality data + generator
backend/                              Rust workspace (from M0), see Architecture/Service-architecture
frontend/                             Angular workspace (from M1)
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

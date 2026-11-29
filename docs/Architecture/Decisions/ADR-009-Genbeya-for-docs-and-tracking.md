# ADR-009 Genbeya for documentation and tracking

- **Status:** accepted (owner's choice)
- **Decision:** The wiki lives in `docs/` and the tasks in `tasks/`, both as plain Markdown managed with Genbeya (`.genbeya.yml`). Milestones are epic folders, and tasks carry a `milestone` field. Commits name their task (`LAY-12: …`). Agents use the Genbeya skill (`.claude/skills/genbeya`).
- **Consequences:** The documentation is versioned with the code and reviewed in the same pull requests.

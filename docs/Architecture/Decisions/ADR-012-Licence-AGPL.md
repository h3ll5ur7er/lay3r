# ADR-012 Licence: AGPL-3.0-or-later

- **Status:** accepted (owner decision D-8, 2026-11-30)
- **Context:** lay3r is a homelab tool, not a product. The owner wants to use the best references for the slicing core and the Bambu protocol. Those are libslic3r (PrusaSlicer, OrcaSlicer, Bambu Studio) and community re-implementations of Bambu's networking layer, which are AGPL/GPL licensed.
- **Decision:** lay3r is licensed **AGPL-3.0-or-later** (`LICENSE`). Code ported or adapted from AGPL/GPL-compatible projects keeps its attribution in a header comment and in `NOTICE.md`.
- **Consequences:** We may study and port libslic3r algorithms and protocol re-implementations freely. Anyone running a modified lay3r as a network service must offer its source, which is irrelevant for a private homelab.

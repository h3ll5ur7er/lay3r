# ADR-003 Slicer as an external process (OrcaSlicer CLI by default)

- **Status:** superseded by [ADR-010](ADR-010-Native-Rust-slicing-core.md) (owner decision D-2, 2026-11-30). OrcaSlicer is kept only as a reference and a test oracle.
- **Context:** Writing a slicer is years of work (a Non-goal in [[Vision]]). Mature slicers are AGPL-3.0 C++ code bases. We need profiles for the X1C, the A1 mini, the MK3S+ and the Ender 5 Pro, and output the Bambu printers accept (sliced 3MF).
- **Options:**
  1. **OrcaSlicer CLI**: vendor profiles for all four printers, writes Bambu-compatible sliced 3MF, community-maintained. ARM64 Linux availability to verify.
  2. **PrusaSlicer CLI**: very stable CLI, official ARM64 builds. No Bambu 3MF output, and Bambu profiles are third-party.
  3. **CuraEngine**: a headless engine by design. No Bambu output, and a different profile world.
  4. **WASM slicer in the browser**: no server load, but weak on phones and immature.
- **Decision (proposed):** run **OrcaSlicer CLI** as a sandboxed child process behind `SlicingEngine`. PrusaSlicer is the fallback adapter. The process boundary means no linking, which keeps AGPL obligations away from lay3r's own code.
- **Consequences:** We depend on Orca's CLI stability (S-11): pin the version and run golden-slice tests. If there is no ARM64 build, build from source or use the `RemoteWorker` adapter (S-12).

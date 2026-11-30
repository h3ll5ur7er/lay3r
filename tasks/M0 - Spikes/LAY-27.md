---
id: LAY-27
title: "Spike: native Rust slicing core (vertical slice)"
type: spike
status: review
priority: high
milestone: M0
area: slicing
---
ADR-010. Prove that a Rust core can slice the household 80 % fast and correctly, end to end, before investing in it.

**Time box:** 4 days. **Output:** the crate `lay3r-slicer`, a finding page `docs/Architecture/Spikes/Native-slicer.md`, benchmarks, preview images of the produced G-code.

- [x] STL import (binary + ASCII), shared mesh-import module, limits
- [x] Layering: triangle–plane intersection, chaining segments into closed loops, polygons with holes
- [x] Perimeters by inward offsets (`clipper2-rust`)
- [x] Top and bottom solid layers (region difference between layers), sparse rectilinear infill
- [x] Skirt, retraction, travel, extrusion math (E from width × height × length)
- [x] Marlin-flavour G-code with the start and end G-code from a printer profile
- [x] G-code validator (bounds, extrusion sanity) + layer analysis
- [x] Benchmarks on generated models (vase, gear cup, phone stand) on x86, and a forecast for the Pi
- [ ] Differential check against OrcaSlicer, if its CLI can run in CI (moved to [[LAY-42]])

Result: [[Architecture/Spikes/Native-slicer]]. Verdict: works for stage 1. Golden prints on real printers come at the hand-off ([[LAY-29]]).

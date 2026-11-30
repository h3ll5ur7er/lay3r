---
id: LAY-27
title: "Spike: native Rust slicing core (vertical slice)"
type: spike
status: todo
priority: high
milestone: M0
area: slicing
---
ADR-010. Prove that a Rust core can slice the household 80 % fast and correctly, end to end, before investing in it.

**Time box:** 4 days. **Output:** the crate `lay3r-slicer`, a finding page `docs/Architecture/Spikes/Native-slicer.md`, benchmarks, preview images of the produced G-code.

- [ ] STL import (binary + ASCII), shared mesh-import module, limits
- [ ] Layering: triangle–plane intersection, chaining segments into closed loops, polygons with holes
- [ ] Perimeters by inward offsets (`clipper2-rust`)
- [ ] Top and bottom solid layers (region difference between layers), sparse rectilinear infill
- [ ] Skirt, retraction, travel, extrusion math (E from width × height × length)
- [ ] Marlin-flavour G-code with the start and end G-code from a printer profile
- [ ] G-code validator (bounds, extrusion sanity) + layer analysis
- [ ] Benchmarks on generated models (vase, gear cup, phone stand) on x86, and a forecast for the Pi
- [ ] Differential check against OrcaSlicer, if its CLI can run in CI

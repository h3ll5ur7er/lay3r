---
id: LAY-42
title: "Native slicing core: stage 1 production features"
type: feature
status: backlog
milestone: M2
area: slicing
---
Grow [[LAY-27]] into the stage-1 feature set of ADR-010: perimeters, top and bottom, infill, skirt and brim, retraction, cooling, Bambu 3MF packaging. Golden-slice and differential tests, G-code validator.

- [ ] Differential tests against OrcaSlicer in CI (layers, volume, time, bounds)
- [ ] Gap fill, connected infill, travel routing (gaps 1–2 in [[Architecture/Spikes/Native-slicer]])
- [ ] Fuzzing of the parsers and the pipeline
- [ ] Golden prints on the MK3S+ and the Ender

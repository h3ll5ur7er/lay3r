# Native slicer

**Question ([[LAY-27]], ADR-010):** can lay3r slice in-process with its own Rust core, correctly and fast enough for a Pi, without an external slicer?

**Verdict: ✅ yes, for stage 1.** A vertical slice from STL to validated Marlin G-code works end to end. It extrudes the right amount of plastic, and it is fast: 150k triangles in 0.42 s on 4 x86 cores. The remaining risk is *print quality on real printers*, which only golden prints can answer. That moves to the hand-off ([[LAY-29]]).

[TOC]

## What was built

| Crate | Role in the architecture | Tests |
| --- | --- | --- |
| `backend/crates/mesh` (`lay3r-mesh`) | The **shared mesh import** (residue of hidden coupling ME–SE): STL binary and ASCII, limits checked before parsing, vertex merging, volume, closedness | 8 |
| `backend/crates/slicer` (`lay3r-slicer`) | **SlicingEngine core**: layer plan, cross-sections, walls, top and bottom skins, rectilinear infill, skirt, retraction, Marlin G-code. `#![forbid(unsafe_code)]` | 28 |
| `backend/crates/engines/toolpath` (`lay3r-toolpath`) | **ToolpathEngine**: G-code analysis, a Marlin-style look-ahead time estimate, and the **validator** (bounds, max Z, temperatures, extrusion rate) | 8 |
| `backend/devtools/slice-dev` | Dev tool that orchestrates both engines (it plays PrintManager for the spike) | – |

The pipeline is: place on bed → layer plan → **cross-sections** (triangles bucketed per layer, segments chained by mesh edge, even-odd normalisation, small gaps closed) → **walls** (Clipper2 offsets with the Slic3r flow model) → **skins** (an area is solid if any of the next `top` or previous `bottom` layers do not cover it) → **infill** (scanline hatching, alternating 90° per layer) → **ordering** (inner walls first, outer wall with a rear seam, boustrophedon infill) → **G-code**. The section, wall, skin and infill stages run in parallel per layer with `rayon`.

## Correctness evidence

- **Volume conservation:** at 100 % infill the extruded plastic equals the model's volume. Cube: within the test band of 0.95 to 1.03. Twisted planter: 295 700 mm³ extruded for 294 718 mm³ of model (**ratio 1.003**). This checks the flow model, the wall spacing, the skins and the infill together, with no oracle needed.
- **Validator:** all three fixture models pass the envelope check for both the MK3S+ and the Ender 5 Pro. The validator found one real calibration issue right away: Prusa's own intro line extrudes 0.31 mm of filament per mm, so the threshold moved to 0.5 mm/mm, which still catches unit errors by orders of magnitude.
- **Unit tests** for each stage: sections of tubes have holes, plane-on-vertex handling, open meshes do not panic, wall areas, overhang areas become solid, infill splits around holes, cancellation, models that do not fit, retraction only when crossing walls.
- **Look-ahead time estimate:** before the planner, the low-poly planter (616 triangles) estimated 4 h 35 m and the high-poly one (154k) 8 h 36 m, because it stopped at every vertex. With Marlin's junction-deviation model both estimate **≈ 4 h** (3 h 59 m vs 4 h 03 m).

## Pictures

![Gear tower](../../images/spikes/slicer-gear.webp)

![Phone stand: the top skin of the base slab is solid where the back does not cover it](../../images/spikes/slicer-stand.webp)

![Twisted planter: bottom skin](../../images/spikes/slicer-planter.webp)

## Performance

Intel Xeon @ 2.3 GHz, 4 threads, release build. MK3S+, 0.20 mm, 2 walls, 15 % infill.

| Model | Triangles | Layers | Slice time | Filament | Estimated print time |
| --- | --- | --- | --- | --- | --- |
| Phone stand | 36 | 384 | 19 ms | 39 g | 3 h 01 m |
| Twisted planter | 616 | 560 | 44 ms | 76 g | 3 h 59 m |
| Gear tower | 2 936 | 460 | 160 ms | 82 g | 5 h 29 m |
| Planter, high-res | 154 076 | 560 | **418 ms** (850 ms on 1 thread) | 80 g | 4 h 03 m |

Forecast for a Pi (to be measured at hand-off): a Pi 5 is roughly 2–3× slower than this Xeon per core, a Pi 3 roughly 8–10×. The high-res model lands at about 1 s on a Pi 5 and a few seconds on a Pi 3. The [[Vision]] target is ≤ 60 s for a typical part on a Pi 5, which leaves more than an order of magnitude of headroom. The single-threaded G-code writing stage now dominates (260 ms) and is easy to optimise if needed.

## Known gaps (stage 1 backlog, ordered)

1. **Thin features:** regions narrower than the walls get no extrusion (no gap fill, no variable-width walls). Next: gap fill, later Arachne-style walls.
2. **Retractions:** still many on models with many islands (gear tower: 11k). Next: connected infill (zig-zag along the wall) and "avoid crossing walls" travel routing.
3. **Supports and bridges:** none yet. The feature capability is off. Next: overhang detection, grid supports, bridge direction.
4. **Seam:** rear seam only. Next: nearest, aligned and random strategies.
5. **Bambu output:** Marlin flavour only. The Bambu sliced-3MF packaging and start G-code come with the Bambu spike ([[LAY-20]]).
6. **3MF and OBJ import** go into `lay3r-mesh`.
7. **Differential tests against OrcaSlicer** (ADR-010 guard rail 1) are not set up yet. They need the Orca CLI in CI, so they are planned as part of [[LAY-42]].
8. **Fuzzing** of the STL parser and the pipeline (`cargo fuzz`, STRIDE H-07).

## How to reproduce

```bash
python3 tools/fixtures/gen_models.py --hires
```

```bash
cd backend && cargo test && cargo build --release -p lay3r-slice-dev
```

```bash
cd backend && ./target/release/lay3r-slice-dev fixtures/models/gear-tower.stl --printer mk3s --out /tmp/gear.gcode
```

```bash
python3 tools/gcode/preview.py /tmp/gear.gcode /tmp/gear.png --layer 120
```

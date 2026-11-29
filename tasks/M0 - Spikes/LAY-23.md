---
id: LAY-23
title: "Spike: plate editor and G-code preview in the browser"
type: spike
status: todo
milestone: M0
area: frontend
---
**Time box:** 2 days. **Output:** a finding page under `docs/Architecture/Spikes/`, recorded fixtures, a verdict (works / caveats / no + plan B).

- [ ] three.js plate with STL/3MF load, lay flat, rotate, arrange
- [ ] G-code parser in a Web Worker, layer geometry for 20 MB and 100 MB files
- [ ] Mid-range phone: frame rate and memory
- [ ] Decide: client-side parsing vs server layer index (`ToolpathEngine.LayerGeometry`)

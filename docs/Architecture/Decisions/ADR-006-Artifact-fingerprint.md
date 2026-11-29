# ADR-006 Artifact fingerprint, checked twice

- **Status:** accepted
- **Context:** G-code for one printer can destroy another (S-19). Nozzles get swapped (S-18), and USB ports move around (S-03).
- **Decision:** Every artifact carries a fingerprint: printer model, nozzle diameter, G-code flavour, bed size, the engine and its version, and the content hash. `Fingerprint::admits(&PrinterProfile)` lives in `contracts`. CompatibilityEngine calls it for the UX (with reasons), and deviced calls it again right before the wire.
- **Consequences:** A G-code file imported without a recognisable header (from the OctoPrint API) gets a fingerprint from its analysis, or it is marked *unverified* and needs explicit owner confirmation.

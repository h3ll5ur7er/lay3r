# ADR-007 A human gate before every start

- **Status:** accepted
- **Context:** A remote start onto an occupied bed damages the printer and the part (S-28). Slicers can request `print=true` (gap G-2).
- **Decision:** A printer leaves `AwaitingBedClear` only through an explicit human confirmation, made in the UI or the PWA by someone allowed to print on it. No start path bypasses it. In M3 a camera snapshot is shown with the confirmation. Unattended auto-start is a later, per-printer opt-in, and only with a camera bed check.
- **Consequences:** One extra tap. The mockups make it fast: "Bed is clear — start next".

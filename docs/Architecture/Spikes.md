# Spikes

Findings of the M0 spikes. Each spike answers one risky question with working code, measurements and a verdict.

[SUBPAGES]

| Spike | Task | Verdict |
| --- | --- | --- |
| [[Architecture/Spikes/Native-slicer]] | [[LAY-27]] | ✅ Works. Stage-1 quality still to prove on real prints |
| [[Architecture/Spikes/Device-node-link]] | [[LAY-24]] | ✅ Mutual TLS + SPAKE2 pairing, journal replay, emergency stop in 1.6 ms during an upload, 17 MB for 4 printers |
| [[Architecture/Spikes/Serial-streaming]] | [[LAY-22]] | ✅ Proven against a simulator (200 000 noise scenarios). Hardware checks at the hand-off |

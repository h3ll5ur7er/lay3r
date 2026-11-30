# ADR-004 Device host process (lay3r-deviced)

- **Status:** accepted, and extended by [ADR-011](ADR-011-Device-node-on-the-network.md): deviced may run on another machine. Its protocol gets a spike ([[LAY-24]]).
- **Context:** Serial printers are fed line by line by the host for hours. A crash, an update or a redeploy of the web app would kill the print (S-06, S-47). Test stressor T-14 later confirmed the residue. We will redeploy often during M2.
- **Decision:** All printer sessions run in a separate, small, rarely updated process, `lay3r-deviced`. The app talks to it over a versioned protocol on a Unix socket (peer credentials checked). deviced enforces the safety envelope and keeps a journal. It has read-only access to artifacts.
- **Consequences:** Two processes to supervise (systemd). The contract must be message-shaped, which it already is (V-21). In Tauri embedded mode both run in one process, which is acceptable there.

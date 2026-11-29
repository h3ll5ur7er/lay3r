# ADR-001 Toolstack

- **Status:** accepted (owner's choice, 2026-11-29)
- **Context:** lay3r is used every day, runs on a Raspberry Pi 5 (aarch64) or an x86 desktop, and needs a rich 3D UI on phones and desktops.
- **Decision:**
  - **Frontend:** Angular (current major, standalone components, signals, zoneless change detection), three.js for 3D, a custom design system (no off-the-shelf Material look).
  - **Backend:** Rust (stable). `tokio`, `axum` (HTTP and WebSocket), `sqlx` + SQLite, `serialport`/`tokio-serial`, `rumqttc` (MQTT with rustls), an FTPS client with implicit TLS, `tracing`, `utoipa` (OpenAPI) → generated TypeScript client.
  - **Desktop:** Tauri 2, wrapping the same Angular build. It can embed the backend for local USB printing.
- **Consequences:** One language per side. Rust gives a small, fast, memory-safe device host on the Pi. Angular's opinionated structure suits a long-lived app. The cost: two ecosystems to keep current (S-41), mitigated by Renovate and pinned toolchains.

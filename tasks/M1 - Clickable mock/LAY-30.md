---
id: LAY-30
title: Rust workspace skeleton, call-rule check, OpenAPI
type: chore
status: in-progress
milestone: M1
area: backend
depends_on: [LAY-11]
---
Crates per service ([[Architecture/Service-architecture]]), `cargo xtask arch`, contracts crate, OpenAPI → TS client generation, CI.

Started with the spikes: Cargo workspace (`backend/`) with crates per service, clippy pedantic, `#![forbid(unsafe_code)]`. Still to do: the `cargo xtask arch` call-rule check, OpenAPI, CI.

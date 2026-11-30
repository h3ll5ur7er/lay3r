//! `lay3r-deviced` — the device node (ADR-004, ADR-011): printer sessions behind mutual TLS.
#![forbid(unsafe_code)]

pub mod bambu;
pub mod client;
pub mod frame;
pub mod pairing;
#[cfg(unix)]
pub mod serial;
pub mod server;
pub mod tls;

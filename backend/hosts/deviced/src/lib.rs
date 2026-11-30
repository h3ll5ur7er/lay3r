//! `lay3r-deviced` — the device node (ADR-004, ADR-011): printer sessions behind mutual TLS.
#![forbid(unsafe_code)]

pub mod client;
pub mod frame;
pub mod pairing;
pub mod server;
pub mod tls;

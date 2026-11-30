//! `lay3r-node` — the core of `lay3r-deviced` (ADR-004, ADR-011), sans-IO.
//!
//! The transport (mutual TLS or a local socket) lives in `hosts/deviced`; everything that decides
//! lives here and is tested without sockets or hardware.
#![forbid(unsafe_code)]

pub mod journal;
pub mod node;
pub mod protocol;

pub use node::{LinePort, Node, SimPort, artifact_hash};

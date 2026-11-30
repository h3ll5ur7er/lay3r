//! `lay3r-printer-access` — PrinterAccess protocol cores (runs inside lay3r-deviced, ADR-004/011).
//!
//! Protocol logic is sans-IO: state machines that consume received lines and produce lines to
//! send. The I/O (serial ports, TLS sockets) is a thin layer around them in deviced.
#![forbid(unsafe_code)]

pub mod bambu;
pub mod envelope;
pub mod marlin;
pub mod mqtt;

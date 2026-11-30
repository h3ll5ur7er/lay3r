//! The app ⇄ node protocol (ADR-004, ADR-011): versioned, message-based, idempotent.
//!
//! Frames are length-prefixed JSON (`u32` big-endian length, then the message). JSON keeps the
//! protocol debuggable on a LAN; artifacts travel as base64 chunks.

use serde::{Deserialize, Serialize};

/// Bumped on every incompatible change. The node refuses control for other versions and stays
/// in monitor mode, so running streams continue during a staggered update.
pub const VERSION: u16 = 1;

/// Hex SHA-256 of an artifact.
pub type Hash = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    Hello {
        version: u16,
    },
    /// Send journal entries after `since` (0 = everything still kept), then live entries.
    Subscribe {
        since: u64,
    },
    /// Upload part of an artifact. The node answers with `ArtifactStatus`.
    Chunk {
        artifact: Hash,
        size: u64,
        offset: u64,
        data: String,
    },
    /// Reserve `printer` for `job` with the reservation `token` issued by JobAccess.
    Deliver {
        request: u64,
        printer: String,
        job: String,
        artifact: Hash,
        token: String,
    },
    /// Start the delivered job. Idempotent: starting a running job again is accepted, not repeated.
    Start {
        request: u64,
        printer: String,
        job: String,
        token: String,
    },
    Pause {
        request: u64,
        printer: String,
        job: String,
    },
    Resume {
        request: u64,
        printer: String,
        job: String,
    },
    Abort {
        request: u64,
        printer: String,
        job: String,
    },
    EmergencyStop {
        request: u64,
        printer: String,
    },
    /// One console command, checked against the safety envelope.
    Execute {
        request: u64,
        printer: String,
        command: String,
    },
}

impl Request {
    /// Messages that must never wait behind uploads or console traffic (MB-8).
    #[must_use]
    pub fn is_priority(&self) -> bool {
        matches!(
            self,
            Request::EmergencyStop { .. } | Request::Abort { .. } | Request::Pause { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Welcome {
        version: u16,
        node: String,
        journal_head: u64,
    },
    Incompatible {
        node_version: u16,
    },
    Accepted {
        request: u64,
    },
    Refused {
        request: u64,
        reason: String,
    },
    ArtifactStatus {
        artifact: Hash,
        received: u64,
        complete: bool,
    },
    /// The journal no longer reaches back to `since`: the app must rebuild its view from a snapshot.
    JournalGap {
        since: u64,
        oldest: u64,
    },
    Entry(JournalEntry),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub seq: u64,
    pub printer: String,
    pub event: NodeEvent,
}

/// Facts observed by the node (ADR-005: facts, never decisions).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NodeEvent {
    Telemetry {
        nozzle: (f64, f64),
        bed: (f64, f64),
    },
    Started {
        job: String,
    },
    Progress {
        job: String,
        done: usize,
        total: usize,
    },
    Paused {
        job: String,
    },
    Resumed {
        job: String,
    },
    Finished {
        job: String,
    },
    Failed {
        job: String,
        reason: String,
    },
    Halted {
        reason: String,
    },
    PrinterReset,
    CommandSent {
        request: u64,
        command: String,
    },
}

/// Encode one frame.
#[must_use]
pub fn encode<T: Serialize>(msg: &T) -> Vec<u8> {
    let body = serde_json::to_vec(msg).unwrap_or_default();
    let mut out = (body.len() as u32).to_be_bytes().to_vec();
    out.extend(body);
    out
}

/// Largest frame accepted (a chunk of 1 MiB in base64 plus headroom).
pub const MAX_FRAME: usize = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FrameError {
    #[error("frame of {0} bytes exceeds the limit")]
    TooLarge(usize),
    #[error("malformed message: {0}")]
    Malformed(String),
}

/// Incremental frame decoder: feed bytes, take complete messages.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn next_message<T: for<'de> Deserialize<'de>>(&mut self) -> Result<Option<T>, FrameError> {
        if self.buf.len() < 4 {
            return Ok(None);
        }
        let len = u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
        if len > MAX_FRAME {
            return Err(FrameError::TooLarge(len));
        }
        if self.buf.len() < 4 + len {
            return Ok(None);
        }
        let body: Vec<u8> = self.buf.drain(..4 + len).skip(4).collect();
        serde_json::from_slice(&body)
            .map(Some)
            .map_err(|e| FrameError::Malformed(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_even_when_split() {
        let msg = Request::Start {
            request: 7,
            printer: "mk3s".into(),
            job: "J1".into(),
            token: "t".into(),
        };
        let bytes = encode(&msg);
        let mut d = Decoder::default();
        d.feed(&bytes[..3]);
        assert_eq!(d.next_message::<Request>(), Ok(None));
        d.feed(&bytes[3..]);
        assert_eq!(d.next_message::<Request>(), Ok(Some(msg)));
    }

    #[test]
    fn oversized_frames_are_rejected() {
        let mut d = Decoder::default();
        d.feed(&u32::MAX.to_be_bytes());
        assert!(matches!(
            d.next_message::<Request>(),
            Err(FrameError::TooLarge(_))
        ));
    }

    #[test]
    fn wire_format_is_readable_json() {
        let e = Response::Entry(JournalEntry {
            seq: 3,
            printer: "ender".into(),
            event: NodeEvent::PrinterReset,
        });
        let json = String::from_utf8(encode(&e)[4..].to_vec()).unwrap();
        assert_eq!(
            json,
            r#"{"type":"entry","seq":3,"printer":"ender","event":{"kind":"printer_reset"}}"#
        );
    }
}

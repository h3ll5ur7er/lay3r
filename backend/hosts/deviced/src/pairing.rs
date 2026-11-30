//! Pairing with a one-time code (ADR-011, STRIDE H-08 S).
//!
//! SPAKE2 turns a short code into a strong shared key without exposing the code to offline
//! guessing: an eavesdropper or a man in the middle gets one online guess per attempt. Both sides
//! then prove the key over *both* certificate fingerprints they actually saw in the TLS handshake,
//! so a relaying attacker (who must present its own certificate on one side) is detected.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity as SpakeId, Password, Spake2};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PairMessage {
    /// SPAKE2 message (hex).
    Spake {
        message: String,
    },
    /// HMAC over the role and both fingerprints (hex).
    Confirm {
        mac: String,
    },
    Paired,
    Rejected {
        reason: String,
    },
}

const IDENTITY: &[u8] = b"lay3r-pairing-v1";

/// One side of a pairing exchange.
pub struct Pairing {
    state: Option<Spake2<Ed25519Group>>,
    key: Option<Vec<u8>>,
}

impl Pairing {
    /// Start with the code; returns the SPAKE2 message to send.
    #[must_use]
    pub fn start(code: &str) -> (Self, PairMessage) {
        let (state, msg) = Spake2::<Ed25519Group>::start_symmetric(
            &Password::new(normalise(code)),
            &SpakeId::new(IDENTITY),
        );
        (
            Self {
                state: Some(state),
                key: None,
            },
            PairMessage::Spake { message: hex(&msg) },
        )
    }

    /// Process the peer's SPAKE2 message.
    pub fn receive(&mut self, peer: &PairMessage) -> Result<(), String> {
        let PairMessage::Spake { message } = peer else {
            return Err("expected a SPAKE2 message".into());
        };
        let bytes = unhex(message).ok_or("malformed SPAKE2 message")?;
        let state = self.state.take().ok_or("pairing already finished")?;
        self.key = Some(
            state
                .finish(&bytes)
                .map_err(|e| format!("SPAKE2 failed: {e:?}"))?,
        );
        Ok(())
    }

    /// Our confirmation, binding our `role` to both fingerprints.
    pub fn confirm(&self, role: &str, node_fp: &str, app_fp: &str) -> Result<PairMessage, String> {
        Ok(PairMessage::Confirm {
            mac: hex(&self.mac(role, node_fp, app_fp)?),
        })
    }

    /// Check the peer's confirmation for `peer_role`.
    pub fn verify(
        &self,
        peer: &PairMessage,
        peer_role: &str,
        node_fp: &str,
        app_fp: &str,
    ) -> Result<(), String> {
        let PairMessage::Confirm { mac } = peer else {
            return Err("expected a confirmation".into());
        };
        let theirs = unhex(mac).ok_or("malformed confirmation")?;
        let key = self.key.as_ref().ok_or("no shared key yet")?;
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).map_err(|e| e.to_string())?;
        m.update(format!("{peer_role}|{node_fp}|{app_fp}").as_bytes());
        m.verify_slice(&theirs)
            .map_err(|_| "wrong pairing code, or someone is in the middle".to_string())
    }

    fn mac(&self, role: &str, node_fp: &str, app_fp: &str) -> Result<Vec<u8>, String> {
        let key = self.key.as_ref().ok_or("no shared key yet")?;
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).map_err(|e| e.to_string())?;
        m.update(format!("{role}|{node_fp}|{app_fp}").as_bytes());
        Ok(m.finalize().into_bytes().to_vec())
    }
}

/// Codes are shown as `ABCD-EFGH`; case and dashes do not matter when typed.
fn normalise(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// A new random code (8 characters from an alphabet without look-alikes).
pub fn new_code() -> std::io::Result<String> {
    const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 8];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut bytes)?;
    let c: String = bytes
        .iter()
        .map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char)
        .collect();
    Ok(format!("{}-{}", &c[..4], &c[4..]))
}

fn hex(b: &[u8]) -> String {
    lay3r_node::node::hex(b)
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len())
        .step_by(2)
        .map(|i| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange(
        app_code: &str,
        node_code: &str,
        node_fp_seen_by_app: &str,
    ) -> (Result<(), String>, Result<(), String>) {
        let (mut app, a1) = Pairing::start(app_code);
        let (mut node, n1) = Pairing::start(node_code);
        app.receive(&n1).unwrap();
        node.receive(&a1).unwrap();
        let app_confirm = app.confirm("app", node_fp_seen_by_app, "APPFP").unwrap();
        let node_confirm = node.confirm("node", "NODEFP", "APPFP").unwrap();
        (
            node.verify(&app_confirm, "app", "NODEFP", "APPFP"),
            app.verify(&node_confirm, "node", node_fp_seen_by_app, "APPFP"),
        )
    }

    #[test]
    fn same_code_pairs_regardless_of_formatting() {
        let (n, a) = exchange("abcd-efgh", "ABCDEFGH", "NODEFP");
        assert_eq!((n, a), (Ok(()), Ok(())));
    }

    #[test]
    fn wrong_code_fails_on_both_sides() {
        let (n, a) = exchange("ABCD-EFGH", "ABCD-EFGX", "NODEFP");
        assert!(n.is_err() && a.is_err());
    }

    #[test]
    fn a_relay_with_another_certificate_is_detected() {
        // the app saw the attacker's certificate, the node saw its own
        let (n, a) = exchange("ABCD-EFGH", "ABCD-EFGH", "ATTACKERFP");
        assert!(n.is_err() && a.is_err());
    }

    #[test]
    fn codes_look_like_xxxx_xxxx() {
        let c = new_code().unwrap();
        assert_eq!(c.len(), 9);
        assert_eq!(&c[4..5], "-");
    }
}

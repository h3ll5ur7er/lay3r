//! A minimal MQTT 3.1.1 codec (sans-IO) — just what Bambu printers need: CONNECT, SUBSCRIBE,
//! PUBLISH at QoS 0, PINGREQ and DISCONNECT. Written in-house because Bambu needs TLS SNI set to
//! the printer's serial while we connect by IP, and to keep deviced's dependencies small.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    ConnAck {
        return_code: u8,
    },
    SubAck {
        packet_id: u16,
        codes: Vec<u8>,
    },
    Publish {
        topic: String,
        payload: Vec<u8>,
    },
    PingResp,
    /// Anything else (ignored by the client).
    Other(u8),
}

/// Largest packet accepted. Full Bambu reports are tens of KB.
pub const MAX_PACKET: usize = 1024 * 1024;

fn string(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u16).to_be_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    let mut len = body.len();
    loop {
        let mut byte = (len % 128) as u8;
        len /= 128;
        if len > 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if len == 0 {
            break;
        }
    }
    out.extend_from_slice(body);
    out
}

#[must_use]
pub fn connect(client_id: &str, username: &str, password: &str, keepalive_s: u16) -> Vec<u8> {
    let mut b = Vec::new();
    string(&mut b, "MQTT");
    b.push(4); // protocol level 3.1.1
    b.push(0x80 | 0x40 | 0x02); // username, password, clean session
    b.extend_from_slice(&keepalive_s.to_be_bytes());
    string(&mut b, client_id);
    string(&mut b, username);
    string(&mut b, password);
    packet(0x10, &b)
}

#[must_use]
pub fn subscribe(packet_id: u16, topic: &str) -> Vec<u8> {
    let mut b = packet_id.to_be_bytes().to_vec();
    string(&mut b, topic);
    b.push(0); // QoS 0
    packet(0x82, &b)
}

#[must_use]
pub fn publish(topic: &str, payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(topic.len() + payload.len() + 2);
    string(&mut b, topic);
    b.extend_from_slice(payload);
    packet(0x30, &b)
}

#[must_use]
pub fn pingreq() -> Vec<u8> {
    vec![0xC0, 0]
}

/// Always disconnect cleanly: P1 printers have only ~2 MQTT slots and keep a dropped session
/// for ~1.5 × keepalive (docs/Architecture/Printer-protocols/Bambu-LAN.md).
#[must_use]
pub fn disconnect() -> Vec<u8> {
    vec![0xE0, 0]
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DecodeError {
    #[error("packet of {0} bytes is too large")]
    TooLarge(usize),
    #[error("malformed packet")]
    Malformed,
}

/// Incremental decoder.
#[derive(Debug, Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn next_packet(&mut self) -> Result<Option<Packet>, DecodeError> {
        if self.buf.len() < 2 {
            return Ok(None);
        }
        let (mut len, mut mult, mut i) = (0usize, 1usize, 1usize);
        loop {
            let Some(&b) = self.buf.get(i) else {
                return Ok(None);
            };
            len += usize::from(b & 0x7F) * mult;
            i += 1;
            if b & 0x80 == 0 {
                break;
            }
            mult *= 128;
            if i > 4 {
                return Err(DecodeError::Malformed);
            }
        }
        if len > MAX_PACKET {
            return Err(DecodeError::TooLarge(len));
        }
        if self.buf.len() < i + len {
            return Ok(None);
        }
        let first = self.buf[0];
        let body: Vec<u8> = self.buf.drain(..i + len).skip(i).collect();
        let kind = first >> 4;
        Ok(Some(match kind {
            2 => Packet::ConnAck {
                return_code: *body.get(1).ok_or(DecodeError::Malformed)?,
            },
            9 => {
                let id = u16::from_be_bytes([
                    *body.first().ok_or(DecodeError::Malformed)?,
                    *body.get(1).ok_or(DecodeError::Malformed)?,
                ]);
                Packet::SubAck {
                    packet_id: id,
                    codes: body[2..].to_vec(),
                }
            }
            3 => {
                let tl = usize::from(u16::from_be_bytes([
                    *body.first().ok_or(DecodeError::Malformed)?,
                    *body.get(1).ok_or(DecodeError::Malformed)?,
                ]));
                let topic = body.get(2..2 + tl).ok_or(DecodeError::Malformed)?;
                let qos = (first >> 1) & 3;
                let start = 2 + tl + if qos > 0 { 2 } else { 0 };
                Packet::Publish {
                    topic: String::from_utf8_lossy(topic).into_owned(),
                    payload: body.get(start..).ok_or(DecodeError::Malformed)?.to_vec(),
                }
            }
            13 => Packet::PingResp,
            k => Packet::Other(k),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_matches_the_spec_layout() {
        let p = connect("c", "bblp", "12345678", 20);
        assert_eq!(p[0], 0x10);
        assert_eq!(&p[2..8], &[0, 4, b'M', b'Q', b'T', b'T']);
        assert_eq!(p[8], 4);
        assert_eq!(p[9], 0xC2);
        assert_eq!(&p[10..12], &[0, 20]);
    }

    #[test]
    fn remaining_length_uses_varints() {
        let big = publish("t", &vec![b'x'; 300]);
        assert_eq!(&big[1..3], &[0xAF, 0x02]); // 303 bytes = 2 × 128 + 47: (47 | 0x80), 2
        let mut d = Decoder::default();
        d.feed(&big);
        assert!(
            matches!(d.next_packet(), Ok(Some(Packet::Publish { payload, .. })) if payload.len() == 300)
        );
    }

    #[test]
    fn decodes_split_packets() {
        let p = publish("device/SN/report", br#"{"print":{}}"#);
        let mut d = Decoder::default();
        d.feed(&p[..5]);
        assert_eq!(d.next_packet(), Ok(None));
        d.feed(&p[5..]);
        assert_eq!(
            d.next_packet(),
            Ok(Some(Packet::Publish {
                topic: "device/SN/report".into(),
                payload: br#"{"print":{}}"#.to_vec()
            }))
        );
    }

    #[test]
    fn connack_and_pingresp() {
        let mut d = Decoder::default();
        d.feed(&[0x20, 2, 0, 5, 0xD0, 0]);
        assert_eq!(
            d.next_packet(),
            Ok(Some(Packet::ConnAck { return_code: 5 }))
        );
        assert_eq!(d.next_packet(), Ok(Some(Packet::PingResp)));
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        let mut d = Decoder::default();
        d.feed(&[0x30, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(d.next_packet(), Err(DecodeError::Malformed));
        let mut d = Decoder::default();
        d.feed(&[0x30, 3, 0, 9, b'a']); // topic length beyond the body
        assert_eq!(d.next_packet(), Err(DecodeError::Malformed));
    }
}

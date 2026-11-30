//! The Bambu probe against a fake printer: TLS with a `CN=<serial>` certificate (checked via SNI),
//! MQTT login with the access code, a full report on `pushall`, then a partial (`msg: 1`) update.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use lay3r_printer_access::mqtt::{self, Packet};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SERIAL: &str = "0309DA4B1200417";
const CODE: &str = "38174029";

async fn fake_printer(
    listener: tokio::net::TcpListener,
    sni_seen: Arc<std::sync::Mutex<Option<String>>>,
) {
    let ck = rcgen::generate_simple_self_signed(vec![SERIAL.to_string()]).unwrap();
    let cert = CertificateDer::from(ck.cert.der().to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(ck.signing_key.serialize_der()));
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![cert], key)
    .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
    let (tcp, _) = listener.accept().await.unwrap();
    let mut tls = acceptor.accept(tcp).await.unwrap();
    *sni_seen.lock().unwrap() = tls.get_ref().1.server_name().map(str::to_string);
    let mut d = mqtt::Decoder::default();
    let mut buf = vec![0u8; 8192];
    loop {
        let n = tls.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            return;
        }
        // CONNECT is not decoded by the client codec: check the password bytes directly
        if buf[0] == 0x10 {
            let ok = buf[..n].windows(CODE.len()).any(|w| w == CODE.as_bytes());
            tls.write_all(&[0x20, 2, 0, if ok { 0 } else { 5 }])
                .await
                .unwrap();
            let rest = &buf[2 + usize::from(buf[1])..n];
            d.feed(rest);
        } else {
            d.feed(&buf[..n]);
        }
        while let Ok(Some(p)) = d.next_packet() {
            if let Packet::Publish { payload, .. } = p {
                let text = String::from_utf8_lossy(&payload);
                if text.contains("pushall") {
                    let full = r#"{"print":{"command":"push_status","msg":0,"gcode_state":"RUNNING","mc_percent":46,"mc_remaining_time":86,"layer_num":32,"total_layer_num":70,"nozzle_temper":250,"nozzle_target_temper":250,"bed_temper":70,"bed_target_temper":70,"nozzle_diameter":"0.4","subtask_name":"Gear pen cup","fun":"0"}}"#;
                    tls.write_all(&mqtt::publish(
                        &format!("device/{SERIAL}/report"),
                        full.as_bytes(),
                    ))
                    .await
                    .unwrap();
                    let delta = r#"{"print":{"msg":1,"mc_percent":47,"layer_num":33}}"#;
                    tls.write_all(&mqtt::publish(
                        &format!("device/{SERIAL}/report"),
                        delta.as_bytes(),
                    ))
                    .await
                    .unwrap();
                }
            }
        }
    }
}

#[tokio::test]
async fn probe_reads_and_merges_a_fake_printer() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let sni = Arc::new(std::sync::Mutex::new(None));
    tokio::spawn(fake_printer(listener, sni.clone()));
    let snap = lay3r_deviced::bambu::probe("127.0.0.1", port, SERIAL, CODE, 2, None)
        .await
        .unwrap();
    // SNI is a DNS name: rustls sends it lowercase; whether real printers mind is a hand-off check
    let seen = sni.lock().unwrap().clone().unwrap_or_default();
    assert!(
        seen.eq_ignore_ascii_case(SERIAL),
        "SNI must be the serial, got {seen}"
    );
    assert_eq!(snap.gcode_state.as_deref(), Some("RUNNING"));
    assert_eq!(snap.percent, Some(47.0), "the partial update was merged");
    assert_eq!(snap.nozzle_diameter, Some(0.4));
    assert_eq!(snap.developer_mode, Some(true));
    assert_eq!(snap.job.as_deref(), Some("Gear pen cup"));
}

#[tokio::test]
async fn a_wrong_access_code_is_reported() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(fake_printer(
        listener,
        Arc::new(std::sync::Mutex::new(None)),
    ));
    let err = lay3r_deviced::bambu::probe("127.0.0.1", port, SERIAL, "00000000", 2, None)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("access code"), "{err}");
}

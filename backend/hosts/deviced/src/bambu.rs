//! Bambu printers over LAN (ADR-013): the transport around the sans-IO protocol core in
//! `lay3r_printer_access::{mqtt, bambu}`. Facts: docs/Architecture/Printer-protocols/Bambu-LAN.md.

use std::io::Write as _;
use std::time::{Duration, Instant};

use lay3r_printer_access::bambu::{
    Sequence, Snapshot, Twin, get_version, pushall, report_topic, request_topic,
};
use lay3r_printer_access::mqtt::{self, Packet};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// JSON-lines transcript of a session (fixtures for contract tests).
struct Transcript {
    start: Instant,
    out: Option<std::fs::File>,
}

impl Transcript {
    fn log(&mut self, dir: &str, line: &str) {
        if let Some(f) = &mut self.out {
            let _ = writeln!(
                f,
                "{}",
                serde_json::json!({ "t": self.start.elapsed().as_secs_f64(), "dir": dir, "line": line })
            );
        }
    }
}

/// Read-only probe of a Bambu printer: TLS (SNI = serial), MQTT login, firmware versions, live
/// state for `seconds`, clean disconnect. Returns the last merged snapshot.
pub async fn probe(
    ip: &str,
    port: u16,
    serial: &str,
    code: &str,
    seconds: u64,
    out: Option<&str>,
) -> std::io::Result<Snapshot> {
    let mut tr = Transcript {
        start: Instant::now(),
        out: out.map(std::fs::File::create).transpose()?,
    };
    let connector = tokio_rustls::TlsConnector::from(
        crate::tls::device_client_config(None).map_err(std::io::Error::other)?,
    );
    let tcp = tokio::net::TcpStream::connect((ip, port)).await?;
    // SNI must be the serial: the printer's certificate is CN=<serial>, issued by its device CA
    let name = rustls::pki_types::ServerName::try_from(serial.to_string())
        .map_err(std::io::Error::other)?;
    let mut tls = connector.connect(name, tcp).await?;
    let fp = tls
        .get_ref()
        .1
        .peer_certificates()
        .and_then(|c| c.first())
        .map(crate::tls::fingerprint)
        .unwrap_or_default();
    println!("== Bambu {serial} at {ip}:{port}");
    println!("TLS leaf fingerprint {fp}   (lay3r pins this on first use)");
    let pid = std::process::id();
    tls.write_all(&mqtt::connect(
        &format!("lay3r-probe-{pid}"),
        "bblp",
        code,
        20,
    ))
    .await?;
    tls.write_all(&mqtt::subscribe(1, &report_topic(serial)))
        .await?;
    let mut seq = Sequence::new(pid);
    for msg in [get_version(&mut seq), pushall(&mut seq)] {
        tr.log("tx", &msg);
        tls.write_all(&mqtt::publish(&request_topic(serial), msg.as_bytes()))
            .await?;
    }
    let mut decoder = mqtt::Decoder::default();
    let mut twin = Twin::default();
    let mut buf = vec![0u8; 64 * 1024];
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut last_print = Instant::now()
        .checked_sub(Duration::from_secs(10))
        .unwrap_or_else(Instant::now);
    let mut ping = Instant::now();
    while Instant::now() < deadline {
        let n = match tokio::time::timeout(Duration::from_millis(500), tls.read(&mut buf)).await {
            Ok(Ok(0)) => return Err(std::io::Error::other("the printer closed the connection")),
            Ok(Ok(n)) => n,
            Ok(Err(e)) => return Err(e),
            Err(_) => 0,
        };
        decoder.feed(&buf[..n]);
        while let Some(p) = decoder.next_packet().map_err(std::io::Error::other)? {
            match p {
                Packet::ConnAck { return_code: 0 } => println!("MQTT                 logged in"),
                Packet::ConnAck { return_code } => {
                    return Err(std::io::Error::other(format!(
                        "MQTT login refused (code {return_code}): check the access code"
                    )));
                }
                Packet::Publish { payload, .. } => {
                    tr.log("rx", &String::from_utf8_lossy(&payload));
                    if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&payload)
                        && let Some(modules) = v["info"]["module"].as_array()
                    {
                        for m in modules {
                            println!(
                                "module               {:<12} {}",
                                m["name"].as_str().unwrap_or("?"),
                                m["sw_ver"].as_str().unwrap_or("?")
                            );
                        }
                    }
                    twin.merge(&payload);
                }
                _ => {}
            }
        }
        if last_print.elapsed() > Duration::from_secs(3) {
            let s = twin.snapshot();
            if s.gcode_state.is_some() {
                let f = |x: Option<f64>| x.map_or("-".to_string(), |v| format!("{v:.0}"));
                println!(
                    "state {:<9} {:>4}%  layer {}/{}  {} min left  nozzle {}/{}  bed {}/{}  dev mode {}",
                    s.gcode_state.unwrap_or_default(),
                    f(s.percent),
                    f(s.layer),
                    f(s.total_layers),
                    f(s.remaining_minutes),
                    f(s.nozzle.0),
                    f(s.nozzle.1),
                    f(s.bed.0),
                    f(s.bed.1),
                    match s.developer_mode {
                        Some(true) => "ON (lay3r can control it)",
                        Some(false) => "off (monitor-only, ADR-013)",
                        None => "?",
                    }
                );
                last_print = Instant::now();
            }
        }
        if ping.elapsed() > Duration::from_secs(15) {
            tls.write_all(&mqtt::pingreq()).await?;
            ping = Instant::now();
        }
    }
    // always disconnect cleanly: P1 printers have only ~2 MQTT slots
    tls.write_all(&mqtt::disconnect()).await?;
    tls.shutdown().await?;
    println!("disconnected cleanly");
    Ok(twin.snapshot())
}

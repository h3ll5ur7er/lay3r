#![allow(clippy::unwrap_used)] // integration-test helpers may unwrap
//! End-to-end: app ⇄ node over real sockets and mutual TLS (ADR-011, STRIDE H-08).

use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use lay3r_deviced::client::{Connection, pair};
use lay3r_deviced::server::NodeServer;
use lay3r_deviced::tls::Identity;
use lay3r_node::protocol::{NodeEvent, Request, Response, VERSION};
use lay3r_node::{Node, SimPort, artifact_hash};
use lay3r_printer_access::envelope::{Envelope, Limits};
use lay3r_sim::{Firmware, VirtualMarlin};

async fn start_node(code: Option<&str>) -> (String, Arc<NodeServer>) {
    let mut node = Node::new("test-node");
    let env = Envelope::new(Limits {
        max_nozzle: 300.0,
        max_bed: 120.0,
        blocked: vec!["M500".into()],
    });
    node.add_printer(
        "mk3s",
        Box::new(SimPort(VirtualMarlin::new(Firmware::Prusa))),
        env,
    );
    let server = NodeServer::new(node, Identity::generate("lay3r-node").unwrap(), None);
    if let Some(c) = code {
        server.open_pairing(c);
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(server.clone().serve(listener));
    tokio::spawn(server.clone().run_sessions(Duration::from_millis(1), 1.0));
    (addr, server)
}

async fn upload(bulk: &Arc<tokio::sync::Mutex<Connection>>, program: &str, chunk: usize) -> String {
    let hash = artifact_hash(program.as_bytes());
    let mut c = bulk.lock().await;
    for (k, part) in program.as_bytes().chunks(chunk).enumerate() {
        c.send(&Request::Chunk {
            artifact: hash.clone(),
            size: program.len() as u64,
            offset: (k * chunk) as u64,
            data: base64::engine::general_purpose::STANDARD.encode(part),
        })
        .await
        .unwrap();
    }
    loop {
        if let Some(Response::ArtifactStatus { complete: true, .. }) = c.recv().await.unwrap() {
            return hash;
        }
    }
}

async fn wait_for(
    conn: &Arc<tokio::sync::Mutex<Connection>>,
    pred: impl Fn(&Response) -> bool,
) -> Vec<Response> {
    let mut seen = Vec::new();
    let mut c = conn.lock().await;
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_secs(5), c.recv()).await {
            Ok(Ok(Some(r))) => {
                let done = pred(&r);
                seen.push(r);
                if done {
                    return seen;
                }
            }
            _ => break,
        }
    }
    panic!(
        "condition not met; saw {} responses, last: {:?}",
        seen.len(),
        seen.last()
    );
}

const PROGRAM: &str =
    "G28\nM104 S215\nM83\nG1 X10 Y10 E0.5 F1200\nG1 X20 Y10 E0.5\nG1 X20 Y20 E0.5\n";

#[tokio::test]
async fn pair_then_run_a_job_over_mutual_tls() {
    let (addr, server) = start_node(Some("ABCD-EFGH")).await;
    let app = Identity::generate("lay3r-app").unwrap();
    let node_fp = pair(&addr, &app, "abcd-efgh").await.unwrap();
    assert_eq!(node_fp, server.fingerprint());

    let control = Connection::open(&addr, &app, &node_fp).await.unwrap();
    let bulk = Connection::open(&addr, &app, &node_fp).await.unwrap();
    control
        .lock()
        .await
        .send(&Request::Hello { version: VERSION })
        .await
        .unwrap();
    wait_for(&control, |r| matches!(r, Response::Welcome { .. })).await;

    let hash = upload(&bulk, PROGRAM, 32).await;
    {
        let mut c = control.lock().await;
        c.send(&Request::Subscribe { since: 0 }).await.unwrap();
        c.send(&Request::Deliver {
            request: 1,
            printer: "mk3s".into(),
            job: "J1".into(),
            artifact: hash,
            token: "t".into(),
        })
        .await
        .unwrap();
        c.send(&Request::Start {
            request: 2,
            printer: "mk3s".into(),
            job: "J1".into(),
            token: "t".into(),
        })
        .await
        .unwrap();
    }
    let seen = wait_for(
        &control,
        |r| matches!(r, Response::Entry(e) if e.event == NodeEvent::Finished { job: "J1".into() }),
    )
    .await;
    assert!(seen.contains(&Response::Accepted { request: 2 }));
}

#[tokio::test]
async fn a_wrong_code_fails_and_burns_the_code() {
    let (addr, _server) = start_node(Some("ABCD-EFGH")).await;
    let app = Identity::generate("lay3r-app").unwrap();
    assert!(pair(&addr, &app, "WRONG-CODE").await.is_err());
    // the code was single-use: even the right code is refused now (one online guess per code)
    assert!(pair(&addr, &app, "ABCD-EFGH").await.is_err());
}

#[tokio::test]
async fn an_unpaired_app_gets_nothing() {
    let (addr, server) = start_node(None).await;
    let stranger = Identity::generate("stranger").unwrap();
    let conn = Connection::open(&addr, &stranger, &server.fingerprint())
        .await
        .unwrap();
    let mut c = conn.lock().await;
    let _ = c.send(&Request::Hello { version: VERSION }).await;
    let reply = tokio::time::timeout(Duration::from_secs(5), c.recv())
        .await
        .unwrap();
    assert!(
        !matches!(reply, Ok(Some(Response::Welcome { .. }))),
        "{reply:?}"
    );
}

#[tokio::test]
async fn a_node_with_another_certificate_is_refused_by_the_app() {
    let (addr, _server) = start_node(None).await;
    let app = Identity::generate("lay3r-app").unwrap();
    let wrong_pin = "00".repeat(32);
    let result = Connection::open(&addr, &app, &wrong_pin).await;
    assert!(result.is_err(), "TLS must fail on a pin mismatch");
}

#[tokio::test]
async fn a_returning_app_continues_exactly_where_it_left() {
    let (addr, _server) = start_node(Some("PAIR-CODE")).await;
    let app = Identity::generate("lay3r-app").unwrap();
    let fp = pair(&addr, &app, "PAIR-CODE").await.unwrap();
    let program: String = (0..3000)
        .map(|i| format!("G1 X{} Y1", i % 100))
        .collect::<Vec<_>>()
        .join("\n");
    let bulk = Connection::open(&addr, &app, &fp).await.unwrap();
    let hash = upload(&bulk, &program, 64 * 1024).await;
    let control = Connection::open(&addr, &app, &fp).await.unwrap();
    {
        let mut c = control.lock().await;
        c.send(&Request::Subscribe { since: 0 }).await.unwrap();
        c.send(&Request::Deliver {
            request: 1,
            printer: "mk3s".into(),
            job: "J1".into(),
            artifact: hash,
            token: "t".into(),
        })
        .await
        .unwrap();
        c.send(&Request::Start {
            request: 2,
            printer: "mk3s".into(),
            job: "J1".into(),
            token: "t".into(),
        })
        .await
        .unwrap();
    }
    let first = wait_for(&control, |r| matches!(r, Response::Entry(e) if matches!(e.event, NodeEvent::Progress { done, .. } if done > 300))).await;
    let last_seq = first
        .iter()
        .filter_map(|r| {
            if let Response::Entry(e) = r {
                Some(e.seq)
            } else {
                None
            }
        })
        .max()
        .unwrap();
    drop(control); // the VM reboots: the app is gone, the node keeps printing
    tokio::time::sleep(Duration::from_millis(300)).await;
    let again = Connection::open(&addr, &app, &fp).await.unwrap();
    again
        .lock()
        .await
        .send(&Request::Subscribe { since: last_seq })
        .await
        .unwrap();
    let rest = wait_for(
        &again,
        |r| matches!(r, Response::Entry(e) if matches!(e.event, NodeEvent::Finished { .. })),
    )
    .await;
    let seqs: Vec<u64> = rest
        .iter()
        .filter_map(|r| {
            if let Response::Entry(e) = r {
                Some(e.seq)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(seqs[0], last_seq + 1, "no gap");
    assert!(
        seqs.windows(2).all(|w| w[1] == w[0] + 1),
        "no duplicates, no gaps"
    );
}

#[tokio::test]
async fn emergency_stop_is_not_blocked_by_a_large_upload() {
    let (addr, _server) = start_node(Some("E-STOP")).await;
    let app = Identity::generate("lay3r-app").unwrap();
    let fp = pair(&addr, &app, "E-STOP").await.unwrap();
    let control = Connection::open(&addr, &app, &fp).await.unwrap();
    let bulk = Connection::open(&addr, &app, &fp).await.unwrap();
    let big: String = "G1 X10 Y10 E0.01 ; padding padding padding padding\n".repeat(400_000); // ~20 MB
    let uploading = tokio::spawn(async move { upload(&bulk, &big, 256 * 1024).await });
    tokio::time::sleep(Duration::from_millis(50)).await;
    let t = Instant::now();
    control
        .lock()
        .await
        .send(&Request::EmergencyStop {
            request: 911,
            printer: "mk3s".into(),
        })
        .await
        .unwrap();
    wait_for(&control, |r| *r == Response::Accepted { request: 911 }).await;
    let latency = t.elapsed();
    eprintln!("emergency stop latency during a 20 MB upload: {latency:?}");
    assert!(
        latency < Duration::from_millis(250),
        "emergency stop took {latency:?} during an upload"
    );
    assert!(
        !uploading.is_finished(),
        "the upload was still running, so the test measured the right thing"
    );
    uploading.abort();
}

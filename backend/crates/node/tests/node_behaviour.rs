#![allow(clippy::unwrap_used)] // integration-test helpers may unwrap
use base64::Engine as _;
use lay3r_node::protocol::{NodeEvent, Request, Response};
use lay3r_node::{Node, SimPort, artifact_hash};
use lay3r_printer_access::envelope::{Envelope, Limits};
use lay3r_sim::{Firmware, VirtualMarlin};

const PROGRAM: &str =
    "G28\nM104 S215\nM83\nG1 X10 Y10 E0.5 F1200\nG1 X20 Y10 E0.5\nG1 X20 Y20 E0.5\n";

fn envelope() -> Envelope {
    Envelope::new(Limits {
        max_nozzle: 300.0,
        max_bed: 120.0,
        blocked: vec!["M500".into(), "M502".into()],
    })
}

fn node_with_printer() -> Node {
    let mut n = Node::new("node-1");
    n.add_printer(
        "mk3s",
        Box::new(SimPort(VirtualMarlin::new(Firmware::Prusa))),
        envelope(),
    );
    n
}

fn upload(n: &mut Node, data: &str, chunk: usize) -> String {
    let hash = artifact_hash(data.as_bytes());
    for (i, part) in data.as_bytes().chunks(chunk).enumerate() {
        n.submit(Request::Chunk {
            artifact: hash.clone(),
            size: data.len() as u64,
            offset: (i * chunk) as u64,
            data: base64::engine::general_purpose::STANDARD.encode(part),
        });
    }
    let last = n.process(10_000).pop();
    assert!(
        matches!(last, Some(Response::ArtifactStatus { complete: true, .. })),
        "{last:?}"
    );
    hash
}

fn run_until_done(n: &mut Node, steps: usize) -> Vec<NodeEvent> {
    let mut events = Vec::new();
    for _ in 0..steps {
        for r in n.step(1.0) {
            if let Response::Entry(e) = r {
                events.push(e.event);
            }
        }
        if events
            .iter()
            .any(|e| matches!(e, NodeEvent::Finished { .. } | NodeEvent::Failed { .. }))
        {
            break;
        }
    }
    events
}

fn deliver_and_start(n: &mut Node, hash: &str) -> Vec<Response> {
    n.submit(Request::Deliver {
        request: 1,
        printer: "mk3s".into(),
        job: "J1".into(),
        artifact: hash.into(),
        token: "tok".into(),
    });
    n.submit(Request::Start {
        request: 2,
        printer: "mk3s".into(),
        job: "J1".into(),
        token: "tok".into(),
    });
    n.process(10)
}

#[test]
fn a_job_runs_from_upload_to_finished() {
    let mut n = node_with_printer();
    let hash = upload(&mut n, PROGRAM, 16);
    assert_eq!(
        deliver_and_start(&mut n, &hash),
        [
            Response::Accepted { request: 1 },
            Response::Accepted { request: 2 }
        ]
    );
    let events = run_until_done(&mut n, 5000);
    assert!(
        events.contains(&NodeEvent::Finished { job: "J1".into() }),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, NodeEvent::Telemetry { .. }))
    );
}

#[test]
fn emergency_stop_overtakes_a_queued_upload() {
    let mut n = node_with_printer();
    let big = "G1 X1 Y1\n".repeat(5000);
    let hash = artifact_hash(big.as_bytes());
    for i in 0..500 {
        n.submit(Request::Chunk {
            artifact: hash.clone(),
            size: big.len() as u64,
            offset: i * 90,
            data: String::new(),
        });
    }
    n.submit(Request::EmergencyStop {
        request: 99,
        printer: "mk3s".into(),
    });
    let first = n.process(1);
    assert_eq!(
        first[0],
        Response::Accepted { request: 99 },
        "handled before any of the 500 chunks"
    );
}

#[test]
fn start_is_idempotent_and_needs_the_reservation_token() {
    let mut n = node_with_printer();
    let hash = upload(&mut n, PROGRAM, 64);
    n.submit(Request::Deliver {
        request: 1,
        printer: "mk3s".into(),
        job: "J1".into(),
        artifact: hash,
        token: "tok".into(),
    });
    n.submit(Request::Start {
        request: 2,
        printer: "mk3s".into(),
        job: "J1".into(),
        token: "wrong".into(),
    });
    n.submit(Request::Start {
        request: 3,
        printer: "mk3s".into(),
        job: "J1".into(),
        token: "tok".into(),
    });
    n.submit(Request::Start {
        request: 4,
        printer: "mk3s".into(),
        job: "J1".into(),
        token: "tok".into(),
    });
    let r = n.process(10);
    assert!(matches!(&r[1], Response::Refused { request: 2, .. }));
    assert_eq!(r[2], Response::Accepted { request: 3 });
    assert_eq!(r[3], Response::Accepted { request: 4 });
    let started = n
        .journal()
        .since(0)
        .unwrap()
        .iter()
        .filter(|e| matches!(e.event, NodeEvent::Started { .. }))
        .count();
    assert_eq!(started, 1, "the repeated start did not restart the job");
}

#[test]
fn a_second_job_cannot_take_a_busy_printer() {
    let mut n = node_with_printer();
    let hash = upload(&mut n, PROGRAM, 64);
    deliver_and_start(&mut n, &hash);
    n.submit(Request::Deliver {
        request: 5,
        printer: "mk3s".into(),
        job: "J2".into(),
        artifact: hash,
        token: "tok2".into(),
    });
    assert!(matches!(
        &n.process(10)[0],
        Response::Refused { request: 5, .. }
    ));
}

#[test]
fn the_envelope_is_the_last_gate() {
    let mut n = node_with_printer();
    let hot = "M104 S350\nG1 X10\n";
    let hash = upload(&mut n, hot, 64);
    let r = deliver_and_start(&mut n, &hash);
    assert!(
        matches!(&r[1], Response::Refused { reason, .. } if reason.contains("line 1")),
        "{r:?}"
    );
    n.submit(Request::Execute {
        request: 7,
        printer: "mk3s".into(),
        command: "M502".into(),
    });
    assert!(matches!(
        &n.process(1)[0],
        Response::Refused { request: 7, .. }
    ));
}

#[test]
fn no_manual_moves_while_printing() {
    let mut n = node_with_printer();
    let hash = upload(&mut n, PROGRAM, 64);
    deliver_and_start(&mut n, &hash);
    n.submit(Request::Execute {
        request: 8,
        printer: "mk3s".into(),
        command: "G1 X50".into(),
    });
    n.submit(Request::Execute {
        request: 9,
        printer: "mk3s".into(),
        command: "M220 S110".into(),
    });
    let r = n.process(10);
    assert!(matches!(&r[0], Response::Refused { request: 8, .. }));
    assert_eq!(r[1], Response::Accepted { request: 9 });
}

#[test]
fn a_corrupted_upload_is_not_accepted() {
    let mut n = node_with_printer();
    let hash = artifact_hash(PROGRAM.as_bytes());
    let mut bytes = PROGRAM.as_bytes().to_vec();
    bytes[3] ^= 1;
    n.submit(Request::Chunk {
        artifact: hash,
        size: bytes.len() as u64,
        offset: 0,
        data: base64::engine::general_purpose::STANDARD.encode(&bytes),
    });
    assert!(matches!(
        n.process(1)[0],
        Response::ArtifactStatus {
            complete: false,
            received: 0,
            ..
        }
    ));
}

#[test]
fn a_returning_app_catches_up_from_the_journal() {
    let mut n = node_with_printer();
    let hash = upload(&mut n, PROGRAM, 64);
    deliver_and_start(&mut n, &hash);
    let head_when_app_left = n.journal().head();
    run_until_done(&mut n, 5000); // the app is away (VM reboot): the node keeps printing
    n.submit(Request::Subscribe {
        since: head_when_app_left,
    });
    let missed: Vec<NodeEvent> = n
        .process(1)
        .into_iter()
        .filter_map(|r| {
            if let Response::Entry(e) = r {
                Some(e.event)
            } else {
                None
            }
        })
        .collect();
    assert!(missed.contains(&NodeEvent::Finished { job: "J1".into() }));
}

#[test]
fn abort_makes_the_printer_safe() {
    let mut n = node_with_printer();
    let hash = upload(&mut n, &"G1 X1 Y1\n".repeat(2000), 4096);
    deliver_and_start(&mut n, &hash);
    for _ in 0..20 {
        n.step(1.0);
    }
    n.submit(Request::Abort {
        request: 3,
        printer: "mk3s".into(),
        job: "J1".into(),
    });
    assert_eq!(n.process(1), [Response::Accepted { request: 3 }]);
    for _ in 0..50 {
        n.step(1.0);
    }
    let failed = n.journal().since(0).unwrap().into_iter().any(|e| {
        e.event
            == NodeEvent::Failed {
                job: "J1".into(),
                reason: "aborted".into(),
            }
    });
    assert!(failed);
}

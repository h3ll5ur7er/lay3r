//! The serial port layer end to end: a real pseudo-terminal, with the virtual Marlin printer on
//! the other side. Proves the termios setup, line framing and the node's streaming over a TTY.
#![allow(clippy::unwrap_used)]
#![cfg(unix)]

use std::fs::File;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use lay3r_deviced::serial::{SerialLinePort, configure};
use lay3r_node::protocol::{NodeEvent, Request, Response};
use lay3r_node::{Node, artifact_hash};
use lay3r_printer_access::envelope::{Envelope, Limits};
use lay3r_sim::{Firmware, VirtualMarlin};

#[test]
fn a_job_streams_over_a_real_tty() {
    let pty = nix::pty::openpty(None, None).unwrap();
    let slave_path = nix::unistd::ttyname(&pty.slave).unwrap();
    let master = File::from(pty.master);
    configure(&File::from(pty.slave.try_clone().unwrap()), 115_200).unwrap();

    // the printer side: bytes from the master end go into the virtual Marlin
    let printer = Arc::new(Mutex::new(VirtualMarlin::new(Firmware::Prusa)));
    let p = printer.clone();
    let mut m_read = master.try_clone().unwrap();
    let mut m_write = master;
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            let n = m_read.read(&mut buf).unwrap_or(0);
            let replies = {
                let mut vm = p.lock().unwrap();
                vm.receive(&buf[..n]);
                vm.tick(0.5);
                vm.take_replies()
            };
            for r in replies {
                if m_write.write_all(format!("{r}\n").as_bytes()).is_err() {
                    return;
                }
            }
            if n == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    });

    let mut node = Node::new("pty-node");
    let port = SerialLinePort::open(&slave_path, 115_200).unwrap();
    node.add_printer(
        "mk3s",
        Box::new(port),
        Envelope::new(Limits {
            max_nozzle: 300.0,
            max_bed: 120.0,
            blocked: vec![],
        }),
    );
    let program: String = (0..400)
        .map(|i| format!("G1 X{} Y{} E0.01", i % 200, (i * 3) % 200))
        .collect::<Vec<_>>()
        .join("\n");
    let hash = artifact_hash(program.as_bytes());
    node.submit(Request::Chunk {
        artifact: hash.clone(),
        size: program.len() as u64,
        offset: 0,
        data: base64::engine::general_purpose::STANDARD.encode(&program),
    });
    node.submit(Request::Deliver {
        request: 1,
        printer: "mk3s".into(),
        job: "J".into(),
        artifact: hash,
        token: "t".into(),
    });
    node.submit(Request::Start {
        request: 2,
        printer: "mk3s".into(),
        job: "J".into(),
        token: "t".into(),
    });
    node.process(10);
    let mut finished = false;
    for _ in 0..20_000 {
        if node.step(0.0).iter().any(|r| matches!(r, Response::Entry(e) if e.event == NodeEvent::Finished { job: "J".into() })) {
            finished = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(finished, "job did not finish over the pty");
    let executed: Vec<String> = printer
        .lock()
        .unwrap()
        .executed()
        .iter()
        .filter(|c| *c != "M105")
        .cloned()
        .collect();
    let mut expected: Vec<String> = program.lines().map(str::to_string).collect();
    expected.push("M400".into());
    assert_eq!(executed, expected);
}

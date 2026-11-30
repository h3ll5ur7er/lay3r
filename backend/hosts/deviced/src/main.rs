//! lay3r-deviced — the device node.
//!
//! ```text
//! lay3r-deviced [--state DIR] [--listen ADDR] [--pair] [--simulate N] [--report-rss SECONDS]
//! ```
//! `--pair` opens pairing for one app and prints the one-time code. `--simulate N` adds N virtual
//! Marlin printers that loop a long job (for the M1 mock and for resource measurements).

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;
use lay3r_deviced::server::NodeServer;
use lay3r_deviced::tls::Identity;
use lay3r_node::protocol::Request;
use lay3r_node::{Node, SimPort, artifact_hash};
use lay3r_printer_access::envelope::{Envelope, Limits};
use lay3r_sim::{Firmware, VirtualMarlin};

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| {
        args.iter()
            .position(|a| a == n)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let state = PathBuf::from(opt("--state").unwrap_or_else(|| "deviced-state".into()));
    let listen = opt("--listen").unwrap_or_else(|| "0.0.0.0:7120".into());
    let simulate: usize = opt("--simulate").and_then(|s| s.parse().ok()).unwrap_or(0);

    let identity = Identity::load_or_create(&state, "lay3r-node")?;
    let mut node = Node::new("lay3r-node").with_cache_dir(state.join("cache"));
    for i in 0..simulate {
        let name = format!("sim-{i}");
        let fw = if i % 2 == 0 {
            Firmware::Prusa
        } else {
            Firmware::Creality
        };
        let env = Envelope::new(Limits {
            max_nozzle: 300.0,
            max_bed: 120.0,
            blocked: vec!["M500".into(), "M502".into()],
        });
        node.add_printer(&name, Box::new(SimPort(VirtualMarlin::new(fw))), env);
        start_demo_job(&mut node, &name);
    }
    let server = NodeServer::new(node, identity, Some(state));
    println!("lay3r-deviced listening on {listen}");
    println!("node fingerprint {}", server.fingerprint());
    if args.iter().any(|a| a == "--pair") {
        let code = lay3r_deviced::pairing::new_code()?;
        server.open_pairing(&code);
        println!("pairing code: {code}   (enter it in lay3r → Settings → Printers → Device node)");
    }
    if let Some(secs) = opt("--report-rss").and_then(|s| s.parse::<u64>().ok()) {
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(secs)).await;
                let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
                let rss = status
                    .lines()
                    .find(|l| l.starts_with("VmRSS"))
                    .unwrap_or("VmRSS: ?");
                println!("{rss}");
            }
        });
    }
    let listener = tokio::net::TcpListener::bind(&listen).await?;
    tokio::spawn(server.clone().run_sessions(Duration::from_millis(10), 0.05));
    server.serve(listener).await
}

/// A long synthetic job so simulated printers stream continuously.
fn start_demo_job(node: &mut Node, printer: &str) {
    let mut program = String::from("G28\nM104 S215\nM140 S60\nM83\n");
    for i in 0..200_000u32 {
        let a = f64::from(i % 360).to_radians();
        let _ = writeln!(
            program,
            "G1 X{:.2} Y{:.2} E0.0123",
            100.0 + 50.0 * a.cos(),
            100.0 + 50.0 * a.sin()
        );
    }
    let hash = artifact_hash(program.as_bytes());
    for (k, part) in program.as_bytes().chunks(512 * 1024).enumerate() {
        node.submit(Request::Chunk {
            artifact: hash.clone(),
            size: program.len() as u64,
            offset: (k * 512 * 1024) as u64,
            data: base64::engine::general_purpose::STANDARD.encode(part),
        });
    }
    node.submit(Request::Deliver {
        request: 1,
        printer: printer.into(),
        job: format!("demo-{printer}"),
        artifact: hash,
        token: "demo".into(),
    });
    node.submit(Request::Start {
        request: 2,
        printer: printer.into(),
        job: format!("demo-{printer}"),
        token: "demo".into(),
    });
    node.process(usize::MAX);
}

//! `lay3r-probe` — answers the hardware questions of the M0 spikes on the real printers and
//! records transcripts as test fixtures. Safe by design: no heating, no motion.
//!
//! ```text
//! lay3r-probe serial <port> [--baud 115200] [--out transcript.jsonl] [--reopen]
//! ```
//! * does opening the port reset the board? (start banner within 4 s)
//! * firmware identity and capabilities (`M115`: EMERGENCY_PARSER, AUTOREPORT_TEMP, ADVANCED_OK)
//! * round trips per second with the real protocol (300 numbered `G4 P0`: dwell 0 ms, no motion)
//! * with `--reopen`: does closing and re-opening reset the board? **Only while the printer is idle.**
//!
//! ```text
//! lay3r-probe virtual-printer [--creality]
//! ```
//! serves a simulated Marlin printer on a pseudo-terminal and prints its path (try deviced or
//! this probe without hardware).
//!
//! ```text
//! lay3r-probe bambu <ip> <serial> <access-code> [--seconds 30] [--out transcript.jsonl]
//! ```
//! read-only: TLS (SNI = serial, leaf fingerprint shown for pinning), MQTT login, firmware
//! versions, live state, and whether Developer Mode is on. Sends no print commands.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lay3r_deviced::serial::SerialLinePort;
use lay3r_node::LinePort;
use lay3r_printer_access::marlin::{Event, State, Streamer};

struct Transcript {
    start: Instant,
    out: Option<std::fs::File>,
}

impl Transcript {
    fn log(&mut self, dir: &str, line: &str) {
        if let Some(f) = &mut self.out {
            let t = self.start.elapsed().as_secs_f64();
            let _ = writeln!(
                f,
                "{}",
                serde_json::json!({ "t": t, "dir": dir, "line": line })
            );
        }
    }
}

fn collect(port: &mut SerialLinePort, tr: &mut Transcript, for_how_long: Duration) -> Vec<String> {
    let until = Instant::now() + for_how_long;
    let mut lines = Vec::new();
    while Instant::now() < until {
        for l in port.receive() {
            tr.log("rx", &l);
            lines.push(l);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    lines
}

fn send(port: &mut SerialLinePort, tr: &mut Transcript, line: &str) {
    tr.log("tx", line);
    port.send(line);
}

fn serial(args: &[String]) -> std::io::Result<()> {
    let opt = |n: &str| {
        args.iter()
            .position(|a| a == n)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let path = PathBuf::from(
        args.first()
            .ok_or_else(|| std::io::Error::other("usage: lay3r-probe serial <port>"))?,
    );
    let rate: u32 = opt("--baud")
        .and_then(|b| b.parse().ok())
        .unwrap_or(115_200);
    let mut tr = Transcript {
        start: Instant::now(),
        out: opt("--out").map(std::fs::File::create).transpose()?,
    };

    println!("== {} at {rate} baud", path.display());
    let mut port = SerialLinePort::open(&path, rate)?;
    let boot = collect(&mut port, &mut tr, Duration::from_secs(4));
    let reset_on_open = boot.iter().any(|l| l.trim() == "start");
    println!(
        "reset on open        {}",
        if reset_on_open {
            "YES (start banner seen)"
        } else {
            "no"
        }
    );

    send(&mut port, &mut tr, "M115");
    let ident = collect(&mut port, &mut tr, Duration::from_secs(2));
    let fw = ident
        .iter()
        .find(|l| l.contains("FIRMWARE_NAME"))
        .cloned()
        .unwrap_or_else(|| "(no M115 reply)".into());
    println!("firmware             {fw}");
    for cap in [
        "EMERGENCY_PARSER",
        "AUTOREPORT_TEMP",
        "ADVANCED_OK",
        "HOST_ACTION_COMMANDS",
        "PROMPT_SUPPORT",
    ] {
        let v = ident
            .iter()
            .find_map(|l| l.strip_prefix(&format!("Cap:{cap}:")))
            .unwrap_or("(not reported)");
        println!("  Cap {cap:<20} {v}");
    }

    let program = "G4 P0\n".repeat(300);
    let mut s = Streamer::new(&program, 1);
    let t0 = Instant::now();
    let mut resends = 0;
    let mut last_rx = Instant::now();
    while !matches!(s.state(), State::Finished | State::Failed)
        && t0.elapsed() < Duration::from_mins(1)
    {
        while let Some(l) = s.poll_transmit() {
            send(&mut port, &mut tr, &l);
        }
        let lines = port.receive();
        if lines.is_empty() && last_rx.elapsed() > Duration::from_secs(2) {
            s.on_timeout();
            last_rx = Instant::now();
        }
        for l in lines {
            last_rx = Instant::now();
            tr.log("rx", &l);
            if l.starts_with("Resend") {
                resends += 1;
            }
            for e in s.on_line(&l) {
                if let Event::Halted(r) = e {
                    println!("HALTED: {r}");
                }
            }
        }
        std::thread::sleep(Duration::from_micros(200)); // keep the round trip honest without spinning
    }
    let secs = t0.elapsed().as_secs_f64();
    println!(
        "protocol round trip  {:.0} lines/s (300 numbered G4 P0, window 1, {resends} resends, {:?})",
        300.0 / secs,
        s.state()
    );

    if args.iter().any(|a| a == "--reopen") {
        drop(port);
        std::thread::sleep(Duration::from_millis(500));
        let mut again = SerialLinePort::open(&path, rate)?;
        let boot = collect(&mut again, &mut tr, Duration::from_secs(4));
        println!(
            "reset on re-open     {}",
            if boot.iter().any(|l| l.trim() == "start") {
                "YES"
            } else {
                "no"
            }
        );
    }
    Ok(())
}

fn virtual_printer(args: &[String]) -> std::io::Result<()> {
    use std::io::{Read, Write};
    let fw = if args.iter().any(|a| a == "--creality") {
        lay3r_sim::Firmware::Creality
    } else {
        lay3r_sim::Firmware::Prusa
    };
    let pty = nix::pty::openpty(None, None).map_err(std::io::Error::other)?;
    let path = nix::unistd::ttyname(&pty.slave).map_err(std::io::Error::other)?;
    lay3r_deviced::serial::configure(&std::fs::File::from(pty.slave.try_clone()?), 115_200)?;
    println!("virtual {fw:?} printer on {}", path.display());
    // non-blocking, so simulated time (heating, homing) advances while the host waits
    let flags = nix::fcntl::OFlag::from_bits_truncate(
        nix::fcntl::fcntl(&pty.master, nix::fcntl::FcntlArg::F_GETFL)
            .map_err(std::io::Error::other)?,
    );
    nix::fcntl::fcntl(
        &pty.master,
        nix::fcntl::FcntlArg::F_SETFL(flags | nix::fcntl::OFlag::O_NONBLOCK),
    )
    .map_err(std::io::Error::other)?;
    let mut master = std::fs::File::from(pty.master);
    let mut vm = lay3r_sim::VirtualMarlin::new(fw);
    let mut buf = [0u8; 4096];
    let _keep_slave_open = pty.slave;
    let mut last_tick = std::time::Instant::now();
    loop {
        let n = match master.read(&mut buf) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => 0,
            Err(e) => return Err(e),
        };
        vm.receive(&buf[..n]);
        if last_tick.elapsed() >= Duration::from_millis(250) {
            vm.tick(last_tick.elapsed().as_secs_f64() * 4.0); // heaters run 4× faster than real
            last_tick = std::time::Instant::now();
        }
        for r in vm.take_replies() {
            master.write_all(format!("{r}\n").as_bytes())?;
        }
        if n == 0 {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn bambu(args: &[String]) -> std::io::Result<()> {
    let [ip, serial, code, ..] = args else {
        return Err(std::io::Error::other(
            "usage: lay3r-probe bambu <ip> <serial> <access-code>",
        ));
    };
    let opt = |n: &str| {
        args.iter()
            .position(|a| a == n)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let seconds: u64 = opt("--seconds").and_then(|s| s.parse().ok()).unwrap_or(30);
    let out = opt("--out");
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(lay3r_deviced::bambu::probe(
            ip,
            8883,
            serial,
            code,
            seconds,
            out.as_deref(),
        ))
        .map(|_| ())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("serial") => serial(&args[1..]),
        Some("virtual-printer") => virtual_printer(&args[1..]),
        Some("bambu") => bambu(&args[1..]),
        _ => {
            eprintln!(
                "usage: lay3r-probe serial <port> [--baud 115200] [--out transcript.jsonl] [--reopen]"
            );
            eprintln!("       lay3r-probe virtual-printer [--creality]");
            eprintln!(
                "       lay3r-probe bambu <ip> <serial> <access-code> [--seconds 30] [--out transcript.jsonl]"
            );
            std::process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

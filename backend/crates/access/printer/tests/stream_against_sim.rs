#![allow(clippy::unwrap_used)] // integration-test helpers may unwrap
//! The streamer against the virtual Marlin printer, through a noisy line.
//!
//! The central invariant of host streaming (STRIDE H-12 T, residuality S-04): whatever the line
//! noise, the printer executes every program line **exactly once, in order**.

use std::collections::HashSet;
use std::fmt::Write as _;

use lay3r_printer_access::marlin::{Event, State, Streamer, clean};
use lay3r_sim::{Firmware, VirtualMarlin};
use proptest::prelude::*;

/// Faults injected on the wire, by message counter.
#[derive(Debug, Clone, Default)]
struct Noise {
    /// Host → printer transmissions whose byte at `pos % len` is flipped.
    corrupt_tx: HashSet<usize>,
    /// Host → printer transmissions lost entirely.
    drop_tx: HashSet<usize>,
    /// Printer → host replies lost.
    drop_rx: HashSet<usize>,
}

struct Outcome {
    executed: Vec<String>,
    state: State,
    rounds: usize,
    resets: usize,
}

fn run(
    program: &str,
    firmware: Firmware,
    window: usize,
    noise: &Noise,
    max_rounds: usize,
) -> Outcome {
    let mut printer = VirtualMarlin::new(firmware);
    let mut host = Streamer::new(program, window);
    let (mut tx, mut rx, mut resets) = (0usize, 0usize, 0usize);
    let mut rounds = 0;
    while rounds < max_rounds {
        rounds += 1;
        let mut activity = false;
        while let Some(line) = host.poll_transmit() {
            activity = true;
            let k = tx;
            tx += 1;
            if noise.drop_tx.contains(&k) {
                continue;
            }
            let mut bytes = line.into_bytes();
            if noise.corrupt_tx.contains(&k) && bytes.len() > 2 {
                let i = 1 + k % (bytes.len() - 1);
                bytes[i] ^= 0b0010_0000; // flip a bit, keep it printable
            }
            bytes.push(b'\n');
            printer.receive(&bytes);
        }
        let replies = printer.take_replies();
        for r in replies {
            activity = true;
            let k = rx;
            rx += 1;
            if noise.drop_rx.contains(&k) {
                continue;
            }
            for e in host.on_line(&r) {
                if e == Event::PrinterReset {
                    resets += 1;
                }
            }
        }
        if !activity
            && matches!(host.state(), State::Finished | State::Failed)
            && !printer.is_busy()
        {
            break;
        }
        if !activity {
            if printer.is_busy() {
                printer.tick(1.0);
            } else {
                host.on_timeout();
            }
        }
    }
    Outcome {
        executed: printer.executed().to_vec(),
        state: host.state(),
        rounds,
        resets,
    }
}

/// What the printer must execute: the program, then the end-of-print sentinel.
fn program_lines(program: &str) -> Vec<String> {
    let mut v: Vec<String> = program
        .lines()
        .filter_map(clean)
        .map(str::to_string)
        .collect();
    v.push("M400".into());
    v
}

fn sample_program(n: usize) -> String {
    let mut p = String::from("G28 ; home\nM109 S215\nM83\n");
    for i in 0..n {
        let _ = writeln!(
            p,
            "G1 X{}.{} Y{} E0.0{} ; move {i}",
            i % 200,
            i % 10,
            (i * 7) % 200,
            i % 9
        );
    }
    p
}

#[test]
fn clean_line_streams_everything_once() {
    let program = sample_program(500);
    let out = run(&program, Firmware::Prusa, 1, &Noise::default(), 100_000);
    assert_eq!(out.state, State::Finished);
    assert_eq!(out.executed, program_lines(&program));
    assert_eq!(out.resets, 0);
}

#[test]
fn every_tenth_line_corrupted_still_executes_once_in_order() {
    let program = sample_program(300);
    let noise = Noise {
        corrupt_tx: (0..2000).step_by(10).collect(),
        ..Noise::default()
    };
    let out = run(&program, Firmware::Creality, 1, &noise, 100_000);
    assert_eq!(out.state, State::Finished);
    assert_eq!(out.executed, program_lines(&program));
}

#[test]
fn emergency_stop_halts_the_printer_mid_stream() {
    let program = sample_program(200);
    let mut printer = VirtualMarlin::new(Firmware::Prusa);
    let mut host = Streamer::new(&program, 1);
    for step in 0..400 {
        if step == 100 {
            host.emergency_stop();
        }
        while let Some(line) = host.poll_transmit() {
            printer.receive(format!("{line}\n").as_bytes());
            if line == "M112" {
                assert!(printer.is_halted(), "halted by the very next transmission");
            }
        }
        for r in printer.take_replies() {
            host.on_line(&r);
        }
        printer.tick(1.0);
    }
    assert!(printer.is_halted());
    assert_eq!(host.state(), State::Failed);
    assert!(printer.executed().len() < program_lines(&program).len());
}

#[test]
fn a_board_reset_mid_print_is_detected_and_streaming_stops() {
    let program = sample_program(200);
    let mut printer = VirtualMarlin::new(Firmware::Prusa);
    let mut host = Streamer::new(&program, 1);
    let mut reset_seen = false;
    for step in 0..2000 {
        if step == 50 {
            printer.reset(); // e.g. the port was reopened and DTR reset the Einsy board
        }
        while let Some(line) = host.poll_transmit() {
            printer.receive(format!("{line}\n").as_bytes());
        }
        for r in printer.take_replies() {
            reset_seen |= host.on_line(&r).contains(&Event::PrinterReset);
        }
        printer.tick(1.0);
    }
    assert!(reset_seen);
    assert_eq!(host.state(), State::Failed);
}

proptest! {
    // 300 cases by default; CI's nightly stress job sets PROPTEST_CASES=20000
    #![proptest_config(ProptestConfig {
        cases: std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(300),
        ..ProptestConfig::default()
    })]

    /// The invariant under random noise in both directions, for both firmwares and window sizes.
    #[test]
    fn random_noise_never_loses_or_repeats_a_line(
        lines in 1usize..120,
        corrupt in proptest::collection::hash_set(0usize..600, 0..40),
        drop_tx in proptest::collection::hash_set(0usize..600, 0..20),
        drop_rx in proptest::collection::hash_set(0usize..1200, 0..40),
        prusa in any::<bool>(),
        window in 1usize..4,
    ) {
        let program = sample_program(lines);
        let noise = Noise { corrupt_tx: corrupt, drop_tx, drop_rx };
        let fw = if prusa { Firmware::Prusa } else { Firmware::Creality };
        let out = run(&program, fw, window, &noise, 200_000);
        prop_assert_eq!(out.state, State::Finished, "stuck after {} rounds", out.rounds);
        prop_assert_eq!(out.executed, program_lines(&program));
    }
}

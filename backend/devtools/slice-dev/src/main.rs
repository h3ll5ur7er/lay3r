//! Developer tool: slice an STL with lay3r-slicer, validate the G-code with ToolpathEngine and
//! print a report. Plays the role of PrintManager for the spike (it orchestrates two engines).
//!
//! usage: lay3r-slice-dev <model.stl> [--printer mk3s|ender5] [--infill 0.15] [--out file.gcode]
//!                        [--print /dev/serial/by-id/…]
//!
//! `--print` streams the validated result to a USB printer after you confirm that the bed is
//! clear (ADR-007). While printing, type a command and Enter: `p` pause, `r` resume,
//! `a` abort (heaters off, lift, motors off), `!` emergency stop (M112).

use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use lay3r_mesh::{Limits, parse_stl};
use lay3r_slicer::{PrintSettings, PrinterProfile, slice};
use lay3r_toolpath::{Envelope, validate};

/// The envelope that belongs to a printer profile (deviced holds the authoritative copy).
fn envelope(p: &PrinterProfile) -> Envelope {
    // purge lines run slightly outside the printable area on both printers
    Envelope::for_bed([0.0, -4.0], [p.bed[0], p.bed[1]], p.max_z)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(input) = args.first() else {
        eprintln!(
            "usage: lay3r-slice-dev <model.stl> [--printer mk3s|ender5] [--infill 0.15] [--out file.gcode]"
        );
        return ExitCode::from(2);
    };
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let printer = match opt("--printer").as_deref() {
        Some("ender5") => PrinterProfile::ender5_pro(),
        _ => PrinterProfile::prusa_mk3s(),
    };
    let mut settings = PrintSettings::standard_pla();
    if let Some(d) = opt("--infill").and_then(|s| s.parse().ok()) {
        settings.infill_density = d;
    }
    let bytes = match std::fs::read(input) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("cannot read {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mesh = match parse_stl(&bytes, Limits::default()) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let out = match slice(&mesh, &printer, &settings, &AtomicBool::new(false)) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let (analysis, violations) = validate(&out.gcode, &envelope(&printer));
    let r = &out.report;
    let t = &r.timings;
    println!(
        "model        {input} ({} triangles, {:.0} mm³)",
        mesh.triangles.len(),
        r.model_volume_mm3
    );
    println!("printer      {}", printer.name);
    println!("layers       {}", r.layers);
    println!(
        "slice time   {:.0} ms (sections {:.0}, walls {:.0}, skins {:.0}, toolpaths {:.0})",
        ms(t.total),
        ms(t.section),
        ms(t.regions),
        ms(t.skins),
        ms(t.toolpaths)
    );
    println!(
        "filament     {:.2} m, {:.1} g PLA",
        analysis.filament_mm / 1000.0,
        analysis.filament_volume_mm3 * 1.24 / 1000.0
    );
    println!(
        "print time   {} (estimate, moves only)",
        hms(analysis.estimated_seconds)
    );
    println!(
        "travel       {:.1} m, {} retractions",
        analysis.travel_mm / 1000.0,
        analysis.retractions
    );
    for (name, f) in &analysis.features {
        println!(
            "  {name:<14} {:>8.1} m  {:>9}",
            f.extruded_mm / 1000.0,
            hms(f.seconds)
        );
    }
    for w in &r.warnings {
        println!("warning      {w}");
    }
    if violations.is_empty() {
        println!("validator    OK (envelope of {})", printer.id);
    } else {
        println!("validator    {} violation(s):", violations.len());
        for v in violations.iter().take(10) {
            println!("  line {}: {} {}", v.line, v.rule, v.detail);
        }
    }
    if let Some(path) = opt("--out")
        && let Err(e) = std::fs::write(&path, &out.gcode)
    {
        eprintln!("cannot write {path}: {e}");
        return ExitCode::FAILURE;
    }
    if !violations.is_empty() {
        return ExitCode::FAILURE;
    }
    if let Some(port) = opt("--print") {
        return match print(&port, &out.gcode) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("print failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    ExitCode::SUCCESS
}

/// Stream `gcode` to the printer on `port` (the first real prints of lay3r, M0 hand-off).
#[cfg(unix)]
fn print(port: &str, gcode: &str) -> std::io::Result<()> {
    use std::io::BufRead;
    use std::time::{Duration, Instant};

    use lay3r_deviced::serial::SerialLinePort;
    use lay3r_node::LinePort;
    use lay3r_printer_access::marlin::{Event, State, Streamer};

    println!("\nIs the bed clear and is someone watching the printer? Type 'yes' to start:");
    let stdin = std::io::stdin();
    let mut answer = String::new();
    stdin.lock().read_line(&mut answer)?;
    if answer.trim() != "yes" {
        println!("not started");
        return Ok(());
    }
    let mut serial = SerialLinePort::open(std::path::Path::new(port), 115_200)?;
    std::thread::sleep(Duration::from_secs(3)); // a board that resets on open needs its boot time
    serial.receive();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                return;
            }
        }
    });
    let mut s = Streamer::new(gcode, 1);
    let total = s.total();
    let start = Instant::now();
    let mut last_rx = Instant::now();
    let mut last_report = Instant::now();
    let mut polls = Instant::now();
    loop {
        for cmd in rx.try_iter() {
            match cmd.trim() {
                "p" => {
                    s.pause();
                    println!("paused (the printer finishes the moves it already has)");
                }
                "r" => {
                    s.resume();
                    println!("resumed");
                }
                "a" => {
                    println!("aborting: heaters off, lift, motors off");
                    s = Streamer::new("M104 S0\nM140 S0\nM107\nG91\nG1 Z10 F600\nG90\nM84\n", 1);
                }
                "!" => {
                    s.emergency_stop();
                    println!("EMERGENCY STOP sent (M112): the printer must be reset");
                }
                _ => println!("p = pause, r = resume, a = abort, ! = emergency stop"),
            }
        }
        if polls.elapsed() > Duration::from_secs(5) {
            s.enqueue_priority("M105");
            polls = Instant::now();
        }
        while let Some(line) = s.poll_transmit() {
            serial.send(&line);
        }
        let lines = serial.receive();
        if lines.is_empty() {
            if last_rx.elapsed() > Duration::from_secs(10) {
                s.on_timeout();
                last_rx = Instant::now();
            }
            std::thread::sleep(Duration::from_millis(1));
        } else {
            last_rx = Instant::now();
        }
        for l in lines {
            for e in s.on_line(&l) {
                match e {
                    Event::Temperatures { nozzle, bed }
                        if last_report.elapsed() > Duration::from_secs(10) =>
                    {
                        let pct = 100.0 * s.acknowledged() as f64 / total.max(1) as f64;
                        let mins = start.elapsed().as_secs_f64() / 60.0;
                        println!(
                            "{pct:5.1} %  nozzle {:.0}/{:.0}  bed {:.0}/{:.0}  {mins:.0} min",
                            nozzle.0, nozzle.1, bed.0, bed.1
                        );
                        last_report = Instant::now();
                    }
                    Event::PrinterReset => println!("the printer RESET itself: print lost"),
                    Event::Halted(r) => println!("the printer HALTED: {r}"),
                    Event::ActionPause => {
                        println!("the printer asked to pause (filament runout?): type r to resume");
                    }
                    Event::Finished => println!(
                        "finished in {:.1} min",
                        start.elapsed().as_secs_f64() / 60.0
                    ),
                    _ => {}
                }
            }
        }
        if matches!(s.state(), State::Finished | State::Failed) {
            return Ok(());
        }
    }
}

#[cfg(not(unix))]
fn print(_: &str, _: &str) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "printing from the dev tool needs Linux or macOS",
    ))
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn hms(s: f64) -> String {
    let s = s.round() as u64;
    format!("{}h {:02}m {:02}s", s / 3600, s % 3600 / 60, s % 60)
}

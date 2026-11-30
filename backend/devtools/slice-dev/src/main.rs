//! Developer tool: slice an STL with lay3r-slicer, validate the G-code with ToolpathEngine and
//! print a report. Plays the role of PrintManager for the spike (it orchestrates two engines).
//!
//! usage: lay3r-slice-dev <model.stl> [--printer mk3s|ender5] [--infill 0.15] [--out file.gcode]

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
    if violations.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn hms(s: f64) -> String {
    let s = s.round() as u64;
    format!("{}h {:02}m {:02}s", s / 3600, s % 3600 / 60, s % 60)
}

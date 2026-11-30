//! A USB serial printer as a [`LinePort`] (Prusa MK3S+, Ender 5 Pro — stock Marlin firmware).
//!
//! The port is opened with plain `std::fs` and configured through termios (no `unsafe`):
//! raw mode, 8N1, the requested baud rate, `CLOCAL`, and **`HUPCL` cleared**, so closing the
//! port does not drop DTR and a later re-open does not reset the board (S-05). Whether the very
//! first open resets a board depends on the board and is measured with `lay3r-probe serial`.
//! A reader thread splits incoming bytes into lines.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

use lay3r_node::LinePort;
use nix::fcntl::OFlag;
use nix::sys::termios::{self, BaudRate, ControlFlags, SetArg, SpecialCharacterIndices};

pub struct SerialLinePort {
    writer: File,
    rx: mpsc::Receiver<String>,
    stop: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
}

fn baud(rate: u32) -> std::io::Result<BaudRate> {
    Ok(match rate {
        57_600 => BaudRate::B57600,
        115_200 => BaudRate::B115200,
        230_400 => BaudRate::B230400,
        250_000 | 500_000 => BaudRate::B500000, // Linux has no B250000; Marlin boards commonly run 115200
        _ => {
            return Err(std::io::Error::other(format!(
                "unsupported baud rate {rate}"
            )));
        }
    })
}

/// Configure an open TTY: raw 8N1, `rate`, no hang-up on close, reads return after 100 ms.
pub fn configure(file: &File, rate: u32) -> std::io::Result<()> {
    let mut t = termios::tcgetattr(file).map_err(std::io::Error::other)?;
    termios::cfmakeraw(&mut t);
    t.control_flags |= ControlFlags::CLOCAL | ControlFlags::CREAD | ControlFlags::CS8;
    t.control_flags &= !(ControlFlags::HUPCL
        | ControlFlags::CRTSCTS
        | ControlFlags::PARENB
        | ControlFlags::CSTOPB);
    t.control_chars[SpecialCharacterIndices::VMIN as usize] = 0;
    t.control_chars[SpecialCharacterIndices::VTIME as usize] = 1;
    termios::cfsetspeed(&mut t, baud(rate)?).map_err(std::io::Error::other)?;
    termios::tcsetattr(file, SetArg::TCSANOW, &t).map_err(std::io::Error::other)
}

impl SerialLinePort {
    pub fn open(path: &Path, rate: u32) -> std::io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(OFlag::O_NOCTTY.bits())
            .open(path)?;
        configure(&file, rate)?;
        let mut reading = file.try_clone()?;
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_reader = stop.clone();
        let reader = std::thread::Builder::new()
            .name(format!("serial {}", path.display()))
            .spawn(move || {
                let mut buf = [0u8; 4096];
                let mut line = Vec::with_capacity(256);
                while !stop_reader.load(Ordering::Relaxed) {
                    match reading.read(&mut buf) {
                        Ok(0) => {}
                        Ok(n) => {
                            for &b in &buf[..n] {
                                if b == b'\n' {
                                    let text = String::from_utf8_lossy(&line)
                                        .trim_end_matches('\r')
                                        .to_string();
                                    line.clear();
                                    if tx.send(text).is_err() {
                                        return;
                                    }
                                } else if line.len() < 4096 {
                                    line.push(b);
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(_) => return, // unplugged: the session sees silence and times out
                    }
                }
            })?;
        Ok(Self {
            writer: file,
            rx,
            stop,
            reader: Some(reader),
        })
    }
}

impl LinePort for SerialLinePort {
    fn send(&mut self, line: &str) {
        let mut bytes = Vec::with_capacity(line.len() + 1);
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
        let _ = self.writer.write_all(&bytes);
    }

    fn receive(&mut self) -> Vec<String> {
        self.rx.try_iter().collect()
    }
}

impl Drop for SerialLinePort {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(r) = self.reader.take() {
            let _ = r.join();
        }
    }
}

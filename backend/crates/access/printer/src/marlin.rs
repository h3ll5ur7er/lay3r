//! Host side of the Marlin serial protocol, as a sans-IO state machine.
//!
//! The I/O layer (a serial port in deviced, an in-memory simulator in tests) feeds received lines
//! into [`Streamer::on_line`], asks [`Streamer::poll_transmit`] what to write next and calls
//! [`Streamer::on_timeout`] when the printer stays silent. All protocol decisions live here, so
//! they are tested without hardware (docs/Architecture/Printer-protocols.md):
//!
//! * every line carries a line number and a checksum (`N12 G1 X10*57`);
//! * `Resend: n` rewinds to line `n`; the `ok` that follows a resend request is not an ack;
//! * on a timeout the oldest unacknowledged line is sent again — a duplicate is never executed
//!   twice, because the firmware rejects it and asks for the next line instead;
//! * resends are served from a **history** of sent lines, not only from the lines in flight: line
//!   noise can produce stray `ok`s (a bit flip turns `*` into a newline, the firmware answers the
//!   fragment with `Unknown command` + `ok`), so a line may be acknowledged that the firmware never
//!   executed. The firmware's line-number check catches it and asks again; the history answers.
//!   (Found by the property test against the virtual printer.)
//! * the `Error: … Last Line: n` line counts as a resend request too, so a lost `Resend:` line
//!   does not lose the information;
//! * a numbered `M400` sentinel follows the program, and after its `ok` a deliberately
//!   mis-numbered probe makes the firmware report `Last Line: n`: the job is finished only when
//!   that is the sentinel. Anything lost at the very end is resent from the history.
//! * `busy: processing` keeps the line in flight without timing out;
//! * a `start` banner means the board was reset: the print is lost and streaming stops;
//! * priority commands (tune, pause) go before the next G-code line; the emergency stop skips the
//!   line numbering and every queue.

use std::collections::VecDeque;

/// Marlin's checksum: XOR of all bytes of `N<n> <command>`.
#[must_use]
pub fn checksum(s: &str) -> u8 {
    s.bytes().fold(0, |a, b| a ^ b)
}

/// The wire form of a numbered command.
#[must_use]
pub fn numbered(n: u32, command: &str) -> String {
    let body = format!("N{n} {command}");
    let cs = checksum(&body);
    format!("{body}*{cs}")
}

/// Strip comments and whitespace; `None` for lines that carry no command.
#[must_use]
pub fn clean(line: &str) -> Option<&str> {
    let code = line.split(';').next().unwrap_or("").trim();
    (!code.is_empty()).then_some(code)
}

/// What the streamer learned from the printer.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Temperature report (nozzle current/target, bed current/target).
    Temperatures { nozzle: (f64, f64), bed: (f64, f64) },
    /// A program line was acknowledged; `index` counts program lines from 0.
    Progress { acknowledged: usize, total: usize },
    /// All program lines were acknowledged.
    Finished,
    /// The board reset itself (or was reset): whatever was printing is lost.
    PrinterReset,
    /// The firmware halted (M112, thermal runaway, …).
    Halted(String),
    /// The printer asked for a pause (`//action:pause`, e.g. filament runout).
    ActionPause,
    /// The printer answered an identity query.
    Firmware(String),
    /// An error that the protocol handled (checksum, line number) — for diagnostics only.
    Recovered(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Waiting for the M110 that resets line numbers to be acknowledged.
    Syncing,
    Streaming,
    Paused,
    /// Everything was acknowledged; the probe confirms what the printer really executed.
    Verifying,
    Finished,
    /// Reset or halt: nothing more is sent.
    Failed,
}

/// A line in flight (sent, not yet acknowledged).
#[derive(Debug, Clone)]
struct Sent {
    n: u32,
    wire: String,
    /// Program line index, or `None` for priority / housekeeping commands.
    program_index: Option<usize>,
}

/// Where program lines come from. Lines are pulled lazily, so a 100 MB job never sits in memory
/// (a Pi 2/3 node has 1 GB; found by the memory measurement in the deviced spike).
pub type Source = Box<dyn Iterator<Item = String> + Send>;

pub struct Streamer {
    /// Raw program lines (comments and blanks are dropped while pulling).
    source: Source,
    /// Number of command lines of the user's program (without the sentinel).
    user_lines: usize,
    /// Program lines (including the sentinel) handed out so far.
    next_program: usize,
    /// A resend request already handled for this line number (Error and Resend both carry it).
    pending_resend: Option<u32>,
    acknowledged: usize,
    next_n: u32,
    in_flight: VecDeque<Sent>,
    /// The last [`HISTORY`] numbered lines sent, for resend requests.
    history: VecDeque<Sent>,
    /// Numbered lines to send again after a resend request (oldest first).
    resend: VecDeque<Sent>,
    priority: VecDeque<String>,
    emergency: bool,
    window: usize,
    ignore_oks: u32,
    busy: bool,
    probe_due: bool,
    state: State,
}

impl Streamer {
    /// A streamer for `program` (raw G-code; comments and blank lines are dropped).
    /// `window` is the number of unacknowledged lines allowed: 1 is safe everywhere.
    #[must_use]
    pub fn new(program: &str, window: usize) -> Self {
        let lines: Vec<String> = program
            .lines()
            .filter_map(clean)
            .map(str::to_string)
            .collect();
        let n = lines.len();
        Self::from_source(Box::new(lines.into_iter()), n, window)
    }

    /// A streamer that pulls raw lines from `source` on demand. `command_lines` is the number of
    /// lines that carry a command (see [`count_commands`]); it drives progress and completion.
    #[must_use]
    pub fn from_source(source: Source, command_lines: usize, window: usize) -> Self {
        let mut s = Self {
            source,
            user_lines: command_lines,
            next_program: 0,
            pending_resend: None,
            acknowledged: 0,
            next_n: 1,
            in_flight: VecDeque::new(),
            history: VecDeque::new(),
            resend: VecDeque::new(),
            priority: VecDeque::new(),
            emergency: false,
            window: window.max(1),
            ignore_oks: 0,
            busy: false,
            probe_due: false,
            state: State::Syncing,
        };
        // reset the firmware's line counter first
        s.resend.push_back(Sent {
            n: 0,
            wire: numbered(0, "M110 N0"),
            program_index: None,
        });
        s
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.state
    }

    /// Lines of the user's program.
    #[must_use]
    pub fn total(&self) -> usize {
        self.user_lines
    }

    /// Program lines acknowledged so far (the print's progress).
    #[must_use]
    pub fn acknowledged(&self) -> usize {
        self.acknowledged.min(self.user_lines)
    }

    /// Queue a command to go before the next G-code line (tune, pause sequence, M105 poll).
    pub fn enqueue_priority(&mut self, command: &str) {
        if let Some(c) = clean(command) {
            self.priority.push_back(c.to_string());
        }
    }

    /// Request the emergency stop. The next [`Streamer::poll_transmit`] returns `M112` at once.
    pub fn emergency_stop(&mut self) {
        self.emergency = true;
    }

    pub fn pause(&mut self) {
        if self.state == State::Streaming {
            self.state = State::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == State::Paused {
            self.state = State::Streaming;
        }
    }

    /// The next line to write to the printer, if the protocol allows one now.
    pub fn poll_transmit(&mut self) -> Option<String> {
        if self.emergency {
            self.emergency = false;
            self.state = State::Failed;
            self.resend.clear();
            self.priority.clear();
            return Some("M112".to_string()); // unnumbered: EMERGENCY_PARSER acts on it while parsing
        }
        if self.state == State::Failed {
            return None;
        }
        if self.in_flight.len() >= self.window {
            return None;
        }
        if let Some(s) = self.resend.pop_front() {
            let wire = s.wire.clone();
            self.remember(s.clone());
            self.in_flight.push_back(s);
            return Some(wire);
        }
        if self.state == State::Verifying {
            if self.probe_due && self.in_flight.is_empty() {
                self.probe_due = false;
                // a valid line with a wrong number: the firmware answers with its last line number
                return Some(numbered(self.next_n + PROBE_GAP, "M105"));
            }
            return None;
        }
        if self.state == State::Syncing {
            return None;
        }
        if let Some(cmd) = self.priority.pop_front() {
            return Some(self.send(&cmd, None));
        }
        if self.state != State::Streaming || self.next_program > self.user_lines {
            return None;
        }
        let i = self.next_program;
        let cmd = if i < self.user_lines {
            loop {
                let Some(raw) = self.source.next() else {
                    // the source ended early (file truncated?): finish with what we have
                    self.user_lines = i;
                    break SENTINEL.to_string();
                };
                if let Some(c) = clean(&raw) {
                    break c.to_string();
                }
            }
        } else {
            SENTINEL.to_string()
        };
        self.next_program += 1;
        Some(self.send(&cmd, Some(i)))
    }

    fn send(&mut self, command: &str, program_index: Option<usize>) -> String {
        let n = self.next_n;
        self.next_n += 1;
        let wire = numbered(n, command);
        let sent = Sent {
            n,
            wire: wire.clone(),
            program_index,
        };
        self.remember(sent.clone());
        self.in_flight.push_back(sent);
        wire
    }

    fn remember(&mut self, sent: Sent) {
        if self.history.back().is_some_and(|h| h.n >= sent.n) {
            return; // a resend of a line we already remember
        }
        self.history.push_back(sent);
        if self.history.len() > HISTORY {
            self.history.pop_front();
        }
    }

    /// The printer was silent for too long. Unless it said it is busy, send the oldest
    /// unacknowledged line again (safe: the firmware never executes a duplicate).
    pub fn on_timeout(&mut self) {
        if self.busy {
            self.busy = false; // the next silence counts
            return;
        }
        if self.state == State::Verifying && self.in_flight.is_empty() {
            self.probe_due = true; // the probe or its answer was lost
            return;
        }
        if let Some(oldest) = self.in_flight.pop_front() {
            let mut rest: VecDeque<Sent> = std::mem::take(&mut self.in_flight);
            rest.push_front(oldest);
            rest.extend(std::mem::take(&mut self.resend));
            self.resend = rest;
        }
    }

    /// Process one line received from the printer.
    pub fn on_line(&mut self, line: &str) -> Vec<Event> {
        let line = line.trim();
        let mut events = Vec::new();
        if line.is_empty() {
            return events;
        }
        if line == "start" {
            if self.state != State::Syncing || self.next_n > 1 {
                self.state = State::Failed;
                events.push(Event::PrinterReset);
            }
            return events;
        }
        if line.contains("busy:") {
            self.busy = true;
            return events;
        }
        if let Some(t) = parse_temperatures(line) {
            events.push(t);
        }
        if line.starts_with("FIRMWARE_NAME:") {
            events.push(Event::Firmware(line.to_string()));
        }
        if line.contains("//action:pause") || line.contains("//action:paused") {
            self.pause();
            events.push(Event::ActionPause);
        }
        if line.starts_with("Error:") || line.starts_with("!!") {
            let lower = line.to_ascii_lowercase();
            if lower.contains("halted") || lower.contains("kill") || lower.contains("thermal") {
                self.state = State::Failed;
                events.push(Event::Halted(line.to_string()));
                return events;
            }
            events.push(Event::Recovered(line.to_string()));
            // "Last Line: n" means n was executed and n + 1 will be requested
            if let Some(last) = parse_last_line(line) {
                events.extend(self.request_resend(last + 1));
            }
            return events;
        }
        if let Some(n) = parse_resend(line) {
            events.extend(self.request_resend(n));
            return events;
        }
        if line == "ok" || line.starts_with("ok ") {
            self.busy = false;
            self.pending_resend = None;
            if self.ignore_oks > 0 {
                self.ignore_oks -= 1;
                return events;
            }
            self.on_ok(&mut events);
        }
        events
    }

    /// Error and Resend lines both announce the same request; handle it once, and skip the one
    /// `ok` that follows it.
    fn request_resend(&mut self, n: u32) -> Vec<Event> {
        if self.pending_resend == Some(n) {
            return Vec::new();
        }
        self.pending_resend = Some(n);
        self.ignore_oks += 1;
        self.on_resend(n)
    }

    fn on_ok(&mut self, events: &mut Vec<Event>) {
        let Some(done) = self.in_flight.pop_front() else {
            return;
        };
        if done.n == 0 && self.state == State::Syncing {
            self.state = State::Streaming;
        }
        if let Some(i) = done.program_index {
            self.acknowledged = self.acknowledged.max(i + 1);
            if i < self.user_lines {
                events.push(Event::Progress {
                    acknowledged: self.acknowledged,
                    total: self.user_lines,
                });
            }
            if self.acknowledged == self.user_lines + 1
                && self.resend.is_empty()
                && self.state == State::Streaming
            {
                self.state = State::Verifying;
                self.probe_due = true;
            }
        }
    }

    /// The firmware executed everything up to `n - 1` and wants `n` and later again.
    fn on_resend(&mut self, n: u32) -> Vec<Event> {
        let mut events = Vec::new();
        // lines in flight below n were executed: acknowledge them
        while self.in_flight.front().is_some_and(|f| f.n < n) {
            self.on_ok(&mut events);
        }
        self.in_flight.clear();
        self.resend.clear();
        if self.history.front().is_some_and(|h| h.n > n) || (self.history.is_empty() && n > 0) {
            // older than our memory: we cannot know what the printer misses
            self.state = State::Failed;
            events.push(Event::Halted(format!(
                "printer asked for line {n}, which is no longer in the history"
            )));
            return events;
        }
        self.resend = self.history.iter().filter(|h| h.n >= n).cloned().collect();
        if self.state == State::Verifying {
            if self.resend.is_empty() {
                // the printer executed everything up to the sentinel
                self.state = State::Finished;
                events.push(Event::Finished);
            } else {
                self.state = State::Streaming;
            }
            return events;
        }
        if self.state == State::Syncing && self.resend.is_empty() {
            // the M110 itself was accepted before the error
            self.state = State::Streaming;
        }
        events
    }
}

/// How many sent lines are kept for resend requests.
const HISTORY: usize = 256;

/// Number of lines that carry a command (what [`Streamer::from_source`] expects).
pub fn count_commands(lines: impl Iterator<Item = String>) -> usize {
    lines.filter(|l| clean(l).is_some()).count()
}

/// Sent after the program; finished means the printer acknowledged it (all moves done).
const SENTINEL: &str = "M400";

/// The probe's line number is this far ahead of the sequence, so it can never be valid.
const PROBE_GAP: u32 = 1000;

fn parse_last_line(line: &str) -> Option<u32> {
    let i = line.find("Last Line:")?;
    line[i + "Last Line:".len()..]
        .trim()
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn parse_resend(line: &str) -> Option<u32> {
    let rest = line
        .strip_prefix("Resend:")
        .or_else(|| line.strip_prefix("rs "))?;
    rest.trim().trim_start_matches('N').parse().ok()
}

/// Parse `T:210.0 /215.0 B:60.0 /60.0 …` (also after `ok `).
fn parse_temperatures(line: &str) -> Option<Event> {
    let pair = |key: &str| -> Option<(f64, f64)> {
        let i = line.find(key)?;
        let rest = &line[i + key.len()..];
        let mut it = rest.split_whitespace();
        let current = it.next()?.parse().ok()?;
        let target = it.next()?.strip_prefix('/')?.parse().ok()?;
        Some((current, target))
    };
    let nozzle = pair("T:")?;
    let bed = pair("B:").unwrap_or((0.0, 0.0));
    Some(Event::Temperatures { nozzle, bed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_is_the_xor_of_the_line() {
        // 'N' ^ '1' ^ ' ' ^ 'G' ^ '2' ^ '8' = 18
        assert_eq!(numbered(1, "G28"), "N1 G28*18");
    }

    #[test]
    fn syncs_then_streams_one_line_at_a_time() {
        let mut s = Streamer::new("G28 ; home\n\nG1 X10\n", 1);
        assert_eq!(
            s.poll_transmit().as_deref(),
            Some(numbered(0, "M110 N0").as_str())
        );
        assert_eq!(s.poll_transmit(), None, "window of 1");
        s.on_line("ok");
        assert_eq!(s.state(), State::Streaming);
        assert_eq!(s.poll_transmit().as_deref(), Some("N1 G28*18"));
        let ev = s.on_line("ok");
        assert_eq!(
            ev,
            [Event::Progress {
                acknowledged: 1,
                total: 2
            }]
        );
        s.poll_transmit();
        s.on_line("ok");
        assert_eq!(
            s.poll_transmit().unwrap(),
            numbered(3, "M400"),
            "the end-of-print sentinel"
        );
        s.on_line("ok");
        assert_eq!(s.state(), State::Verifying);
        assert_eq!(
            s.poll_transmit().unwrap(),
            numbered(1004, "M105"),
            "the probe"
        );
        let ev = s.on_line("Error:Line Number is not Last Line Number+1, Last Line: 3");
        assert!(ev.contains(&Event::Finished));
        s.on_line("Resend: 4");
        s.on_line("ok");
        assert_eq!(s.state(), State::Finished);
        assert_eq!(s.poll_transmit(), None);
    }

    #[test]
    fn resend_rewinds_and_skips_the_following_ok() {
        let mut s = Streamer::new("G1 X1\nG1 X2\nG1 X3\n", 3);
        s.poll_transmit();
        s.on_line("ok"); // M110
        let a = s.poll_transmit().unwrap();
        let b = s.poll_transmit().unwrap();
        let _c = s.poll_transmit().unwrap();
        // line 2 arrived corrupted: line 1 was executed
        s.on_line("Error:checksum mismatch, Last Line: 1");
        s.on_line("Resend: 2");
        s.on_line("ok");
        assert_eq!(
            s.in_flight.len(),
            0,
            "the ok after a resend request is not an ack"
        );
        assert_eq!(s.acknowledged(), 1);
        assert_eq!(s.poll_transmit().unwrap(), b, "line 2 again");
        assert!(a.starts_with("N1 "));
    }

    #[test]
    fn a_lost_resend_line_is_covered_by_the_error_line() {
        let mut s = Streamer::new("G1 X1\nG1 X2\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        let first = s.poll_transmit().unwrap();
        s.on_line("Error:checksum mismatch, Last Line: 0");
        // "Resend: 1" lost on the wire
        s.on_line("ok");
        s.on_line("ok"); // a stray ok from line noise
        assert_eq!(s.poll_transmit().unwrap(), first);
    }

    #[test]
    fn timeout_resends_the_oldest_line() {
        let mut s = Streamer::new("G1 X1\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        let first = s.poll_transmit().unwrap();
        s.on_timeout();
        assert_eq!(s.poll_transmit().unwrap(), first);
    }

    #[test]
    fn busy_postpones_the_timeout_once() {
        let mut s = Streamer::new("G28\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        s.poll_transmit();
        s.on_line("echo:busy: processing");
        s.on_timeout();
        assert_eq!(s.poll_transmit(), None, "still waiting, not resending");
    }

    #[test]
    fn reset_banner_fails_the_stream() {
        let mut s = Streamer::new("G1 X1\nG1 X2\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        s.poll_transmit();
        assert_eq!(s.on_line("start"), [Event::PrinterReset]);
        assert_eq!(s.state(), State::Failed);
        assert_eq!(s.poll_transmit(), None);
    }

    #[test]
    fn emergency_stop_jumps_every_queue() {
        let mut s = Streamer::new("G1 X1\nG1 X2\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        s.poll_transmit(); // a line is in flight, the window is full
        s.emergency_stop();
        assert_eq!(s.poll_transmit().as_deref(), Some("M112"));
        assert_eq!(s.poll_transmit(), None);
    }

    #[test]
    fn priority_commands_go_before_the_next_program_line() {
        let mut s = Streamer::new("G1 X1\nG1 X2\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        s.enqueue_priority("M220 S120 ; speed");
        assert_eq!(s.poll_transmit().unwrap(), numbered(1, "M220 S120"));
    }

    #[test]
    fn temperatures_are_parsed_from_ok_lines() {
        let mut s = Streamer::new("", 1);
        let ev = s.on_line("ok T:214.8 /215.0 B:60.1 /60.0 T0:214.8 /215.0 @:45 B@:12");
        assert_eq!(
            ev[0],
            Event::Temperatures {
                nozzle: (214.8, 215.0),
                bed: (60.1, 60.0)
            }
        );
    }

    #[test]
    fn runout_action_pauses() {
        let mut s = Streamer::new("G1 X1\n", 1);
        s.poll_transmit();
        s.on_line("ok");
        assert_eq!(s.on_line("//action:pause"), [Event::ActionPause]);
        assert_eq!(s.state(), State::Paused);
    }
}

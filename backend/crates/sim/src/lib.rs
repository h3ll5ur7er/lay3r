//! `lay3r-sim` — printer simulators.
//!
//! [`VirtualMarlin`] models the host-facing behaviour of Marlin 1.x/2.x and Prusa firmware:
//! line numbers and checksums, `Resend:` after errors, `busy: processing` during long commands,
//! temperature reports, `M115` identity and the start banner after a reset. It is *sans-IO*:
//! feed it bytes with [`VirtualMarlin::receive`] and collect its replies. A pseudo-terminal
//! wrapper for end-to-end tests and the simulated fleet of M1 build on top of it.
//!
//! The checksum and line-number rules are implemented independently of PrinterAccess on
//! purpose: the simulator is the oracle that the host implementation is tested against.

/// Which firmware to imitate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Firmware {
    /// Original Prusa i3 MK3S+ stock firmware.
    Prusa,
    /// Creality Ender 5 Pro stock firmware (Marlin 2.0.x based, no EMERGENCY_PARSER).
    Creality,
}

#[derive(Debug, Clone)]
pub struct VirtualMarlin {
    firmware: Firmware,
    last_n: i64,
    /// Commands executed, in order (without line numbers and checksums).
    executed: Vec<String>,
    pending: Vec<u8>,
    /// Remaining "busy" replies for the command being executed.
    busy_ticks: u32,
    pub nozzle: Temp,
    pub bed: Temp,
    pub position: [f64; 4],
    relative_e: bool,
    halted: bool,
    /// Replies queued but not yet read by the host.
    outbox: Vec<String>,
    /// Lines received while a long command runs; they wait in the firmware's command buffer.
    waiting: std::collections::VecDeque<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Temp {
    pub current: f64,
    pub target: f64,
}

impl VirtualMarlin {
    #[must_use]
    pub fn new(firmware: Firmware) -> Self {
        let mut m = Self {
            firmware,
            last_n: 0,
            executed: Vec::new(),
            pending: Vec::new(),
            busy_ticks: 0,
            nozzle: Temp {
                current: 22.0,
                target: 0.0,
            },
            bed: Temp {
                current: 22.0,
                target: 0.0,
            },
            position: [0.0; 4],
            relative_e: false,
            halted: false,
            outbox: Vec::new(),
            waiting: std::collections::VecDeque::new(),
        };
        m.banner();
        m
    }

    fn banner(&mut self) {
        self.outbox.push("start".into());
        let v = match self.firmware {
            Firmware::Prusa => "echo: 3.14.1-8237",
            Firmware::Creality => "echo:Marlin 2.0.8.2",
        };
        self.outbox.push(v.into());
    }

    /// Simulate a board reset (DTR toggle, brown-out): state is lost and the banner is printed.
    pub fn reset(&mut self) {
        *self = Self::new(self.firmware);
    }

    /// Feed bytes from the host. Complete lines are processed immediately.
    pub fn receive(&mut self, bytes: &[u8]) {
        for &b in bytes {
            if b == b'\n' || b == b'\r' {
                if !self.pending.is_empty() {
                    let line = String::from_utf8_lossy(&self.pending).into_owned();
                    self.pending.clear();
                    if self.busy_ticks > 0 && !line.contains("M112") {
                        self.waiting.push_back(line); // processed when the long command is done
                    } else {
                        self.line(&line);
                    }
                }
            } else {
                self.pending.push(b);
            }
        }
    }

    /// Take all replies produced so far.
    pub fn take_replies(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbox)
    }

    /// Advance simulated time: heaters move towards their targets; long commands finish.
    pub fn tick(&mut self, seconds: f64) {
        for t in [&mut self.nozzle, &mut self.bed] {
            let rate = 2.0 * seconds; // °C per second
            if (t.current - t.target).abs() <= rate {
                t.current = t.target.max(22.0);
            } else if t.current < t.target {
                t.current += rate;
            } else {
                t.current -= rate.min(t.current - 22.0);
            }
        }
        if self.busy_ticks > 0 {
            self.busy_ticks -= 1;
            if self.busy_ticks == 0 {
                self.outbox.push("ok".into());
                while self.busy_ticks == 0 {
                    let Some(next) = self.waiting.pop_front() else {
                        break;
                    };
                    self.line(&next);
                }
            } else {
                self.outbox.push("echo:busy: processing".into());
            }
        }
    }

    #[must_use]
    pub fn executed(&self) -> &[String] {
        &self.executed
    }

    #[must_use]
    pub fn is_halted(&self) -> bool {
        self.halted
    }

    /// Whether the firmware is still executing a long command (no `ok` yet).
    #[must_use]
    pub fn is_busy(&self) -> bool {
        self.busy_ticks > 0
    }

    fn line(&mut self, raw: &str) {
        if self.halted {
            return; // M112: the firmware is dead until reset
        }
        let raw = raw.trim();
        // M112 is handled at once by firmware with EMERGENCY_PARSER (Prusa has an equivalent)
        if raw.contains("M112") && self.firmware == Firmware::Prusa {
            self.kill();
            return;
        }
        let (body, checksum) = match raw.rsplit_once('*') {
            Some((b, c)) => (b, Some(c)),
            None => (raw, None),
        };
        let mut cmd = body;
        if let Some(rest) = body.strip_prefix('N') {
            let (num, tail) = rest.split_once(' ').unwrap_or((rest, ""));
            let Ok(n) = num.parse::<i64>() else {
                self.request_resend("Error:Line Number is not Last Line Number+1");
                return;
            };
            let expected = checksum.and_then(|c| c.trim().parse::<u8>().ok());
            if expected != Some(xor(body)) {
                self.request_resend("Error:checksum mismatch");
                return;
            }
            let tail = tail.trim();
            if tail.starts_with("M110") {
                self.last_n = n;
                self.outbox.push("ok".into());
                return;
            }
            if n != self.last_n + 1 {
                self.request_resend("Error:Line Number is not Last Line Number+1");
                return;
            }
            self.last_n = n;
            cmd = tail;
        } else if checksum.is_some() {
            // a checksum without a line number is invalid
            self.request_resend("Error:No Line Number with checksum");
            return;
        }
        self.execute(cmd.trim());
    }

    fn request_resend(&mut self, why: &str) {
        self.outbox
            .push(format!("{why}, Last Line: {}", self.last_n));
        self.outbox.push(format!("Resend: {}", self.last_n + 1));
        self.outbox.push("ok".into());
    }

    fn kill(&mut self) {
        self.halted = true;
        self.nozzle.target = 0.0;
        self.bed.target = 0.0;
        self.outbox
            .push("Error:Printer halted. kill() called!".into());
    }

    fn execute(&mut self, cmd: &str) {
        let mut chars = cmd.chars();
        let valid = matches!(
            chars.next().map(|c| c.to_ascii_uppercase()),
            Some('G' | 'M' | 'T')
        ) && chars.next().is_some_and(|c| c.is_ascii_digit());
        if !valid {
            // what Marlin does with line noise such as a stray "79": complain, but still say ok
            if !cmd.is_empty() {
                self.outbox.push(format!("echo:Unknown command: \"{cmd}\""));
            }
            self.outbox.push("ok".into());
            return;
        }
        self.executed.push(cmd.to_string());
        let mut words = cmd.split_whitespace();
        let code = words.next().unwrap_or("").to_ascii_uppercase();
        let arg = |l: char| {
            cmd.split_whitespace()
                .skip(1)
                .find_map(|w| w.strip_prefix(l).and_then(|v| v.parse::<f64>().ok()))
        };
        match code.as_str() {
            "M112" => self.kill(),
            "M115" => {
                let fw = match self.firmware {
                    Firmware::Prusa => {
                        "FIRMWARE_NAME:Prusa-Firmware 3.14.1 based on Marlin FIRMWARE_URL:https://github.com/prusa3d/Prusa-Firmware PROTOCOL_VERSION:1.0 MACHINE_TYPE:Prusa i3 MK3S EXTRUDER_COUNT:1"
                    }
                    Firmware::Creality => {
                        "FIRMWARE_NAME:Marlin 2.0.8.2 (Jul 6 2022) SOURCE_CODE_URL:github.com/MarlinFirmware/Marlin PROTOCOL_VERSION:1.0 MACHINE_TYPE:Ender-5 Pro EXTRUDER_COUNT:1"
                    }
                };
                self.outbox.push(fw.into());
                self.outbox.push("ok".into());
            }
            "M105" => self
                .outbox
                .push(format!("ok {}", self.temperature_report())),
            "M104" | "M109" => {
                self.nozzle.target = arg('S').unwrap_or(0.0);
                self.finish(code == "M109", 3);
            }
            "M140" | "M190" => {
                self.bed.target = arg('S').unwrap_or(0.0);
                self.finish(code == "M190", 3);
            }
            "M83" => {
                self.relative_e = true;
                self.outbox.push("ok".into());
            }
            "M82" => {
                self.relative_e = false;
                self.outbox.push("ok".into());
            }
            "G28" | "G29" | "G80" => self.finish(true, 2),
            "G0" | "G1" => {
                for (i, l) in ['X', 'Y', 'Z'].into_iter().enumerate() {
                    if let Some(v) = arg(l) {
                        self.position[i] = v;
                    }
                }
                if let Some(e) = arg('E') {
                    self.position[3] = if self.relative_e {
                        self.position[3] + e
                    } else {
                        e
                    };
                }
                self.outbox.push("ok".into());
            }
            _ => self.outbox.push("ok".into()),
        }
    }

    /// Acknowledge now, or after `ticks` calls to [`VirtualMarlin::tick`] with busy messages.
    fn finish(&mut self, long: bool, ticks: u32) {
        if long {
            self.busy_ticks = ticks;
        } else {
            self.outbox.push("ok".into());
        }
    }

    fn temperature_report(&self) -> String {
        format!(
            "T:{:.1} /{:.1} B:{:.1} /{:.1} T0:{:.1} /{:.1} @:0 B@:0",
            self.nozzle.current,
            self.nozzle.target,
            self.bed.current,
            self.bed.target,
            self.nozzle.current,
            self.nozzle.target
        )
    }
}

/// Marlin's checksum: XOR of all bytes before `*`.
fn xor(s: &str) -> u8 {
    s.bytes().fold(0, |a, b| a ^ b)
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn send(m: &mut VirtualMarlin, line: &str) -> Vec<String> {
        m.take_replies();
        m.receive(format!("{line}\n").as_bytes());
        m.take_replies()
    }

    fn numbered(n: u32, cmd: &str) -> String {
        let body = format!("N{n} {cmd}");
        format!("{body}*{}", xor(&body))
    }

    #[test]
    fn boots_with_a_banner() {
        let mut m = VirtualMarlin::new(Firmware::Prusa);
        assert_eq!(m.take_replies()[0], "start");
    }

    #[test]
    fn accepts_numbered_lines_in_order() {
        let mut m = VirtualMarlin::new(Firmware::Creality);
        assert_eq!(send(&mut m, &numbered(0, "M110 N0")), ["ok"]);
        assert_eq!(send(&mut m, &numbered(1, "G1 X10")), ["ok"]);
        assert_eq!(m.position[0], 10.0);
        assert_eq!(m.executed(), ["G1 X10"]);
    }

    #[test]
    fn bad_checksum_asks_for_a_resend() {
        let mut m = VirtualMarlin::new(Firmware::Creality);
        let mut line = numbered(1, "G1 X10");
        line.replace_range(3..4, "Y"); // corrupt a byte in transit
        let r = send(&mut m, &line);
        assert_eq!(
            r,
            ["Error:checksum mismatch, Last Line: 0", "Resend: 1", "ok"]
        );
        assert!(m.executed().is_empty());
    }

    #[test]
    fn duplicate_line_is_not_executed_twice() {
        let mut m = VirtualMarlin::new(Firmware::Creality);
        send(&mut m, &numbered(1, "G1 X10"));
        let r = send(&mut m, &numbered(1, "G1 X10"));
        assert_eq!(r[1], "Resend: 2");
        assert_eq!(m.executed().len(), 1);
    }

    #[test]
    fn heating_and_waiting_reports_busy_then_ok() {
        let mut m = VirtualMarlin::new(Firmware::Prusa);
        assert!(send(&mut m, &numbered(1, "M109 S215")).is_empty());
        m.tick(1.0);
        m.tick(1.0);
        m.tick(1.0);
        assert_eq!(
            m.take_replies(),
            ["echo:busy: processing", "echo:busy: processing", "ok"]
        );
    }

    #[test]
    fn noise_that_is_not_a_command_is_answered_but_not_executed() {
        let mut m = VirtualMarlin::new(Firmware::Creality);
        assert_eq!(send(&mut m, "79"), ["echo:Unknown command: \"79\"", "ok"]);
        assert!(m.executed().is_empty());
    }

    #[test]
    fn m112_halts_immediately_on_prusa() {
        let mut m = VirtualMarlin::new(Firmware::Prusa);
        let r = send(&mut m, "M112");
        assert!(r[0].contains("halted"));
        assert!(m.is_halted());
        assert!(send(&mut m, &numbered(1, "G1 X10")).is_empty());
    }
}

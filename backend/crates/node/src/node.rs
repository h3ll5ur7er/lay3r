//! The node itself: printers, reservations, the artifact cache and the two-lane inbox.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write as _};
use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine as _;
use lay3r_printer_access::envelope::Envelope;
use lay3r_printer_access::marlin::{Event, State, Streamer};
use sha2::{Digest, Sha256};

use crate::journal::Journal;
use crate::protocol::{Hash, NodeEvent, Request, Response, VERSION};

/// A line-based connection to a printer (a serial port, or a simulator in tests and M1).
pub trait LinePort: Send {
    fn send(&mut self, line: &str);
    fn receive(&mut self) -> Vec<String>;
    /// Advance simulated time (no-op for real ports).
    fn advance(&mut self, _seconds: f64) {}
}

/// A simulated Marlin printer behind a [`LinePort`].
pub struct SimPort(pub lay3r_sim::VirtualMarlin);

impl LinePort for SimPort {
    fn send(&mut self, line: &str) {
        self.0.receive(format!("{line}\n").as_bytes());
    }
    fn receive(&mut self) -> Vec<String> {
        self.0.take_replies()
    }
    fn advance(&mut self, seconds: f64) {
        self.0.tick(seconds);
    }
}

/// Silent steps before the streamer is told about a timeout.
const TIMEOUT_STEPS: u32 = 20;
/// Steps between temperature polls.
const POLL_STEPS: u32 = 50;

struct Session {
    port: Box<dyn LinePort>,
    streamer: Streamer,
    envelope: Envelope,
    /// (job, token) reserved by Deliver.
    reservation: Option<(String, String, Hash)>,
    /// The running job, once started.
    job: Option<String>,
    silent: u32,
    since_poll: u32,
}

/// An artifact being received or ready: in memory (tests) or in the node's cache directory.
struct Artifact {
    size: u64,
    received: u64,
    hasher: Sha256,
    complete: bool,
    store: Store,
}

enum Store {
    Memory(Arc<Vec<u8>>),
    File(PathBuf),
}

impl Artifact {
    fn append(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        match &mut self.store {
            Store::Memory(data) => Arc::make_mut(data).extend_from_slice(bytes),
            Store::File(path) => std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?
                .write_all(bytes)?,
        }
        self.hasher.update(bytes);
        self.received += bytes.len() as u64;
        Ok(())
    }

    fn reset(&mut self) {
        self.received = 0;
        self.hasher = Sha256::new();
        match &mut self.store {
            Store::Memory(data) => *data = Arc::new(Vec::new()),
            Store::File(path) => {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Raw lines, pulled lazily (the file is never loaded as a whole).
    fn lines(&self) -> std::io::Result<lay3r_printer_access::marlin::Source> {
        Ok(match &self.store {
            Store::Memory(data) => Box::new(ByteLines {
                data: data.clone(),
                pos: 0,
            }),
            Store::File(path) => Box::new(
                std::io::BufReader::new(std::fs::File::open(path)?)
                    .lines()
                    .map_while(Result::ok),
            ),
        })
    }
}

struct ByteLines {
    data: Arc<Vec<u8>>,
    pos: usize,
}

impl Iterator for ByteLines {
    type Item = String;
    fn next(&mut self) -> Option<String> {
        if self.pos >= self.data.len() {
            return None;
        }
        let rest = &self.data[self.pos..];
        let end = rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len());
        self.pos += end + 1;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    }
}

pub struct Node {
    id: String,
    printers: HashMap<String, Session>,
    artifacts: HashMap<Hash, Artifact>,
    journal: Journal,
    priority: VecDeque<Request>,
    normal: VecDeque<Request>,
    /// Journal entries not yet handed to the transport (broadcast to subscribers).
    fresh: Vec<crate::protocol::JournalEntry>,
    /// Largest artifact accepted (bytes).
    max_artifact: u64,
    /// Where artifacts are cached (None: in memory, for tests).
    cache_dir: Option<PathBuf>,
}

impl Node {
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            printers: HashMap::new(),
            artifacts: HashMap::new(),
            journal: Journal::new(50_000),
            priority: VecDeque::new(),
            normal: VecDeque::new(),
            fresh: Vec::new(),
            max_artifact: 512 * 1024 * 1024,
            cache_dir: None,
        }
    }

    /// Keep artifacts on disk in `dir` (the node's artifact cache, ADR-011).
    #[must_use]
    pub fn with_cache_dir(mut self, dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        self.cache_dir = Some(dir);
        self
    }

    pub fn add_printer(&mut self, name: &str, port: Box<dyn LinePort>, envelope: Envelope) {
        let session = Session {
            port,
            streamer: Streamer::new("", 1),
            envelope,
            reservation: None,
            job: None,
            silent: 0,
            since_poll: POLL_STEPS,
        };
        self.printers.insert(name.to_string(), session);
    }

    #[must_use]
    pub fn journal(&self) -> &Journal {
        &self.journal
    }

    fn record(&mut self, printer: &str, event: NodeEvent) -> crate::protocol::JournalEntry {
        let e = self.journal.append(printer, event);
        self.fresh.push(e.clone());
        e
    }

    /// The answer to a client's `Hello`.
    #[must_use]
    pub fn hello(&self, version: u16) -> Response {
        if version == VERSION {
            Response::Welcome {
                version: VERSION,
                node: self.id.clone(),
                journal_head: self.journal.head(),
            }
        } else {
            Response::Incompatible {
                node_version: VERSION,
            }
        }
    }

    /// Queue a request. Priority requests overtake everything that is queued.
    pub fn submit(&mut self, req: Request) {
        if req.is_priority() {
            self.priority.push_back(req);
        } else {
            self.normal.push_back(req);
        }
    }

    /// Handle queued requests: all priority ones, then up to `budget` normal ones.
    pub fn process(&mut self, budget: usize) -> Vec<Response> {
        let mut out = Vec::new();
        while let Some(req) = self.priority.pop_front() {
            out.extend(self.handle(req));
        }
        for _ in 0..budget {
            let Some(req) = self.normal.pop_front() else {
                break;
            };
            out.extend(self.handle(req));
            if !self.priority.is_empty() {
                break; // something urgent arrived: go back to the priority lane first
            }
        }
        out
    }

    fn handle(&mut self, req: Request) -> Vec<Response> {
        match req {
            Request::Hello { version } => vec![self.hello(version)],
            Request::Subscribe { since } => match self.journal.since(since) {
                Ok(entries) => entries.into_iter().map(Response::Entry).collect(),
                Err(gap) => vec![Response::JournalGap {
                    since,
                    oldest: gap.oldest,
                }],
            },
            Request::Chunk {
                artifact,
                size,
                offset,
                data,
            } => vec![self.chunk(artifact, size, offset, &data)],
            Request::Deliver {
                request,
                printer,
                job,
                artifact,
                token,
            } => {
                vec![self.deliver(request, &printer, job, artifact, token)]
            }
            Request::Start {
                request,
                printer,
                job,
                token,
            } => self.start(request, &printer, &job, &token),
            Request::Pause {
                request,
                printer,
                job,
            } => self.control(request, &printer, &job, &Control::Pause),
            Request::Resume {
                request,
                printer,
                job,
            } => self.control(request, &printer, &job, &Control::Resume),
            Request::Abort {
                request,
                printer,
                job,
            } => self.control(request, &printer, &job, &Control::Abort),
            Request::EmergencyStop { request, printer } => match self.printers.get_mut(&printer) {
                Some(s) => {
                    s.streamer.emergency_stop();
                    // send it now, not on the next step
                    while let Some(line) = s.streamer.poll_transmit() {
                        s.port.send(&line);
                        if line == "M112" {
                            break;
                        }
                    }
                    if let Some(job) = s.job.take() {
                        self.record(
                            &printer,
                            NodeEvent::Failed {
                                job,
                                reason: "emergency stop".into(),
                            },
                        );
                    }
                    vec![Response::Accepted { request }]
                }
                None => vec![refused(request, "unknown printer")],
            },
            Request::Execute {
                request,
                printer,
                command,
            } => {
                let Some(s) = self.printers.get_mut(&printer) else {
                    return vec![refused(request, "unknown printer")];
                };
                if let Err(e) = s.envelope.check(&command) {
                    return vec![refused(request, &e.to_string())];
                }
                if s.job.is_some() && is_motion(&command) {
                    return vec![refused(request, "no manual moves while printing")];
                }
                s.streamer.enqueue_priority(&command);
                self.record(&printer, NodeEvent::CommandSent { request, command });
                vec![Response::Accepted { request }]
            }
        }
    }

    fn chunk(&mut self, hash: Hash, size: u64, offset: u64, data: &str) -> Response {
        let status = |a: &Artifact, hash: Hash| Response::ArtifactStatus {
            artifact: hash,
            received: a.received,
            complete: a.complete,
        };
        let valid_name = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        if size > self.max_artifact || !valid_name {
            return Response::ArtifactStatus {
                artifact: hash,
                received: 0,
                complete: false,
            };
        }
        let cache = self.cache_dir.clone();
        let a = self.artifacts.entry(hash.clone()).or_insert_with(|| {
            // the file name is the hash, never a name from the app (path traversal, STRIDE H-06)
            let store = match &cache {
                Some(dir) => Store::File(dir.join(format!("{hash}.gcode"))),
                None => Store::Memory(Arc::new(Vec::new())),
            };
            let mut a = Artifact {
                size,
                received: 0,
                hasher: Sha256::new(),
                complete: false,
                store,
            };
            a.reset();
            a
        });
        if a.complete {
            return status(a, hash);
        }
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else {
            return status(a, hash);
        };
        // accept only the next expected piece: idempotent and order-safe on retries
        if offset == a.received
            && a.received + bytes.len() as u64 <= a.size
            && a.append(&bytes).is_err()
        {
            a.reset();
        }
        if a.received == a.size {
            let digest = hex(&std::mem::take(&mut a.hasher).finalize());
            if digest == hash {
                a.complete = true;
            } else {
                a.reset(); // corrupted: start over
            }
        }
        status(a, hash)
    }

    fn deliver(
        &mut self,
        request: u64,
        printer: &str,
        job: String,
        artifact: Hash,
        token: String,
    ) -> Response {
        if !self.artifacts.get(&artifact).is_some_and(|a| a.complete) {
            return refused(request, "artifact not (completely) uploaded");
        }
        let Some(s) = self.printers.get_mut(printer) else {
            return refused(request, "unknown printer");
        };
        match (&s.reservation, &s.job) {
            (_, Some(running)) if running != &job => {
                refused(request, "printer is busy with another job")
            }
            (Some((j, t, _)), _) if j == &job && t == &token => Response::Accepted { request }, // repeated
            _ => {
                s.reservation = Some((job, token, artifact));
                Response::Accepted { request }
            }
        }
    }

    fn start(&mut self, request: u64, printer: &str, job: &str, token: &str) -> Vec<Response> {
        let Some(s) = self.printers.get_mut(printer) else {
            return vec![refused(request, "unknown printer")];
        };
        if s.job.as_deref() == Some(job) {
            return vec![Response::Accepted { request }]; // idempotent: already running
        }
        let Some((j, t, hash)) = s.reservation.clone() else {
            return vec![refused(request, "no reservation")];
        };
        if j != job || t != token {
            return vec![refused(request, "reservation token does not match")];
        }
        let Some(artifact) = self.artifacts.get(&hash) else {
            return vec![refused(request, "artifact is gone from the cache")];
        };
        // last gate: every line of the program against the envelope, streamed (no copy in memory)
        let mut commands = 0usize;
        let Ok(lines) = artifact.lines() else {
            return vec![refused(request, "cannot read the artifact")];
        };
        for (n, line) in lines.enumerate() {
            if let Err(e) = s.envelope.check(&line) {
                return vec![refused(request, &format!("line {}: {e}", n + 1))];
            }
            if lay3r_printer_access::marlin::clean(&line).is_some() {
                commands += 1;
            }
        }
        let Ok(source) = artifact.lines() else {
            return vec![refused(request, "cannot read the artifact")];
        };
        s.streamer = Streamer::from_source(source, commands, 1);
        s.job = Some(job.to_string());
        s.silent = 0;
        self.record(
            printer,
            NodeEvent::Started {
                job: job.to_string(),
            },
        );
        vec![Response::Accepted { request }]
    }

    fn control(&mut self, request: u64, printer: &str, job: &str, what: &Control) -> Vec<Response> {
        let Some(s) = self.printers.get_mut(printer) else {
            return vec![refused(request, "unknown printer")];
        };
        if s.job.as_deref() != Some(job) {
            return vec![refused(request, "that job is not running on this printer")];
        }
        let event = match what {
            Control::Pause => {
                s.streamer.pause();
                NodeEvent::Paused {
                    job: job.to_string(),
                }
            }
            Control::Resume => {
                s.streamer.resume();
                NodeEvent::Resumed {
                    job: job.to_string(),
                }
            }
            Control::Abort => {
                // stop streaming, then make the printer safe
                s.streamer = Streamer::new("", 1);
                for cmd in [
                    "M104 S0",
                    "M140 S0",
                    "M107",
                    "G91",
                    "G1 Z10 F600",
                    "G90",
                    "M84",
                ] {
                    s.streamer.enqueue_priority(cmd);
                }
                s.job = None;
                s.reservation = None;
                NodeEvent::Failed {
                    job: job.to_string(),
                    reason: "aborted".into(),
                }
            }
        };
        self.record(printer, event);
        vec![Response::Accepted { request }]
    }

    /// One step of every printer session: write what the protocol allows, read replies, poll
    /// temperatures, detect silence. Returns every journal entry recorded since the last step
    /// (including those from handled requests), for the transport to broadcast.
    pub fn step(&mut self, seconds: f64) -> Vec<Response> {
        let mut names: Vec<String> = self.printers.keys().cloned().collect();
        names.sort();
        for name in names {
            let Some(s) = self.printers.get_mut(&name) else {
                continue;
            };
            s.port.advance(seconds);
            s.since_poll += 1;
            if s.since_poll >= POLL_STEPS && s.streamer.state() != State::Failed {
                s.since_poll = 0;
                s.streamer.enqueue_priority("M105");
            }
            while let Some(line) = s.streamer.poll_transmit() {
                s.port.send(&line);
            }
            let replies = s.port.receive();
            if replies.is_empty() {
                s.silent += 1;
                if s.silent >= TIMEOUT_STEPS {
                    s.silent = 0;
                    s.streamer.on_timeout();
                }
            } else {
                s.silent = 0;
            }
            let mut facts = Vec::new();
            for r in replies {
                for e in s.streamer.on_line(&r) {
                    facts.push(e);
                }
            }
            let mut events = Vec::new();
            for e in facts {
                if let Some(ev) = fact(&e, s) {
                    if matches!(ev, NodeEvent::Finished { .. } | NodeEvent::Failed { .. }) {
                        s.job = None;
                        s.reservation = None;
                        s.streamer = Streamer::new("", 1);
                    }
                    events.push(ev);
                }
            }
            for ev in events {
                self.record(&name, ev);
            }
        }
        std::mem::take(&mut self.fresh)
            .into_iter()
            .map(Response::Entry)
            .collect()
    }
}

enum Control {
    Pause,
    Resume,
    Abort,
}

fn fact(e: &Event, s: &Session) -> Option<NodeEvent> {
    let job = s.job.clone();
    Some(match (e, job) {
        (Event::Temperatures { nozzle, bed }, _) => NodeEvent::Telemetry {
            nozzle: *nozzle,
            bed: *bed,
        },
        (
            Event::Progress {
                acknowledged,
                total,
            },
            Some(job),
        ) => {
            // one fact per percent is plenty for the twin
            let step = (*total / 100).max(1);
            if acknowledged % step != 0 && acknowledged != total {
                return None;
            }
            NodeEvent::Progress {
                job,
                done: *acknowledged,
                total: *total,
            }
        }
        (Event::Finished, Some(job)) => NodeEvent::Finished { job },
        (Event::PrinterReset, Some(job)) => NodeEvent::Failed {
            job,
            reason: "the printer reset".into(),
        },
        (Event::PrinterReset, None) => NodeEvent::PrinterReset,
        (Event::Halted(reason), _) => NodeEvent::Halted {
            reason: reason.clone(),
        },
        (Event::ActionPause, Some(job)) => NodeEvent::Paused { job },
        _ => return None,
    })
}

fn is_motion(command: &str) -> bool {
    let c = command.trim_start().to_ascii_uppercase();
    ["G0", "G1", "G2", "G3", "G28", "G29"]
        .iter()
        .any(|g| c == *g || c.starts_with(&format!("{g} ")))
}

fn refused(request: u64, reason: &str) -> Response {
    Response::Refused {
        request,
        reason: reason.to_string(),
    }
}

#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// The hash a node expects for an artifact.
#[must_use]
pub fn artifact_hash(data: &[u8]) -> Hash {
    hex(&Sha256::digest(data))
}

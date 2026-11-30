//! The node's network side: accepts paired apps over mutual TLS, pairs new ones with a one-time
//! code, forwards requests to the [`Node`] and broadcasts journal entries to subscribers.
//!
//! Apps use two connections: a **control** connection (commands, subscriptions) and a **bulk**
//! connection (artifact chunks). An emergency stop therefore never waits behind upload bytes in
//! the same TCP stream (head-of-line blocking) — the priority lane needs its own connection.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lay3r_node::Node;
use lay3r_node::protocol::{Request, Response};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc};
use tokio_rustls::TlsAcceptor;

use crate::frame::{read_frame, write_frame};
use crate::pairing::{PairMessage, Pairing};
use crate::tls::{Identity, fingerprint, server_config};

pub struct NodeServer {
    pub node: Arc<Mutex<Node>>,
    identity: Identity,
    paired: Mutex<HashSet<String>>,
    pairing_code: Mutex<Option<String>>,
    entries: broadcast::Sender<Response>,
    state_dir: Option<PathBuf>,
}

impl NodeServer {
    #[must_use]
    pub fn new(node: Node, identity: Identity, state_dir: Option<PathBuf>) -> Arc<Self> {
        let paired = state_dir
            .as_ref()
            .and_then(|d| std::fs::read_to_string(d.join("paired.txt")).ok())
            .map(|s| {
                s.lines()
                    .map(str::to_string)
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let (entries, _) = broadcast::channel(4096);
        Arc::new(Self {
            node: Arc::new(Mutex::new(node)),
            identity,
            paired: Mutex::new(paired),
            pairing_code: Mutex::new(None),
            entries,
            state_dir,
        })
    }

    /// Allow one app to pair with `code` (single use).
    pub fn open_pairing(&self, code: &str) {
        if let Ok(mut c) = self.pairing_code.lock() {
            *c = Some(code.to_string());
        }
    }

    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.identity.fingerprint()
    }

    fn is_paired(&self, fp: &str) -> bool {
        self.paired.lock().is_ok_and(|p| p.contains(fp))
    }

    fn add_paired(&self, fp: &str) {
        if let Ok(mut p) = self.paired.lock() {
            p.insert(fp.to_string());
            if let Some(d) = &self.state_dir {
                let mut all: Vec<&String> = p.iter().collect();
                all.sort();
                let mut text = all
                    .iter()
                    .map(|f| f.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                text.push('\n');
                let _ = std::fs::write(d.join("paired.txt"), text);
            }
        }
    }

    /// Accept connections forever.
    pub async fn serve(self: Arc<Self>, listener: TcpListener) -> std::io::Result<()> {
        let acceptor =
            TlsAcceptor::from(server_config(&self.identity).map_err(std::io::Error::other)?);
        loop {
            let (tcp, _) = listener.accept().await?;
            let me = self.clone();
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                if let Ok(tls) = acceptor.accept(tcp).await {
                    let peer = tls
                        .get_ref()
                        .1
                        .peer_certificates()
                        .and_then(|c| c.first())
                        .map(fingerprint);
                    if let Some(fp) = peer {
                        let _ = me.connection(tls, fp).await;
                    }
                }
            });
        }
    }

    /// Step the printer sessions every `period`, advancing simulated time by `sim_seconds`.
    pub async fn run_sessions(self: Arc<Self>, period: Duration, sim_seconds: f64) {
        let mut tick = tokio::time::interval(period);
        loop {
            tick.tick().await;
            let fresh = match self.node.lock() {
                Ok(mut n) => n.step(sim_seconds),
                Err(_) => return,
            };
            for e in fresh {
                let _ = self.entries.send(e);
            }
        }
    }

    async fn connection<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
        self: Arc<Self>,
        stream: S,
        peer_fp: String,
    ) -> std::io::Result<()> {
        let (mut reader, writer) = tokio::io::split(stream);
        if !self.is_paired(&peer_fp) {
            return self.pair(reader, writer, &peer_fp).await;
        }
        let (tx, mut rx) = mpsc::channel::<Response>(1024);
        let mut writer = writer;
        let writer_task = tokio::spawn(async move {
            while let Some(r) = rx.recv().await {
                if write_frame(&mut writer, &r).await.is_err() {
                    break;
                }
            }
        });
        let mut decoder = lay3r_node::protocol::Decoder::default();
        while let Some(req) = read_frame::<_, Request>(&mut reader, &mut decoder).await? {
            if let Request::Subscribe { since } = req {
                self.subscribe(since, tx.clone());
                continue;
            }
            let responses = match self.node.lock() {
                Ok(mut n) => {
                    n.submit(req);
                    n.process(usize::MAX)
                }
                Err(_) => break,
            };
            for r in responses {
                if tx.send(r).await.is_err() {
                    break;
                }
            }
        }
        drop(tx);
        let _ = writer_task.await;
        Ok(())
    }

    /// Backlog from the journal, then live entries, without gaps or duplicates.
    fn subscribe(&self, since: u64, tx: mpsc::Sender<Response>) {
        let mut live = self.entries.subscribe(); // before reading the backlog: nothing slips through
        let backlog = match self.node.lock() {
            Ok(mut n) => {
                n.submit(Request::Subscribe { since });
                n.process(1)
            }
            Err(_) => return,
        };
        tokio::spawn(async move {
            let mut last = since;
            for r in backlog {
                if let Response::Entry(e) = &r {
                    last = last.max(e.seq);
                }
                if tx.send(r).await.is_err() {
                    return;
                }
            }
            loop {
                match live.recv().await {
                    Ok(Response::Entry(e)) if e.seq > last => {
                        last = e.seq;
                        if tx.send(Response::Entry(e)).await.is_err() {
                            return;
                        }
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        // too slow: tell the app to resubscribe from where it is
                        let _ = tx
                            .send(Response::JournalGap {
                                since: last,
                                oldest: last + 1,
                            })
                            .await;
                        return;
                    }
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        });
    }

    async fn pair<R, W>(&self, mut reader: R, mut writer: W, app_fp: &str) -> std::io::Result<()>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let code = self.pairing_code.lock().ok().and_then(|mut c| c.take()); // single use
        let Some(code) = code else {
            return write_frame(
                &mut writer,
                &PairMessage::Rejected {
                    reason: "not paired, and pairing is not open".into(),
                },
            )
            .await;
        };
        let node_fp = self.fingerprint();
        let mut decoder = lay3r_node::protocol::Decoder::default();
        let (mut pairing, ours) = Pairing::start(&code);
        let Some(theirs) = read_frame::<_, PairMessage>(&mut reader, &mut decoder).await? else {
            return Ok(());
        };
        write_frame(&mut writer, &ours).await?;
        if pairing.receive(&theirs).is_err() {
            return write_frame(
                &mut writer,
                &PairMessage::Rejected {
                    reason: "pairing failed".into(),
                },
            )
            .await;
        }
        let Some(app_confirm) = read_frame::<_, PairMessage>(&mut reader, &mut decoder).await?
        else {
            return Ok(());
        };
        if let Err(reason) = pairing.verify(&app_confirm, "app", &node_fp, app_fp) {
            return write_frame(&mut writer, &PairMessage::Rejected { reason }).await;
        }
        let confirm = pairing
            .confirm("node", &node_fp, app_fp)
            .map_err(std::io::Error::other)?;
        write_frame(&mut writer, &confirm).await?;
        self.add_paired(app_fp);
        write_frame(&mut writer, &PairMessage::Paired).await
    }
}

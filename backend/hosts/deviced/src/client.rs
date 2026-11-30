//! The app's side of the link (used by PrinterAccess in the app, and by tests).

use std::sync::Arc;

use lay3r_node::protocol::{Decoder, Request, Response};
use rustls::pki_types::ServerName;
use tokio::io::{ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

use crate::frame::{read_frame, write_frame};
use crate::pairing::{PairMessage, Pairing};
use crate::tls::{Identity, client_config, fingerprint};

type Stream = TlsStream<TcpStream>;

async fn tls(addr: &str, id: &Identity, pin: Option<String>) -> std::io::Result<Stream> {
    let connector = TlsConnector::from(client_config(id, pin).map_err(std::io::Error::other)?);
    let tcp = TcpStream::connect(addr).await?;
    let name = ServerName::try_from("lay3r-node").map_err(std::io::Error::other)?;
    connector.connect(name, tcp).await
}

/// Pair with a node using the code it shows. Returns the node's fingerprint to pin.
pub async fn pair(addr: &str, id: &Identity, code: &str) -> std::io::Result<String> {
    let stream = tls(addr, id, None).await?;
    let node_fp = stream
        .get_ref()
        .1
        .peer_certificates()
        .and_then(|c| c.first())
        .map(fingerprint)
        .ok_or_else(|| std::io::Error::other("no node certificate"))?;
    let app_fp = id.fingerprint();
    let (mut r, mut w) = tokio::io::split(stream);
    let mut d = Decoder::default();
    let (mut pairing, ours) = Pairing::start(code);
    write_frame(&mut w, &ours).await?;
    let theirs = read_frame::<_, PairMessage>(&mut r, &mut d)
        .await?
        .ok_or_else(|| std::io::Error::other("node closed"))?;
    if let PairMessage::Rejected { reason } = theirs {
        return Err(std::io::Error::other(reason));
    }
    pairing.receive(&theirs).map_err(std::io::Error::other)?;
    write_frame(
        &mut w,
        &pairing
            .confirm("app", &node_fp, &app_fp)
            .map_err(std::io::Error::other)?,
    )
    .await?;
    let confirm = read_frame::<_, PairMessage>(&mut r, &mut d)
        .await?
        .ok_or_else(|| std::io::Error::other("node closed"))?;
    if let PairMessage::Rejected { reason } = confirm {
        return Err(std::io::Error::other(reason));
    }
    pairing
        .verify(&confirm, "node", &node_fp, &app_fp)
        .map_err(std::io::Error::other)?;
    match read_frame::<_, PairMessage>(&mut r, &mut d).await? {
        Some(PairMessage::Paired) => Ok(node_fp),
        other => Err(std::io::Error::other(format!("unexpected: {other:?}"))),
    }
}

/// A paired connection (control or bulk).
pub struct Connection {
    reader: ReadHalf<Stream>,
    writer: WriteHalf<Stream>,
    decoder: Decoder,
}

impl Connection {
    pub async fn open(
        addr: &str,
        id: &Identity,
        node_pin: &str,
    ) -> std::io::Result<Arc<tokio::sync::Mutex<Self>>> {
        let stream = tls(addr, id, Some(node_pin.to_string())).await?;
        let (reader, writer) = tokio::io::split(stream);
        Ok(Arc::new(tokio::sync::Mutex::new(Self {
            reader,
            writer,
            decoder: Decoder::default(),
        })))
    }

    pub async fn send(&mut self, req: &Request) -> std::io::Result<()> {
        write_frame(&mut self.writer, req).await
    }

    pub async fn recv(&mut self) -> std::io::Result<Option<Response>> {
        read_frame(&mut self.reader, &mut self.decoder).await
    }
}

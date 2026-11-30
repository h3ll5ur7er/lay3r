//! Async framing on top of `lay3r_node::protocol` (length-prefixed JSON).

use lay3r_node::protocol::{Decoder, encode};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Read the next message; `Ok(None)` when the peer closed the connection.
pub async fn read_frame<R, T>(reader: &mut R, decoder: &mut Decoder) -> std::io::Result<Option<T>>
where
    R: AsyncRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut buf = vec![0u8; 16 * 1024]; // on the heap: keeps every future that awaits this small
    loop {
        match decoder.next_message::<T>() {
            Ok(Some(msg)) => return Ok(Some(msg)),
            Ok(None) => {}
            Err(e) => return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
        }
        let n = reader.read(&mut buf).await?;
        if n == 0 {
            return Ok(None);
        }
        decoder.feed(&buf[..n]);
    }
}

pub async fn write_frame<W: AsyncWrite + Unpin, T: Serialize>(
    writer: &mut W,
    msg: &T,
) -> std::io::Result<()> {
    writer.write_all(&encode(msg)).await?;
    writer.flush().await
}

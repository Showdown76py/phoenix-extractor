use crate::{
    capture::{Capture, Connection, Request, Slot, Websocket},
    qr_login,
};
use anyhow::{Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use bytes::Bytes;
use rustls::ServerConfig;
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use std::{
    io::{self, Write},
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, ready},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader, ReadBuf},
    net::{TcpListener, TcpStream},
};
use tokio_rustls::{TlsAcceptor, server::TlsStream};

pub async fn start(config: Arc<ServerConfig>, capture: Arc<Capture>) -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:443").await?;
    let acceptor = TlsAcceptor::from(config);
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (acceptor, capture) = (acceptor.clone(), capture.clone());
            tokio::spawn(async move {
                let _ = serve(tcp, acceptor, capture).await;
            });
        }
    });
    Ok(())
}

async fn read_client_hello(tcp: &TcpStream) -> Result<Vec<u8>> {
    let mut buf = vec![0; 16 * 1024];
    for _ in 0..500 {
        let n = tcp.peek(&mut buf).await?;
        if n == 0 {
            bail!("closed");
        }
        if n >= 5 {
            let size = 5 + u16::from_be_bytes([buf[3], buf[4]]) as usize;
            if n >= size {
                buf.truncate(size);
                return Ok(buf);
            }
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    bail!("incomplete ClientHello")
}

async fn serve(tcp: TcpStream, acceptor: TlsAcceptor, capture: Arc<Capture>) -> Result<()> {
    let client_hello = read_client_hello(&tcp).await?;
    let tls = acceptor.accept(tcp).await?;
    let (_, session) = tls.get_ref();
    let host = session.server_name().unwrap_or("").to_string();
    let alpn = session
        .alpn_protocol()
        .map(|a| String::from_utf8_lossy(a).into_owned());
    let is_http2 = alpn.as_deref() == Some("h2");
    let slot = capture.open(Connection {
        host: host.clone(),
        alpn,
        client_hello,
        http2: vec![],
    });
    match is_http2 {
        true => serve_http2(tls, host, capture, slot).await,
        false => serve_http1(tls, host, capture).await,
    }
}

fn answer(path: &str) -> (u16, Option<Value>) {
    let path = path.split('?').next().unwrap_or("");
    let is = |end: &str| path.ends_with(end);
    if is("/remote-auth/login") {
        return (200, Some(qr_login::login_response()));
    }
    if is("/experiments") || is("/auth/fingerprint") {
        let fingerprint = "1100000000000000000.lefisheauchocolatcestpasbon";
        return (
            200,
            Some(json!({"fingerprint": fingerprint, "assignments": [], "guild_experiments": []})),
        );
    }
    if is("/auth/location-metadata") {
        return (
            200,
            Some(json!({"consent_required": false, "country_code": "US",
            "promotional_email_opt_in": {"required": false, "pre_checked": false}})),
        );
    }
    if is("/gateway") {
        return (200, Some(json!({"url": "wss://gateway.discord.gg"})));
    }
    if is("/users/@me") {
        return (
            200,
            Some(
                json!({"id": qr_login::USER_ID, "username": "test", "global_name": "test",
            "discriminator": "0", "avatar": null, "email": "test@example.com", "verified": true,
            "mfa_enabled": false, "flags": 0, "public_flags": 0, "premium_type": 0, "locale": "en-US",
            "phone": null, "nsfw_allowed": true, "bio": "", "banner": null, "accent_color": null}),
            ),
        );
    }
    if is("/science") || is("/metrics/v2") {
        return (204, None);
    }
    (404, Some(json!({"message": "404: Not Found", "code": 0})))
}

// copies everything read to the capture
struct Recorder {
    inner: TlsStream<TcpStream>,
    capture: Arc<Capture>,
    slot: Slot,
}

impl AsyncRead for Recorder {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        ready!(Pin::new(&mut self.inner).poll_read(cx, buf))?;
        self.capture.http2_bytes(self.slot, &buf.filled()[before..]);
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Recorder {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

async fn serve_http2(
    tls: TlsStream<TcpStream>,
    host: String,
    capture: Arc<Capture>,
    slot: Slot,
) -> Result<()> {
    let io = Recorder {
        inner: tls,
        capture: capture.clone(),
        slot,
    };
    let mut connection = h2::server::handshake(io).await?;
    while let Some(next) = connection.accept().await {
        let (request, mut respond) = next?;
        let (host, capture) = (host.clone(), capture.clone());
        tokio::spawn(async move {
            let (parts, mut stream) = request.into_parts();
            let mut body = Vec::new();
            while let Some(Ok(chunk)) = stream.data().await {
                let _ = stream.flow_control().release_capacity(chunk.len());
                body.extend_from_slice(&chunk);
            }
            let path = parts
                .uri
                .path_and_query()
                .map(|p| p.to_string())
                .unwrap_or_default();
            let (status, reply) = answer(&path);
            // header order is read later from the raw bytes
            let headers = parts
                .headers
                .iter()
                .map(|(k, v)| {
                    (
                        k.to_string(),
                        String::from_utf8_lossy(v.as_bytes()).into_owned(),
                    )
                })
                .collect();
            let method = parts.method.to_string();
            let body = String::from_utf8_lossy(&body).into_owned();
            capture.request(Request {
                host,
                method,
                path,
                headers,
                body,
            });
            let response = http::Response::builder()
                .status(status)
                .header("content-type", "application/json")
                .body(())
                .unwrap();
            if let Ok(mut out) = respond.send_response(response, reply.is_none())
                && let Some(reply) = reply
            {
                let _ = out.send_data(Bytes::from(reply.to_string()), true);
            }
        });
    }
    Ok(())
}

fn frame(opcode: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | opcode];
    match data.len() {
        n if n < 126 => out.push(n as u8),
        n if n < 65536 => {
            out.push(126);
            out.extend((n as u16).to_be_bytes());
        }
        n => {
            out.push(127);
            out.extend((n as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(data);
    out
}

struct Encoder(Option<zstd::stream::write::Encoder<'static, Vec<u8>>>);

impl Encoder {
    fn frame(&mut self, value: &Value) -> Result<Vec<u8>> {
        let data = value.to_string();
        let Some(encoder) = &mut self.0 else {
            return Ok(frame(1, data.as_bytes()));
        };
        encoder.write_all(data.as_bytes())?;
        encoder.flush()?;
        Ok(frame(2, &std::mem::take(encoder.get_mut())))
    }
}

async fn serve_http1(tls: TlsStream<TcpStream>, host: String, capture: Arc<Capture>) -> Result<()> {
    let mut io = BufReader::new(tls);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if io.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        lines.push(line.to_string());
    }
    let key = lines
        .iter()
        .filter_map(|l| l.split_once(": "))
        .find(|(k, _)| k.eq_ignore_ascii_case("sec-websocket-key"))
        .map(|(_, v)| v.to_string());
    let Some(key) = key else {
        bail!("plain HTTP/1 request");
    };
    let accept = STANDARD.encode(Sha1::digest(format!(
        "{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
    )));
    let upgrade = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    io.write_all(upgrade.as_bytes()).await?;

    let is_qr = host.starts_with("remote-auth");
    let zstd = lines.first().is_some_and(|l| l.contains("zstd-stream"));
    let mut encoder = Encoder(
        zstd.then(|| zstd::stream::write::Encoder::new(Vec::new(), 3))
            .transpose()?,
    );
    let index = capture.websocket(Websocket {
        host,
        request_lines: lines,
        messages: vec![],
    });
    let hello = match is_qr {
        true => json!({"op": "hello", "timeout_ms": 120000, "heartbeat_interval": 41250}),
        false => {
            json!({"t": null, "s": null, "op": 10, "d": {"heartbeat_interval": 41250, "_trace": ["[]"]}})
        }
    };
    io.write_all(&encoder.frame(&hello)?).await?;
    io.flush().await?;

    loop {
        let head = [io.read_u8().await?, io.read_u8().await?];
        let length = match head[1] & 127 {
            126 => io.read_u16().await? as usize,
            127 => io.read_u64().await? as usize,
            n => n as usize,
        };
        let mask = io.read_u32().await?.to_be_bytes();
        let mut data = vec![0; length];
        io.read_exact(&mut data).await?;
        data.iter_mut()
            .enumerate()
            .for_each(|(i, b)| *b ^= mask[i % 4]);
        match head[0] & 15 {
            8 => return Ok(()),
            9 => io.write_all(&frame(10, &data)).await?,
            1 | 2 => {
                let Ok(message) = serde_json::from_slice::<Value>(&data) else {
                    continue;
                };
                let replies = match is_qr {
                    true => qr_login::replies(&message)?,
                    false if message["op"] == 1 => {
                        vec![json!({"t": null, "s": null, "op": 11, "d": null})]
                    }
                    false => vec![],
                };
                capture.message(index, message);
                for reply in replies {
                    io.write_all(&encoder.frame(&reply)?).await?;
                }
            }
            _ => {}
        }
        io.flush().await?;
    }
}

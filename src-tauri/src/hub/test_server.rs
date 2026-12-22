//! A Hub's port for the tests: it hands over the bytes a client really sent.

use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
use tokio_tungstenite::tungstenite::Message;

async fn listen() -> (String, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    (format!("http://{address}"), listener)
}

/// An address nothing listens on.
pub async fn closed() -> String {
    listen().await.0
}

/// Gives one client `answer`, whatever it asks.
pub async fn answering(answer: &'static str) -> (String, oneshot::Receiver<String>) {
    let (base, listener) = listen().await;
    let (record, received) = oneshot::channel();
    tokio::spawn(async move {
        let (mut client, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !is_whole(&request) {
            assert_ne!(client.read_buf(&mut request).await.unwrap(), 0);
        }
        client.write_all(answer.as_bytes()).await.unwrap();
        record.send(String::from_utf8(request).unwrap()).unwrap();
    });
    (base, received)
}

/// A WebSocket that sends each frame back, and closes on "bye", or without a code on "quit".
pub async fn echoing() -> (String, oneshot::Receiver<String>) {
    let (base, listener) = listen().await;
    let (record, received) = oneshot::channel();
    tokio::spawn(async move {
        let (client, _) = listener.accept().await.unwrap();
        let _ = record.send(peek_headers(&client).await);
        let mut socket = accept_async(client).await.unwrap();
        while let Some(Ok(message)) = socket.next().await {
            if message.to_text().is_ok_and(|text| text == "bye") {
                let reason = CloseFrame {
                    code: CloseCode::Away,
                    reason: "restart".into(),
                };
                socket.close(Some(reason)).await.unwrap();
            } else if message.to_text().is_ok_and(|text| text == "quit") {
                socket.close(None).await.unwrap();
            } else if message.is_text() {
                socket.send(message).await.unwrap();
            }
        }
    });
    (base, received)
}

/// A WebSocket that hands over the code and reason its client closes it with.
pub async fn closed_by_client() -> (String, oneshot::Receiver<Option<(u16, String)>>) {
    let (base, listener) = listen().await;
    let (record, received) = oneshot::channel();
    tokio::spawn(async move {
        let (client, _) = listener.accept().await.unwrap();
        let mut socket = accept_async(client).await.unwrap();
        while let Some(Ok(message)) = socket.next().await {
            if let Message::Close(frame) = message {
                let frame = frame.map(|frame| (frame.code.into(), frame.reason.to_string()));
                record.send(frame).unwrap();
                return;
            }
        }
    });
    (base, received)
}

/// The value of a header, its name in lower case.
pub fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    let (head, _) = request.split_once("\r\n\r\n")?;
    head.lines()
        .filter_map(|line| line.split_once(": "))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value)
}

fn is_whole(request: &[u8]) -> bool {
    let text = String::from_utf8_lossy(request);
    let Some((_, body)) = text.split_once("\r\n\r\n") else {
        return false;
    };
    let length = header(&text, "content-length").map_or(0, |length| length.parse().unwrap());
    body.len() >= length
}

/// The upgrade request, left in the stream for the handshake.
async fn peek_headers(client: &TcpStream) -> String {
    let mut buffer = [0; 4096];
    loop {
        let length = client.peek(&mut buffer).await.unwrap();
        if is_whole(&buffer[..length]) {
            return String::from_utf8(buffer[..length].to_vec()).unwrap();
        }
    }
}

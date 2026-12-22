use std::sync::Arc;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rustls::ClientConfig;
use serde::Serialize;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async_tls_with_config, Connector};
use url::Url;

/// The code a browser gives a closing frame without one.
const NO_STATUS: u16 = 1005;
/// The code a browser gives a connection lost, or never made.
const ABNORMAL: u16 = 1006;

/// How long a Hub that may be gone gets to take the closing frame.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

/// What the page sends. Dropping its end of the queue closes the socket too, without a code.
pub enum Outgoing {
    Text(String),
    Close { code: u16, reason: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SocketEvent {
    Open,
    Message { data: String },
    Closed { code: u16, reason: String },
}

impl SocketEvent {
    /// The Hub closed it, with a code or not.
    fn closed(frame: Option<CloseFrame>) -> Self {
        let (code, reason) = frame.map_or((NO_STATUS, String::new()), |frame| {
            (frame.code.into(), frame.reason.to_string())
        });
        Self::Closed { code, reason }
    }

    fn lost() -> Self {
        Self::Closed {
            code: ABNORMAL,
            reason: String::new(),
        }
    }
}

/// One WebSocket, from the upgrade to its end. The page closes it by dropping the other half of
/// `outgoing`; it then hears nothing more.
pub async fn run(
    url: Url,
    tls: Arc<ClientConfig>,
    mut outgoing: UnboundedReceiver<Outgoing>,
    emit: impl Fn(SocketEvent),
) {
    let connecting =
        connect_async_tls_with_config(url.as_str(), None, true, Some(Connector::Rustls(tls)));
    let connected = tokio::select! {
        connected = connecting => connected,
        // The page sends nothing before the socket opens: it closed it.
        _ = outgoing.recv() => return,
    };
    let Ok((mut socket, _)) = connected else {
        return emit(SocketEvent::lost());
    };
    emit(SocketEvent::Open);

    loop {
        tokio::select! {
            incoming = socket.next() => match incoming {
                Some(Ok(Message::Text(text))) => emit(SocketEvent::Message { data: text.to_string() }),
                Some(Ok(Message::Close(frame))) => return emit(SocketEvent::closed(frame)),
                // Pings are answered by the library; the Hub sends no binary frame.
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return emit(SocketEvent::lost()),
            },
            frame = outgoing.recv() => match frame {
                Some(Outgoing::Text(text)) => {
                    if socket.send(Message::text(text)).await.is_err() {
                        return emit(SocketEvent::lost());
                    }
                }
                Some(Outgoing::Close { code, reason }) => {
                    let frame = CloseFrame { code: code.into(), reason: reason.into() };
                    let _ = timeout(CLOSE_TIMEOUT, socket.close(Some(frame))).await;
                    return;
                }
                None => {
                    let _ = timeout(CLOSE_TIMEOUT, socket.close(None)).await;
                    return;
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::{self, UnboundedSender};

    use super::super::test_server::{self, header};
    use super::super::Hubs;
    use super::*;

    /// Opens a socket on `base`: what the page sends, and what it hears.
    fn open(base: &str) -> (UnboundedSender<Outgoing>, UnboundedReceiver<SocketEvent>) {
        let url = Url::parse(&format!("{}/ws?token=pat_1", base.replace("http", "ws"))).unwrap();
        let (outgoing, queue) = mpsc::unbounded_channel();
        let (heard, events) = mpsc::unbounded_channel();
        let tls = Hubs::new().unwrap().tls;
        tokio::spawn(run(url, tls, queue, move |event| {
            heard.send(event).unwrap()
        }));
        (outgoing, events)
    }

    async fn next(events: &mut UnboundedReceiver<SocketEvent>) -> Option<SocketEvent> {
        timeout(Duration::from_secs(5), events.recv())
            .await
            .expect("no event")
    }

    #[tokio::test]
    async fn the_upgrade_has_no_origin_and_frames_go_both_ways() {
        let (base, received) = test_server::echoing().await;
        let (outgoing, mut events) = open(&base);
        assert_eq!(next(&mut events).await, Some(SocketEvent::Open));

        let upgrade = received.await.unwrap();
        assert!(upgrade.starts_with("GET /ws?token=pat_1 HTTP/1.1\r\n"));
        assert_eq!(header(&upgrade, "upgrade"), Some("websocket"));
        assert_eq!(header(&upgrade, "origin"), None);

        outgoing.send(Outgoing::Text("ping".into())).unwrap();
        let data = "ping".into();
        assert_eq!(next(&mut events).await, Some(SocketEvent::Message { data }));
        // The test server closes with a reason on this word.
        outgoing.send(Outgoing::Text("bye".into())).unwrap();
        let closed = SocketEvent::Closed {
            code: 1001,
            reason: "restart".into(),
        };
        assert_eq!(next(&mut events).await, Some(closed));
    }

    #[tokio::test]
    async fn a_socket_the_page_closes_ends_without_an_event() {
        let (base, _received) = test_server::echoing().await;
        let (outgoing, mut events) = open(&base);
        assert_eq!(next(&mut events).await, Some(SocketEvent::Open));
        drop(outgoing);
        assert_eq!(next(&mut events).await, None);
    }

    #[tokio::test]
    async fn a_close_without_a_code_is_not_a_lost_connection() {
        let (base, _received) = test_server::echoing().await;
        let (outgoing, mut events) = open(&base);
        assert_eq!(next(&mut events).await, Some(SocketEvent::Open));
        outgoing.send(Outgoing::Text("quit".into())).unwrap();
        assert_eq!(next(&mut events).await, Some(SocketEvent::closed(None)));
        assert_ne!(SocketEvent::closed(None), SocketEvent::lost());
    }

    #[tokio::test]
    async fn the_hub_gets_the_code_the_page_closes_with() {
        for code in [Some(1000), None] {
            let (base, closed) = test_server::closed_by_client().await;
            let (outgoing, mut events) = open(&base);
            assert_eq!(next(&mut events).await, Some(SocketEvent::Open));
            if let Some(code) = code {
                let reason = "done".into();
                outgoing.send(Outgoing::Close { code, reason }).unwrap();
            }
            drop(outgoing);
            assert_eq!(
                closed.await.unwrap(),
                code.map(|code| (code, "done".into()))
            );
            assert_eq!(next(&mut events).await, None);
        }
    }

    #[tokio::test]
    async fn a_refused_upgrade_closes_the_socket() {
        let (base, _received) =
            test_server::answering("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").await;
        let (_outgoing, mut events) = open(&base);
        assert_eq!(next(&mut events).await, Some(SocketEvent::lost()));
    }
}

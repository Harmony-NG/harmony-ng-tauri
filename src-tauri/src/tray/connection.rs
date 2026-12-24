//! The menu's own connection to the active Hub, on the transport of [`crate::hub`]: the web app
//! closes its connection while its window is hidden.

use std::future::pending;
use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc::{self, UnboundedReceiver};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};
use url::form_urlencoded::byte_serialize;

use super::menu::{Status, View};
use crate::hub::{HubRequest, Hubs, Outgoing, SocketEvent};

/// The id the Hub gives the state in which no activity runs.
pub const POWER_OFF: &str = "-1";

/// How long the Hub gets to answer.
const ANSWER: Duration = Duration::from_secs(10);
/// How long it may say nothing before it is asked whether it is still there.
const QUIET: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_secs(10);
/// The code the Hub closes a socket with when its token is no longer valid.
const SIGNED_OUT: u16 = 1008;

/// No `Debug`: the token must not end up in a log.
#[derive(Clone, Deserialize, PartialEq)]
pub struct Hub {
    name: String,
    /// The Hub's origin, as the web app saves it.
    url: String,
    token: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Activity {
    pub id: String,
    pub name: String,
}

impl Activity {
    /// Older configurations list the off state among the activities (app/ui, `isPowerOffEntry`).
    fn is_power_off(&self) -> bool {
        let name = self.name.to_lowercase().replace([' ', '_', '-'], "");
        self.id == POWER_OFF || name == "poweroff"
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(from = "ActivityState")]
pub enum Run {
    /// An activity, or [`POWER_OFF`].
    Settled(String),
    Starting,
    Stopping,
    Unknown,
}

#[derive(Deserialize)]
struct ActivityState {
    activity: String,
    state: u8,
}

impl From<ActivityState> for Run {
    fn from(ActivityState { activity, state }: ActivityState) -> Self {
        match state {
            0 => Self::Settled(POWER_OFF.into()),
            1 => Self::Starting,
            2 => Self::Settled(activity),
            3 => Self::Stopping,
            _ => Self::Unknown,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Frame {
    Snapshot {
        activity_state: Option<Run>,
    },
    ActivityState(Run),
    ConfigChanged {
        files: Vec<String>,
    },
    #[serde(other)]
    Other,
}

/// Follows the active Hub, and each one that takes its place, until the app ends.
pub async fn run(
    hubs: &Hubs,
    mut active: watch::Receiver<Option<Hub>>,
    mut chosen: UnboundedReceiver<String>,
    show: impl Fn(View),
) {
    loop {
        let hub = active.borrow_and_update().clone();
        let following = async {
            match &hub {
                Some(hub) => follow(hubs, hub, &mut chosen, &show).await,
                None => {
                    show(View::NoHub);
                    pending().await
                }
            }
        };
        tokio::select! {
            changed = active.changed() => if changed.is_err() { return },
            () = following => {}
        }
    }
}

async fn follow(
    hubs: &Hubs,
    hub: &Hub,
    chosen: &mut UnboundedReceiver<String>,
    show: &impl Fn(View),
) {
    let show = |status| {
        show(View::Hub {
            name: hub.name.clone(),
            status,
        });
    };
    show(Status::Connecting);
    loop {
        show(connect(hubs, hub, chosen, &show).await);
        sleep(RETRY).await;
    }
}

/// Shows the Hub's state and starts what is chosen, until the Hub is lost: returns why.
async fn connect(
    hubs: &Hubs,
    hub: &Hub,
    chosen: &mut UnboundedReceiver<String>,
    show: &impl Fn(Status),
) -> Status {
    let mut activities = match read_activities(hubs, hub).await {
        Ok(activities) => activities,
        Err(status) => return status,
    };
    let mut run = Run::Unknown;
    // Chosen before the Hub was lost: too late to start it now.
    while chosen.try_recv().is_ok() {}

    let (outgoing, queue) = mpsc::unbounded_channel();
    let (heard, mut events) = mpsc::unbounded_channel();
    let url = socket_url(hub);
    let socket = async {
        let hear = move |event| {
            let _ = heard.send(event);
        };
        let _ = hubs.socket(&url, queue, hear).await;
        // The other side still has the last event to read.
        pending().await
    };
    let listen = async {
        // The snapshot, which comes first, answers the connection itself.
        let mut waiting = true;
        loop {
            let event = tokio::select! {
                event = timeout(if waiting { ANSWER } else { QUIET }, events.recv()) => event,
                Some(activity) = chosen.recv() => {
                    let _ = outgoing.send(Outgoing::Text(start(&activity)));
                    waiting = true;
                    continue;
                }
            };
            let frame = match event {
                Ok(Some(SocketEvent::Open)) => continue,
                Ok(Some(SocketEvent::Message { data })) => serde_json::from_str(&data),
                Ok(Some(SocketEvent::Closed { code, .. })) if code == SIGNED_OUT => {
                    return Status::SignIn;
                }
                Err(_) if !waiting => {
                    let ping = json!({ "action": "ping" }).to_string();
                    let _ = outgoing.send(Outgoing::Text(ping));
                    waiting = true;
                    continue;
                }
                Ok(_) | Err(_) => return Status::Away,
            };
            waiting = false;
            match frame {
                Ok(Frame::Snapshot { activity_state }) => {
                    run = activity_state.unwrap_or(Run::Unknown);
                }
                Ok(Frame::ActivityState(state)) => run = state,
                Ok(Frame::ConfigChanged { files }) if files.iter().any(|it| it == "activities") => {
                    activities = match read_activities(hubs, hub).await {
                        Ok(activities) => activities,
                        Err(status) => return status,
                    };
                }
                Ok(_) | Err(_) => continue,
            }
            show(Status::Connected {
                activities: activities.clone(),
                run: run.clone(),
            });
        }
    };
    tokio::select! {
        status = listen => status,
        status = socket => status,
    }
}

async fn read_activities(hubs: &Hubs, hub: &Hub) -> Result<Vec<Activity>, Status> {
    #[derive(Deserialize)]
    struct Answer {
        activities: Vec<Activity>,
    }
    let authorization = hub
        .token
        .iter()
        .map(|token| ("Authorization".into(), format!("Bearer {token}")));
    let request = hubs.request(HubRequest {
        url: format!("{}/api/activities", hub.url),
        method: "GET".into(),
        headers: authorization.collect(),
        body: None,
    });
    match timeout(ANSWER, request).await {
        Ok(Ok(answer)) if answer.status == 401 => Err(Status::SignIn),
        Ok(Ok(answer)) => {
            let Answer { mut activities } =
                serde_json::from_slice(&answer.body).map_err(|_| Status::Away)?;
            activities.retain(|activity| !activity.is_power_off());
            Ok(activities)
        }
        _ => Err(Status::Away),
    }
}

fn socket_url(hub: &Hub) -> String {
    let base = hub.url.replacen("http", "ws", 1);
    match &hub.token {
        Some(token) => {
            let token: String = byte_serialize(token.as_bytes()).collect();
            format!("{base}/ws?token={token}")
        }
        None => format!("{base}/ws"),
    }
}

fn start(activity: &str) -> String {
    let frame = if activity == POWER_OFF {
        json!({ "action": "stop_activity" })
    } else {
        json!({ "action": "start_activity", "activity": activity })
    };
    frame.to_string()
}

#[cfg(test)]
mod tests {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio_tungstenite::tungstenite::protocol::CloseFrame;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::{accept_async, WebSocketStream};

    use super::*;

    const LIST: &str = r#"{"activities": [
        {"id": "-1", "name": "PowerOff"},
        {"id": "7", "name": "Power Off"},
        {"id": "1001", "name": "Watch TV", "order": 1}
    ]}"#;

    /// A Hub that a test plays by hand, and what the menu showed of it.
    struct Fake {
        listener: TcpListener,
        chosen: mpsc::UnboundedSender<String>,
        active: watch::Sender<Option<Hub>>,
        views: UnboundedReceiver<View>,
    }

    impl Fake {
        async fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}", listener.local_addr().unwrap());
            let hubs = Hubs::allowing(&url);
            let (active, hub) = watch::channel(Some(Hub {
                name: "Den".into(),
                url,
                token: Some("pat_1".into()),
            }));
            let (chosen, choices) = mpsc::unbounded_channel();
            let (shown, views) = mpsc::unbounded_channel();
            tokio::spawn(async move {
                run(&hubs, hub, choices, |view| shown.send(view).unwrap()).await;
            });
            let mut fake = Self {
                listener,
                chosen,
                active,
                views,
            };
            assert_eq!(fake.status().await, Status::Connecting);
            fake
        }

        async fn view(&mut self) -> View {
            timeout(Duration::from_secs(5), self.views.recv())
                .await
                .expect("nothing shown")
                .unwrap()
        }

        async fn status(&mut self) -> Status {
            match self.view().await {
                View::Hub { status, .. } => status,
                View::NoHub => panic!("no Hub"),
            }
        }

        /// Answers a request for the activities, and gives its headers.
        async fn answer(&self, status: &str, body: &str) -> String {
            let (mut client, _) = self.listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                assert_ne!(client.read_buf(&mut request).await.unwrap(), 0);
            }
            let length = body.len();
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            client.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        }

        /// Lets the menu connect, with this activity running.
        async fn connect(&mut self, activity: &str) -> WebSocketStream<TcpStream> {
            self.answer("200 OK", LIST).await;
            let (client, _) = self.listener.accept().await.unwrap();
            let mut socket = accept_async(client).await.unwrap();
            let state = json!({ "type": "activity_state", "activity": activity, "state": 2 });
            let snapshot = json!({ "type": "snapshot", "activity_state": state });
            tell(&mut socket, &snapshot).await;
            assert_eq!(
                self.status().await,
                connected(&["Watch TV"], Run::Settled(activity.into()))
            );
            socket
        }
    }

    async fn tell(socket: &mut WebSocketStream<TcpStream>, frame: &serde_json::Value) {
        socket.send(Message::text(frame.to_string())).await.unwrap();
    }

    fn connected(names: &[&str], run: Run) -> Status {
        let activities = names.iter().map(|&name| Activity {
            id: "1001".into(),
            name: name.into(),
        });
        Status::Connected {
            activities: activities.collect(),
            run,
        }
    }

    #[tokio::test]
    async fn the_menu_follows_what_others_start() {
        let mut hub = Fake::start().await;
        let mut socket = hub.connect("1001").await;
        for (state, run) in [
            (3, Run::Stopping),
            (0, Run::Settled(POWER_OFF.into())),
            (1, Run::Starting),
            (2, Run::Settled("1001".into())),
            (9, Run::Unknown),
        ] {
            let frame = json!({ "type": "activity_state", "activity": "1001", "state": state });
            tell(&mut socket, &frame).await;
            assert_eq!(hub.status().await, connected(&["Watch TV"], run));
        }
    }

    #[tokio::test]
    async fn a_choice_is_sent_to_the_hub() {
        let mut hub = Fake::start().await;
        let mut socket = hub.connect("1001").await;
        for (chosen, frame) in [
            ("1001", r#"{"action":"start_activity","activity":"1001"}"#),
            (POWER_OFF, r#"{"action":"stop_activity"}"#),
        ] {
            hub.chosen.send(chosen.into()).unwrap();
            let sent = socket.next().await.unwrap().unwrap();
            let sent: serde_json::Value = serde_json::from_str(sent.to_text().unwrap()).unwrap();
            assert_eq!(
                sent,
                serde_json::from_str::<serde_json::Value>(frame).unwrap()
            );
        }
    }

    #[tokio::test]
    async fn a_choice_made_without_the_hub_is_dropped() {
        let mut hub = Fake::start().await;
        hub.chosen.send("1001".into()).unwrap();
        let mut socket = hub.connect(POWER_OFF).await;
        hub.chosen.send(POWER_OFF.into()).unwrap();
        let sent = socket.next().await.unwrap().unwrap();
        assert_eq!(sent.to_text().unwrap(), r#"{"action":"stop_activity"}"#);
    }

    #[tokio::test]
    async fn the_list_is_read_again_when_it_changes() {
        let mut hub = Fake::start().await;
        let mut socket = hub.connect("1001").await;
        let frame = json!({ "type": "config_changed", "files": ["devices", "activities"] });
        tell(&mut socket, &frame).await;
        let list = r#"{"activities": [{"id": "1001", "name": "Films"}]}"#;
        let request = hub.answer("200 OK", list).await;
        assert!(request.contains("authorization: Bearer pat_1\r\n"));
        let run = Run::Settled("1001".into());
        assert_eq!(hub.status().await, connected(&["Films"], run));
    }

    #[tokio::test]
    async fn a_refused_token_asks_for_a_sign_in() {
        let mut hub = Fake::start().await;
        hub.answer("401 Unauthorized", "{}").await;
        assert_eq!(hub.status().await, Status::SignIn);
    }

    #[tokio::test]
    async fn a_token_that_ends_asks_for_a_sign_in() {
        let mut hub = Fake::start().await;
        let mut socket = hub.connect("1001").await;
        let frame = CloseFrame {
            code: SIGNED_OUT.into(),
            reason: "".into(),
        };
        socket.close(Some(frame)).await.unwrap();
        assert_eq!(hub.status().await, Status::SignIn);
    }

    #[tokio::test]
    async fn a_lost_hub_is_away() {
        let mut hub = Fake::start().await;
        drop(hub.connect("1001").await);
        assert_eq!(hub.status().await, Status::Away);
    }

    #[tokio::test]
    async fn an_answer_that_is_no_list_is_no_hub() {
        let mut hub = Fake::start().await;
        hub.answer("200 OK", "<html>").await;
        assert_eq!(hub.status().await, Status::Away);
    }

    #[tokio::test]
    async fn another_hub_takes_its_place_at_once() {
        let mut hub = Fake::start().await;
        let mut socket = hub.connect("1001").await;
        hub.active.send(None).unwrap();
        assert_eq!(hub.view().await, View::NoHub);
        assert!(!matches!(socket.next().await, Some(Ok(Message::Text(_)))));
    }

    #[tokio::test]
    async fn a_hub_the_page_did_not_name_is_not_asked() {
        let hubs = Hubs::allowing("http://192.168.1.20:8089");
        let hub = Hub {
            name: "Den".into(),
            url: "http://127.0.0.1:9".into(),
            token: None,
        };
        assert_eq!(read_activities(&hubs, &hub).await, Err(Status::Away));
    }

    #[test]
    fn the_token_is_in_the_address_of_the_socket_only() {
        let mut hub = Hub {
            name: "Den".into(),
            url: "https://hub.example.com".into(),
            token: Some("a+b&c".into()),
        };
        assert_eq!(socket_url(&hub), "wss://hub.example.com/ws?token=a%2Bb%26c");
        hub.token = None;
        assert_eq!(socket_url(&hub), "wss://hub.example.com/ws");
    }
}

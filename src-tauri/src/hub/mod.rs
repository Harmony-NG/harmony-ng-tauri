//! The web app's way to the Hub: HTTP requests and the WebSocket, sent from here because the Hub
//! refuses those that carry the webview's `Origin` (docs/API.md of the core, "Requests from web
//! pages"). Only the Hubs the user added are reached.

mod access;
mod http;
mod jobs;
mod socket;
#[cfg(test)]
mod test_server;

use std::sync::Arc;

use rustls::crypto::ring;
use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;
use serde::{Serialize, Serializer};
use tauri::ipc::Channel;
use tauri::State;
use tokio::sync::{mpsc, oneshot};

use access::AllowedHubs;
pub use http::{HubRequest, HubResponse};
use jobs::{JobId, Jobs};
pub use socket::{Outgoing, SocketEvent};

/// What the web app is told. Never the address: a WebSocket's holds the token.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum HubError {
    #[error("not an address of a Hub the user added")]
    NotAllowed,
    #[error("the request is not valid")]
    Invalid,
    #[error("the Hub cannot be reached")]
    Unreachable,
    #[error("the request was cancelled")]
    Cancelled,
}

impl Serialize for HubError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

pub struct Hubs {
    allowed: AllowedHubs,
    http: reqwest::Client,
    tls: Arc<ClientConfig>,
    jobs: Jobs<Job>,
}

/// The way from the page to a task.
enum Job {
    /// Only held: dropping it cancels the request.
    Request {
        _cancel: oneshot::Sender<()>,
    },
    Socket(mpsc::UnboundedSender<Outgoing>),
}

impl Hubs {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        // The system's certificates, as in a browser: a Hub behind a proxy with a home-made
        // authority works once the system trusts it.
        // Deprecated for its lack of post-quantum algorithms, which a Hub does not have either.
        #[expect(deprecated)]
        let provider = Arc::new(ring::default_provider());
        let tls = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_platform_verifier()?
            .with_no_client_auth();
        Ok(Self {
            allowed: AllowedHubs::default(),
            http: http::client(tls.clone())?,
            tls: Arc::new(tls),
            jobs: Jobs::default(),
        })
    }
}

/// For the native side's own use, under the same rules as the page's.
#[cfg(desktop)]
impl Hubs {
    #[cfg(test)]
    pub fn allowing(url: &str) -> Self {
        let hubs = Self::new().unwrap();
        hubs.allowed.add(&[url.to_owned()]);
        hubs
    }

    pub async fn request(&self, request: HubRequest) -> Result<HubResponse, HubError> {
        let url = self.allowed.check(&request.url)?;
        http::send(&self.http, url, request).await
    }

    /// Runs until the socket closes, or the other half of `queue` is dropped.
    pub async fn socket(
        &self,
        url: &str,
        queue: mpsc::UnboundedReceiver<Outgoing>,
        emit: impl Fn(SocketEvent),
    ) -> Result<(), HubError> {
        let url = self.allowed.check(url)?;
        socket::run(url, self.tls.clone(), queue, emit).await;
        Ok(())
    }
}

/// Called by each page as it loads.
#[tauri::command]
pub fn hub_page(hubs: State<'_, Hubs>, page: String) {
    hubs.jobs.open_page(&page);
}

/// Adds Hubs to those reachable until the app is closed. A Hub the user has just removed or moved
/// stays one, as the web app still has its token to delete there.
#[tauri::command]
pub fn hub_allow(hubs: State<'_, Hubs>, urls: Vec<String>) {
    hubs.allowed.add(&urls);
}

#[tauri::command]
pub async fn hub_request(
    hubs: State<'_, Hubs>,
    id: JobId,
    request: HubRequest,
) -> Result<HubResponse, HubError> {
    let url = hubs.allowed.check(&request.url)?;
    let (cancel, cancelled) = oneshot::channel();
    let _running = hubs
        .jobs
        .start(id, Job::Request { _cancel: cancel })
        .ok_or(HubError::Cancelled)?;
    tokio::select! {
        answer = http::send(&hubs.http, url, request) => answer,
        _ = cancelled => Err(HubError::Cancelled),
    }
}

#[tauri::command]
pub fn hub_cancel(hubs: State<'_, Hubs>, id: JobId) {
    hubs.jobs.end(&id);
}

#[tauri::command]
pub fn hub_socket_open(
    hubs: State<'_, Hubs>,
    id: JobId,
    url: String,
    events: Channel<SocketEvent>,
) -> Result<(), HubError> {
    let url = hubs.allowed.check(&url)?;
    let (outgoing, queue) = mpsc::unbounded_channel();
    let running = hubs
        .jobs
        .start(id, Job::Socket(outgoing))
        .ok_or(HubError::Cancelled)?;
    let tls = hubs.tls.clone();
    tauri::async_runtime::spawn(async move {
        let _running = running;
        socket::run(url, tls, queue, move |event| {
            // Fails only once the page is gone, and its sockets with it.
            let _ = events.send(event);
        })
        .await;
    });
    Ok(())
}

/// A frame for a socket that has closed is dropped, as a browser does.
#[tauri::command]
pub fn hub_socket_send(hubs: State<'_, Hubs>, id: JobId, text: String) {
    hubs.jobs.with(&id, |job| {
        if let Job::Socket(outgoing) = job {
            let _ = outgoing.send(Outgoing::Text(text));
        }
    });
}

#[tauri::command]
pub fn hub_socket_close(hubs: State<'_, Hubs>, id: JobId, code: Option<u16>, reason: String) {
    if let Some(code) = code {
        hubs.jobs.with(&id, |job| {
            if let Job::Socket(outgoing) = job {
                let _ = outgoing.send(Outgoing::Close { code, reason });
            }
        });
    }
    hubs.jobs.end(&id);
}

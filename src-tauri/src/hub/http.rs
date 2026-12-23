use std::time::Duration;

use base64::prelude::{Engine, BASE64_STANDARD};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, ORIGIN};
use reqwest::{redirect, Client, Method, StatusCode};
use rustls::ClientConfig;
use serde::{Deserialize, Serialize, Serializer};
use url::Url;

use super::HubError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
pub struct HubRequest {
    pub url: String,
    pub method: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HubResponse {
    pub status: u16,
    headers: Vec<(String, String)>,
    /// Sent in base64: a file the Hub serves is not always text.
    #[serde(serialize_with = "base64")]
    pub body: Vec<u8>,
}

fn base64<S: Serializer>(body: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&BASE64_STANDARD.encode(body))
}

/// Follows no redirect, so that a token only goes to the Hub it is for, and uses no proxy, as the
/// Hub is on the local network.
pub fn client(tls: ClientConfig) -> reqwest::Result<Client> {
    Client::builder()
        .tls_backend_preconfigured(tls)
        .http1_only()
        .no_proxy()
        .redirect(redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .user_agent(concat!("Harmony-NG/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// The web app sets the time limit, by cancelling the request.
pub async fn send(client: &Client, url: Url, request: HubRequest) -> Result<HubResponse, HubError> {
    let method = Method::from_bytes(request.method.as_bytes()).map_err(|_| HubError::Invalid)?;
    let mut builder = client
        .request(method, url)
        .headers(headers(&request.headers)?);
    if let Some(body) = request.body {
        builder = builder.body(body);
    }
    let response = builder.send().await.map_err(|_| HubError::Unreachable)?;
    let status = response.status();
    if status.is_redirection() && status != StatusCode::NOT_MODIFIED {
        return Err(HubError::Unreachable);
    }
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
        .collect();
    let body = response.bytes().await.map_err(|_| HubError::Unreachable)?;
    Ok(HubResponse {
        status: status.as_u16(),
        headers,
        body: body.into(),
    })
}

/// The page's headers without `Origin`, which the Hub would refuse.
fn headers(pairs: &[(String, String)]) -> Result<HeaderMap, HubError> {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| HubError::Invalid)?;
        let value = HeaderValue::from_str(value).map_err(|_| HubError::Invalid)?;
        if name != ORIGIN {
            headers.append(name, value);
        }
    }
    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::super::test_server::{self, header};
    use super::super::Hubs;
    use super::*;

    fn request(base: &str, method: &str, body: Option<&str>) -> HubRequest {
        HubRequest {
            url: format!("{base}/api/activity-start"),
            method: method.into(),
            headers: vec![
                ("Authorization".into(), "Bearer pat_1".into()),
                ("Origin".into(), "tauri://localhost".into()),
            ],
            body: body.map(Into::into),
        }
    }

    async fn send_to(
        answer: &'static str,
        body: Option<&str>,
    ) -> (String, Result<HubResponse, HubError>) {
        let (base, received) = test_server::answering(answer).await;
        let method = if body.is_some() { "POST" } else { "GET" };
        let request = request(&base, method, body);
        let url = Url::parse(&request.url).unwrap();
        let answer = send(&Hubs::new().unwrap().http, url, request).await;
        (received.await.unwrap(), answer)
    }

    #[tokio::test]
    async fn a_request_carries_the_page_headers_without_origin() {
        let answer =
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}";
        let (received, answer) = send_to(answer, Some(r#"{"id":"1001"}"#)).await;

        assert!(received.starts_with("POST /api/activity-start HTTP/1.1\r\n"));
        assert!(received.ends_with(r#"{"id":"1001"}"#));
        assert_eq!(header(&received, "authorization"), Some("Bearer pat_1"));
        assert_eq!(header(&received, "origin"), None);
        assert_eq!(header(&received, "sec-fetch-site"), None);
        let answer = answer.unwrap();
        assert_eq!((answer.status, answer.body.as_slice()), (200, &b"{}"[..]));
        assert_eq!(serde_json::to_value(&answer).unwrap()["body"], "e30=");
        assert!(answer
            .headers
            .contains(&("content-type".into(), "application/json".into())));
    }

    #[tokio::test]
    async fn an_error_status_is_an_answer() {
        let (_, answer) = send_to(
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n",
            None,
        )
        .await;
        assert_eq!(answer.unwrap().status, 401);
    }

    #[tokio::test]
    async fn not_modified_is_an_answer() {
        let (_, answer) = send_to("HTTP/1.1 304 Not Modified\r\n\r\n", None).await;
        assert_eq!(answer.unwrap().status, 304);
    }

    #[tokio::test]
    async fn a_redirect_is_refused() {
        let answer =
            "HTTP/1.1 302 Found\r\nLocation: http://example.com/\r\nContent-Length: 0\r\n\r\n";
        let (_, answer) = send_to(answer, None).await;
        assert_eq!(answer.unwrap_err(), HubError::Unreachable);
    }

    #[tokio::test]
    async fn a_hub_that_is_off_is_unreachable() {
        let request = request(&test_server::closed().await, "GET", None);
        let url = Url::parse(&request.url).unwrap();
        let answer = send(&Hubs::new().unwrap().http, url, request).await;
        assert_eq!(answer.unwrap_err(), HubError::Unreachable);
    }
}

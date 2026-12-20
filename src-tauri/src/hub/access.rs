use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use url::{Origin, Url};

use super::HubError;

/// The origins of the Hubs the user added: scheme, host and port all count.
#[derive(Default)]
pub struct AllowedHubs(Mutex<HashSet<Origin>>);

impl AllowedHubs {
    /// Anything but an `http` or `https` address is left out.
    pub fn add(&self, urls: &[String]) {
        let origins = urls
            .iter()
            .filter_map(|url| Url::parse(url).ok())
            .filter(|url| matches!(url.scheme(), "http" | "https"))
            .map(|url| url.origin());
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(origins);
    }

    /// The parsed address, when it is on one of these Hubs; `ws` counts as `http`, `wss` as `https`.
    pub fn check(&self, address: &str) -> Result<Url, HubError> {
        let url = Url::parse(address).map_err(|_| HubError::Invalid)?;
        let mut page = url.clone();
        let web_scheme = match url.scheme() {
            "ws" => Some("http"),
            "wss" => Some("https"),
            _ => None,
        };
        if let Some(scheme) = web_scheme {
            page.set_scheme(scheme).map_err(|()| HubError::Invalid)?;
        }
        let allowed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if allowed.contains(&page.origin()) {
            Ok(url)
        } else {
            Err(HubError::NotAllowed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hubs(urls: &[&str]) -> AllowedHubs {
        let allowed = AllowedHubs::default();
        allowed.add(&urls.iter().map(ToString::to_string).collect::<Vec<_>>());
        allowed
    }

    #[test]
    fn only_the_added_origins_are_reachable() {
        let allowed = hubs(&["http://192.168.1.20:8089", "https://hub.example.com"]);
        for (url, ok) in [
            ("http://192.168.1.20:8089/api/status", true),
            ("ws://192.168.1.20:8089/ws?token=t", true),
            ("https://hub.example.com/health", true),
            ("wss://hub.example.com:443/ws", true),
            ("http://192.168.1.21:8089/health", false),
            ("http://192.168.1.20/health", false),
            ("https://192.168.1.20:8089/health", false),
            ("ws://hub.example.com/ws", false),
            ("http://192.168.1.20:8089@example.com/", false),
        ] {
            assert_eq!(allowed.check(url).is_ok(), ok, "{url}");
        }
    }

    #[test]
    fn nothing_is_reachable_before_a_hub_is_added() {
        let allowed = AllowedHubs::default();
        assert_eq!(
            allowed.check("http://localhost:8089/health"),
            Err(HubError::NotAllowed)
        );
    }

    #[test]
    fn a_hub_is_a_web_address() {
        let allowed = hubs(&["file:///", "data:text/plain,a", "not an address"]);
        assert_eq!(
            allowed.check("file:///etc/hosts"),
            Err(HubError::NotAllowed)
        );
        assert_eq!(allowed.check("nonsense"), Err(HubError::Invalid));
    }
}

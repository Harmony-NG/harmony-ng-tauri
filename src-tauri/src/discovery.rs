//! Hubs announced on the local network, found with the core's mDNS discovery (`hng-core`), for the
//! web app's list of Hubs found. Nothing is asked of a Hub found: the user adds it first, which
//! makes it reachable (`hub::hub_allow`).

use std::time::Duration;

use hng_core::hub::{discover, DiscoveredHub};
use serde::Serialize;

use crate::hub::HubError;

/// mDNS has no last answer: the Hubs that answer within this time are listed.
const WAIT: Duration = Duration::from_secs(3);

/// A Hub found, as the web app lists it (app/ui, `FoundHub` in services/hub-scan.svelte.ts).
#[derive(Debug, PartialEq, Serialize)]
pub struct FoundHub {
    url: String,
    host: String,
    name: Option<String>,
    version: Option<String>,
}

impl FoundHub {
    /// Reached by its IPv4 address, the only one a Hub announces; `None` without one.
    fn from_discovered(hub: DiscoveredHub) -> Option<Self> {
        let address = hub.addresses.iter().find(|address| address.is_ipv4())?;
        Some(Self {
            url: format!("http://{address}:{}", hub.port),
            host: address.to_string(),
            name: Some(hub.name).filter(|name| !name.is_empty()),
            version: hub.firmware_version,
        })
    }
}

#[tauri::command]
pub async fn hub_discover() -> Result<Vec<FoundHub>, HubError> {
    let found = tauri::async_runtime::spawn_blocking(|| discover(WAIT))
        .await
        .map_err(|_| HubError::Unreachable)?
        .map_err(|_| HubError::Unreachable)?;
    Ok(found
        .hubs
        .into_iter()
        .filter_map(FoundHub::from_discovered)
        .collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::net::IpAddr;

    use super::*;

    fn hub(addresses: &[&str]) -> DiscoveredHub {
        DiscoveredHub {
            unit_id: Some("20140101120000-000001".into()),
            name: "Living Room".into(),
            instance: "Living Room._harmony-ng._tcp.local.".into(),
            host: "harmony-ng-20140101120000-000001.local.".into(),
            port: 8089,
            addresses: addresses
                .iter()
                .map(|address| address.parse::<IpAddr>().unwrap())
                .collect(),
            firmware_version: Some("4.0.1".into()),
            api_version: Some(2),
            auth: Some(true),
            mqtt: None,
            mqtt_topic: None,
            legacy: None,
            other_txt: BTreeMap::new(),
        }
    }

    #[test]
    fn a_hub_found_is_listed_by_its_ipv4_address() {
        assert_eq!(
            FoundHub::from_discovered(hub(&["fe80::1", "192.168.1.20"])),
            Some(FoundHub {
                url: "http://192.168.1.20:8089".into(),
                host: "192.168.1.20".into(),
                name: Some("Living Room".into()),
                version: Some("4.0.1".into()),
            })
        );
    }

    #[test]
    fn a_hub_without_an_ipv4_address_is_left_out() {
        assert_eq!(FoundHub::from_discovered(hub(&["fe80::1"])), None);
    }

    /// Announces a Hub with the system's Bonjour, as a Hub's own responder does, and finds it over
    /// the network of this computer. Not in CI, whose network may drop multicast:
    /// `cargo test -- --ignored`.
    #[cfg(target_os = "macos")]
    #[tokio::test]
    #[ignore = "needs multicast on the local network"]
    async fn finds_a_hub_announced_on_this_computer() {
        let mut announcer = std::process::Command::new("dns-sd")
            .args(["-R", "Test Hub", "_harmony-ng._tcp", "local", "18089"])
            .args(["id=test-unit", "ver=4.0.1", "api=2", "name=Test Hub"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("dns-sd is part of macOS");
        let found = hub_discover().await;
        announcer.kill().unwrap();
        announcer.wait().unwrap();

        let found = found.unwrap();
        let hub = found
            .iter()
            .find(|hub| hub.url.ends_with(":18089"))
            .unwrap_or_else(|| panic!("not found among {found:?}"));
        assert_eq!(hub.name.as_deref(), Some("Test Hub"));
        assert_eq!(hub.version.as_deref(), Some("4.0.1"));
    }
}

//! Hubs announced on the local network, found with the core's mDNS discovery (`hng-core`), for the
//! web app's list of Hubs found. Nothing is asked of a Hub found: the user adds it first, which
//! makes it reachable (`hub::hub_allow`).

use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

use hng_core::hub::{discover, DiscoveredHub};
use if_addrs::{get_if_addrs, IfAddr, Ifv4Addr};
use serde::Serialize;
use tauri::AppHandle;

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
    /// Reached by an IPv4 address, the only kind a Hub announces; `None` without one. `networks` are
    /// those of this computer.
    fn from_discovered(hub: DiscoveredHub, networks: &[Ifv4Addr]) -> Option<Self> {
        let address = best_address(&hub.addresses, networks)?;
        Some(Self {
            url: format!("http://{address}:{}", hub.port),
            host: address.to_string(),
            name: Some(hub.name).filter(|name| !name.is_empty()),
            version: hub.firmware_version,
        })
    }
}

/// A Hub may announce several addresses, such as the one of its USB port: one on a network of this
/// computer comes first, a link-local one too (a cable between the two, without DHCP). Among those
/// left, one that only works on a single link or machine comes last.
fn best_address(addresses: &[IpAddr], networks: &[Ifv4Addr]) -> Option<Ipv4Addr> {
    addresses
        .iter()
        .filter_map(|address| match address {
            IpAddr::V4(address) => Some(*address),
            IpAddr::V6(_) => None,
        })
        .min_by_key(|address| {
            let near = networks
                .iter()
                .any(|own| *address & own.netmask == own.ip & own.netmask);
            (!near, address.is_link_local() || address.is_loopback())
        })
}

/// Without the loopback one, which a Hub is never on. None when the system does not tell them: the
/// choice then does without.
fn own_networks() -> Vec<Ifv4Addr> {
    get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|interface| !interface.is_loopback())
        .filter_map(|interface| match interface.addr {
            IfAddr::V4(address) => Some(address),
            IfAddr::V6(_) => None,
        })
        .collect()
}

#[tauri::command]
pub async fn hub_discover(app: AppHandle) -> Result<Vec<FoundHub>, HubError> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "android")]
        let _lock = crate::android::MulticastLock::acquire(app);
        #[cfg(not(target_os = "android"))]
        drop(app);
        find()
    })
    .await
    .map_err(|_| HubError::Unreachable)?
}

/// Takes the whole of [`WAIT`].
fn find() -> Result<Vec<FoundHub>, HubError> {
    let found = discover(WAIT).map_err(|_| HubError::Unreachable)?;
    let networks = own_networks();
    Ok(found
        .hubs
        .into_iter()
        .filter_map(|hub| FoundHub::from_discovered(hub, &networks))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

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
            FoundHub::from_discovered(hub(&["fe80::1", "192.168.1.20"]), &[]),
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
        assert_eq!(FoundHub::from_discovered(hub(&["fe80::1"]), &[]), None);
    }

    #[test]
    fn a_hub_with_several_addresses_is_listed_by_the_one_this_computer_reaches() {
        let own = |ip: [u8; 4], netmask: [u8; 4]| Ifv4Addr {
            ip: ip.into(),
            netmask: netmask.into(),
            prefixlen: 0,
            broadcast: None,
        };
        let networks = [
            own([192, 168, 1, 7], [255, 255, 255, 0]),
            own([169, 254, 8, 9], [255, 255, 0, 0]),
        ];
        for (addresses, best) in [
            (
                vec!["10.0.0.5", "169.254.3.4", "192.168.1.20"],
                "192.168.1.20",
            ),
            (vec!["127.0.0.1", "192.168.1.20"], "192.168.1.20"),
            // A cable without DHCP, next to a network of the Hub's own.
            (vec!["10.0.0.5", "169.254.3.4"], "169.254.3.4"),
            (vec!["127.0.0.1", "10.0.0.5"], "10.0.0.5"),
            (vec!["127.0.0.1"], "127.0.0.1"),
        ] {
            assert_eq!(
                best_address(&hub(&addresses).addresses, &networks),
                Some(best.parse().unwrap())
            );
        }
    }

    /// Announces a Hub with the system's Bonjour, as a Hub's own responder does, and finds it over
    /// the network of this computer. Not in CI, whose network may drop multicast:
    /// `cargo test -- --ignored`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "needs multicast on the local network"]
    fn finds_a_hub_announced_on_this_computer() {
        let mut announcer = std::process::Command::new("dns-sd")
            .args(["-R", "Test Hub", "_harmony-ng._tcp", "local", "18089"])
            .args(["id=test-unit", "ver=4.0.1", "api=2", "name=Test Hub"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("dns-sd is part of macOS");
        let found = find();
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

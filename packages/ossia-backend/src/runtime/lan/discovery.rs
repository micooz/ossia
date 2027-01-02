//! Announce the current private addresses without exposing a stable library identifier.
use crate::Runtime;
use mdns_sd::{ServiceDaemon, ServiceInfo};
use std::{net::Ipv4Addr, sync::Arc, time::Duration};

pub(crate) async fn advertise(
    runtime: Arc<Runtime>,
    port: u16,
    mut stop: tokio::sync::watch::Receiver<bool>,
) {
    let Some(lan) = runtime.lan.get() else { return };
    let Ok(daemon) = ServiceDaemon::new() else {
        crate::diagnostics::event("warn", "lan.discovery.unavailable", serde_json::json!({}));
        // Transfers via a manually entered address still need idle cleanup.
        loop {
            tokio::select! {
                _ = stop.changed() => return,
                _ = tokio::time::sleep(Duration::from_secs(2)) => {
                    lan.state.lock().unwrap().copies.reap(super::now());
                }
            }
        }
    };
    let host = format!("ossia-{}.local.", uuid::Uuid::new_v4().simple());
    let mut published: Option<(String, String, String)> = None;
    loop {
        lan.state.lock().unwrap().copies.reap(super::now());
        let addresses = runtime
            .web_access()
            .allowed_hosts
            .iter()
            .filter_map(|s| s.parse::<Ipv4Addr>().ok())
            .filter(|ip| ip.is_private())
            .map(|ip| ip.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let name = lan.name();
        if !published
            .as_ref()
            .is_some_and(|(n, a, _)| n == &name && a == &addresses)
        {
            if let Some((_, _, full)) = published.take() {
                let _ = daemon.unregister(&full);
            }
            if !addresses.is_empty() {
                match ServiceInfo::new(
                    "_ossia._tcp.local.",
                    &name,
                    &host,
                    addresses.as_str(),
                    port,
                    None,
                )
                .and_then(|info| {
                    let full = info.get_fullname().to_owned();
                    daemon.register(info)?;
                    Ok(full)
                }) {
                    Ok(full) => published = Some((name, addresses, full)),
                    Err(_) => crate::diagnostics::event(
                        "warn",
                        "lan.discovery.failed",
                        serde_json::json!({}),
                    ),
                }
            }
        }
        tokio::select! {
            _=stop.changed()=>break,
            _=tokio::time::sleep(Duration::from_secs(2))=>{}
        }
    }
    if let Some((_, _, full)) = published {
        let _ = daemon.unregister(&full);
    }
    let _ = daemon.shutdown();
}

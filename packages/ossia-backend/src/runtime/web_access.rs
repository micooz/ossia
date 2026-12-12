use crate::*;
use serde_json::json;
use std::{collections::BTreeSet, net::Ipv4Addr, sync::Arc, time::Duration};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct WebAccess {
    pub(crate) base_url: String,
    pub(crate) browser_url: String,
    pub(crate) allowed_hosts: Vec<String>,
}

impl WebAccess {
    pub(crate) fn fixed(base_url: String) -> Self {
        let allowed_hosts = base_url
            .parse::<axum::http::Uri>()
            .ok()
            .and_then(|uri| uri.host().map(normalized_host))
            .into_iter()
            .collect();
        Self {
            browser_url: base_url.clone(),
            base_url,
            allowed_hosts,
        }
    }
}

pub(super) fn configured_listen(explicit: Option<Ipv4Addr>, lan_access: bool) -> Ipv4Addr {
    explicit.unwrap_or(if lan_access {
        Ipv4Addr::UNSPECIFIED
    } else {
        Ipv4Addr::LOCALHOST
    })
}

fn advertisable_lan_ipv4(address: Ipv4Addr) -> bool {
    !address.is_loopback()
        && !address.is_link_local()
        && !address.is_unspecified()
        && !address.is_broadcast()
        && !address.is_multicast()
}

pub(super) fn local_ipv4_addresses() -> Result<Vec<Ipv4Addr>> {
    let mut addresses = if_addrs::get_if_addrs()
        .map_err(storage)?
        .into_iter()
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(address) if advertisable_lan_ipv4(address.ip) => {
                Some((interface.name, address.ip))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    addresses
        .sort_by_key(|(name, address)| (network_interface_rank(name, *address), address.octets()));
    let mut seen = BTreeSet::new();
    addresses.retain(|(_, address)| seen.insert(*address));
    Ok(addresses.into_iter().map(|(_, address)| address).collect())
}

fn network_interface_rank(name: &str, address: Ipv4Addr) -> u8 {
    let name = name.to_ascii_lowercase();
    if ["utun", "tun", "tap", "tailscale", "wg", "vpn"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
    {
        3
    } else if name.starts_with("en")
        || name.starts_with("eth")
        || name.starts_with("wlan")
        || name.contains("wi-fi")
        || name.contains("ethernet")
    {
        0
    } else if address.is_private() {
        1
    } else {
        2
    }
}

fn normalized_host(host: &str) -> String {
    host.trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase()
}

fn loopback_host(host: &str) -> bool {
    host == "localhost"
        || host == "::1"
        || host
            .parse::<Ipv4Addr>()
            .is_ok_and(|address| address.is_loopback())
}

fn public_origin(url: &str, port: u16) -> Result<(String, String)> {
    let uri: axum::http::Uri = url.parse().map_err(|_| invalid("invalid public URL"))?;
    if uri.scheme_str() != Some("http")
        || uri.port_u16() != Some(port)
        || uri.path() != "/"
        || uri.query().is_some()
        || url.ends_with('/')
    {
        return Err(invalid(
            "public URL must be an explicit HTTP origin with the backend port and no path",
        ));
    }
    let host = uri
        .host()
        .ok_or_else(|| invalid("public URL has no host"))?;
    Ok((url.to_string(), normalized_host(host)))
}

pub(super) fn resolve_web_access(
    listen: Ipv4Addr,
    public_url: Option<&str>,
    local: &[Ipv4Addr],
    port: u16,
) -> Result<WebAccess> {
    if listen.is_loopback() && public_url.is_some() {
        return Err(invalid("public URL requires a non-loopback listen address"));
    }
    let mut hosts = BTreeSet::from([
        "127.0.0.1".to_string(),
        "::1".to_string(),
        "localhost".to_string(),
    ]);
    let (base_url, public_host) = if let Some(url) = public_url {
        let (url, host) = public_origin(url, port)?;
        if loopback_host(&host) {
            return Err(invalid("public URL must not advertise a loopback host"));
        }
        (url, Some(host))
    } else if listen.is_loopback() {
        (format!("http://localhost:{port}"), None)
    } else if listen.is_unspecified() {
        let base_url = local
            .iter()
            .copied()
            .find(|address| advertisable_lan_ipv4(*address))
            .map_or_else(
                || format!("http://localhost:{port}"),
                |address| format!("http://{address}:{port}"),
            );
        (base_url, None)
    } else {
        (format!("http://{listen}:{port}"), None)
    };
    if let Some(host) = &public_host {
        hosts.insert(host.clone());
    }
    if !listen.is_loopback() {
        for address in local
            .iter()
            .filter(|address| advertisable_lan_ipv4(**address))
        {
            hosts.insert(address.to_string());
        }
        if !listen.is_unspecified() {
            hosts.insert(listen.to_string());
        }
    }
    // A local tab must stay connected to receive address changes over SSE.
    let browser_url = if listen.is_unspecified() && public_url.is_none() {
        format!("http://localhost:{port}")
    } else {
        base_url.clone()
    };
    Ok(WebAccess {
        browser_url,
        base_url,
        allowed_hosts: hosts.into_iter().collect(),
    })
}

async fn refresh_lan(
    runtime: &Runtime,
    discovery: &mut ipc::Discovery,
    port: u16,
    public_url: Option<&str>,
    local: &[Ipv4Addr],
) -> Result<()> {
    let next = resolve_web_access(Ipv4Addr::UNSPECIFIED, public_url, local, port)?;
    let needs_publish = discovery.runtime.web_base_url != next.base_url;
    runtime.update_web_access(next);
    // Retry a failed publication even if the interfaces have stopped changing.
    if needs_publish {
        let updated = ipc::Discovery {
            runtime: runtime.info(),
            endpoint: discovery.endpoint.clone(),
        };
        let home = runtime.library.home().to_owned();
        *discovery = tokio::task::spawn_blocking(move || {
            ipc::publish_discovery(&home, &updated)?;
            Ok::<_, AppError>(updated)
        })
        .await
        .map_err(storage)??;
    }
    Ok(())
}

pub(super) async fn watch_lan(
    runtime: Arc<Runtime>,
    mut discovery: ipc::Discovery,
    port: u16,
    public_url: Option<String>,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) {
    loop {
        tokio::select! {
            _ = shutdown.changed() => return,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
        }
        let result = async {
            let local = tokio::task::spawn_blocking(local_ipv4_addresses)
                .await
                .map_err(storage)??;
            refresh_lan(
                &runtime,
                &mut discovery,
                port,
                public_url.as_deref(),
                &local,
            )
            .await
        }
        .await;
        if let Err(error) = result {
            crate::diagnostics::event(
                "warn",
                "backend.lan_refresh_failed",
                json!({"errorCode":error.code}),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/runtime/web_access.rs"]
mod tests;

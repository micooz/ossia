use super::*;

#[path = "../common/mod.rs"]
mod common;

#[test]
fn lan_access_prefers_the_first_private_address() {
    let access = resolve_web_access(
        Ipv4Addr::UNSPECIFIED,
        None,
        &[Ipv4Addr::new(192, 168, 1, 20), Ipv4Addr::new(10, 0, 0, 4)],
        3211,
    )
    .unwrap();
    assert_eq!(configured_listen(None, true), Ipv4Addr::UNSPECIFIED);
    assert_eq!(access.base_url, "http://192.168.1.20:3211");
    assert!(access.allowed_hosts.contains(&"192.168.1.20".into()));
    assert!(access.allowed_hosts.contains(&"10.0.0.4".into()));
}

#[test]
fn physical_interfaces_rank_before_vpn_interfaces() {
    assert!(network_interface_rank("en0", None) < network_interface_rank("utun4", None));
    assert!(network_interface_rank("Wi-Fi", None) < network_interface_rank("bridge100", None));
    assert!(network_interface_rank("以太网", None) < network_interface_rank("vEthernet", None));
}

#[test]
fn windows_lan_prefers_wlan_over_wsl_and_mihomo() {
    let wlan = Ipv4Addr::new(192, 168, 0, 100);
    let wsl = Ipv4Addr::new(172, 24, 240, 1);
    let tunnel = Ipv4Addr::new(198, 18, 0, 1);
    for (physical, virtual_nic) in [(Some(true), Some(false)), (None, None)] {
        let local = ranked_ipv4_addresses(vec![
            (
                network_interface_rank("vEthernet (WSL (Hyper-V firewall))", virtual_nic),
                wsl,
            ),
            (network_interface_rank("Mihomo", virtual_nic), tunnel),
            (network_interface_rank("WLAN", physical), wlan),
        ]);
        let access = resolve_web_access(Ipv4Addr::UNSPECIFIED, None, &local, 3212).unwrap();
        assert_eq!(access.base_url, "http://192.168.0.100:3212");
        assert!(access.allowed_hosts.contains(&wsl.to_string()));
        assert!(access.allowed_hosts.contains(&tunnel.to_string()));
    }
}

#[test]
fn hardware_flag_takes_precedence_over_interface_alias_and_address() {
    let lan = Ipv4Addr::new(172, 20, 0, 10);
    let vpn = Ipv4Addr::new(10, 0, 0, 1);
    let local = ranked_ipv4_addresses(vec![
        (network_interface_rank("Ethernet 2", Some(false)), vpn),
        (network_interface_rank("办公室", Some(true)), lan),
    ]);
    assert_eq!(local, [lan, vpn]);
    let access = resolve_web_access(Ipv4Addr::UNSPECIFIED, None, &local[1..], 3212).unwrap();
    assert_eq!(access.base_url, "http://10.0.0.1:3212");
}

#[test]
fn lan_access_skips_link_local_addresses() {
    let link_local = Ipv4Addr::new(169, 254, 149, 186);
    let private = Ipv4Addr::new(192, 168, 1, 20);
    assert!(!advertisable_lan_ipv4(link_local));

    let access =
        resolve_web_access(Ipv4Addr::UNSPECIFIED, None, &[link_local, private], 3211).unwrap();
    assert_eq!(access.base_url, "http://192.168.1.20:3211");
    assert!(!access.allowed_hosts.contains(&link_local.to_string()));
}

#[test]
fn lan_access_without_a_lan_address_uses_loopback() {
    assert_eq!(
        resolve_web_access(Ipv4Addr::UNSPECIFIED, None, &[], 3211)
            .unwrap()
            .base_url,
        "http://localhost:3211"
    );
    assert_eq!(
        resolve_web_access(
            Ipv4Addr::UNSPECIFIED,
            None,
            &[Ipv4Addr::new(169, 254, 149, 186)],
            3211,
        )
        .unwrap()
        .base_url,
        "http://localhost:3211"
    );
}

#[test]
fn invalid_public_urls_fail() {
    assert!(resolve_web_access(
        Ipv4Addr::LOCALHOST,
        Some("http://example.test:3211"),
        &[],
        3211,
    )
    .is_err());
    assert!(resolve_web_access(
        Ipv4Addr::UNSPECIFIED,
        Some("http://example.test:9"),
        &[Ipv4Addr::new(192, 168, 1, 20)],
        3211,
    )
    .is_err());
}

#[tokio::test]
async fn lan_change_updates_running_server() {
    let root = tempfile::tempdir().unwrap();
    let library = ossia_library::Library::open(root.path()).unwrap();
    std::fs::create_dir(library.home().join("run")).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let old = Ipv4Addr::new(192, 168, 1, 20);
    let new = Ipv4Addr::new(10, 0, 0, 4);
    let access = resolve_web_access(Ipv4Addr::UNSPECIFIED, None, &[old], port).unwrap();
    let runtime = Runtime::with_web_access(library, Arc::new(common::Engine::default()), access);
    let mut discovery = ipc::Discovery {
        runtime: runtime.info(),
        endpoint: "test".into(),
    };
    let instance = discovery.runtime.instance_id.clone();
    assert_eq!(
        ipc::dispatch(&runtime, "management-service-url", json!({})).unwrap(),
        format!("http://{old}:{port}")
    );
    ipc::publish_discovery(runtime.library.home(), &discovery).unwrap();
    let app = http::router(runtime.clone(), None, None);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = reqwest::Client::new();
    let library_instance = || async {
        client
            .get(format!("http://127.0.0.1:{port}/api/v1/library/instance"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json::<serde_json::Value>()
            .await
            .unwrap()
    };
    let request = |host, origin| {
        client
            .get(format!("http://127.0.0.1:{port}/api/v1/status"))
            .header("Host", format!("{host}:{port}"))
            .header("Origin", format!("http://{origin}:{port}"))
            .send()
    };
    assert_eq!(request(old, old).await.unwrap().status(), 200);
    let cursor = runtime.event_seq();
    refresh_lan(&runtime, &mut discovery, port, None, &[old, new])
        .await
        .unwrap();
    assert_eq!(request(new, new).await.unwrap().status(), 200);
    assert_eq!(runtime.event_seq(), cursor);
    refresh_lan(&runtime, &mut discovery, port, None, &[new])
        .await
        .unwrap();
    refresh_lan(&runtime, &mut discovery, port, None, &[new])
        .await
        .unwrap();
    let events = runtime.events(None, &instance, cursor).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].r#type, "web-access-changed");
    assert!(events[0].document_id.is_none());
    let updated = ipc::read_discovery(runtime.library.home()).unwrap().runtime;
    assert_eq!(updated.instance_id, instance);
    assert_eq!(
        ipc::dispatch(&runtime, "management-service-url", json!({})).unwrap(),
        updated.web_base_url
    );
    assert_eq!(updated.web_base_url, format!("http://{new}:{port}"));
    assert_eq!(
        ipc::dispatch(&runtime, "handshake", json!({})).unwrap()["webBaseUrl"],
        updated.web_base_url
    );
    let status: AgentStatus = request(new, new)
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status.runtime.web_base_url, updated.web_base_url);
    assert_eq!(
        library_instance().await,
        json!({"instanceId": instance, "webBaseUrl": updated.web_base_url})
    );
    assert_eq!(request(old, new).await.unwrap().status(), 403);
    assert_eq!(request(new, old).await.unwrap().status(), 403);
    refresh_lan(&runtime, &mut discovery, port, None, &[])
        .await
        .unwrap();
    assert_eq!(
        runtime.info().web_base_url,
        format!("http://localhost:{port}")
    );
    assert_eq!(
        library_instance().await["webBaseUrl"],
        runtime.info().web_base_url
    );
    assert_eq!(request(new, new).await.unwrap().status(), 403);
    assert_eq!(
        request(Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST)
            .await
            .unwrap()
            .status(),
        200
    );
    server.abort();
}

#[tokio::test]
async fn management_links_follow_lan_changes_without_ending_the_edit() {
    let f = common::Fixture::new(false).await;
    let id = f.doc.document_id;
    let edit = f.begin();
    let args = json!({"documentId": id});
    let score_url = || ipc::dispatch(&f.runtime, "management-score-url", args.clone()).unwrap();
    let mut discovery = ipc::Discovery {
        runtime: f.runtime.info(),
        endpoint: "test".into(),
    };
    let address = Ipv4Addr::new(10, 0, 0, 5);
    let expected = format!("http://{address}:3211/scores?documentId={id}");

    // A publication failure must not leave the live server on an obsolete address.
    assert!(
        refresh_lan(&f.runtime, &mut discovery, 3211, None, &[address])
            .await
            .is_err()
    );
    assert_eq!(f.runtime.agent_context(id).unwrap().document.url, expected);
    std::fs::create_dir(f.runtime.library.home().join("run")).unwrap();
    refresh_lan(&f.runtime, &mut discovery, 3211, None, &[address])
        .await
        .unwrap();
    assert_eq!(
        ipc::read_discovery(f.runtime.library.home())
            .unwrap()
            .runtime
            .web_base_url,
        "http://10.0.0.5:3211"
    );
    assert_eq!(score_url(), expected);
    refresh_lan(&f.runtime, &mut discovery, 3211, None, &[])
        .await
        .unwrap();
    assert_eq!(
        score_url(),
        format!("http://localhost:3211/scores?documentId={id}")
    );
    assert_eq!(
        ipc::dispatch(&f.runtime, "management-service-url", json!({})).unwrap(),
        "http://localhost:3211"
    );
    assert_eq!(
        f.runtime.library.get_edit(edit.edit_id).unwrap().status,
        edit.status
    );
    f.finish().await;
}

#[tokio::test]
async fn public_origin_stays_fixed_while_interface_hosts_change() {
    let root = tempfile::tempdir().unwrap();
    let library = ossia_library::Library::open(root.path()).unwrap();
    let public = "http://ossia.test:3211";
    let old = Ipv4Addr::new(192, 168, 1, 20);
    let new = Ipv4Addr::new(10, 0, 0, 4);
    let access = resolve_web_access(Ipv4Addr::UNSPECIFIED, Some(public), &[old], 3211).unwrap();
    let runtime = Runtime::with_web_access(library, Arc::new(common::Engine::default()), access);
    let mut discovery = ipc::Discovery {
        runtime: runtime.info(),
        endpoint: "test".into(),
    };
    refresh_lan(&runtime, &mut discovery, 3211, Some(public), &[new])
        .await
        .unwrap();
    assert_eq!(runtime.info().web_base_url, public);
    assert_eq!(runtime.event_seq(), 0);
    let access = runtime.web_access();
    assert!(access.allowed_hosts.contains(&"ossia.test".to_string()));
    assert!(access.allowed_hosts.contains(&new.to_string()));
    assert!(!access.allowed_hosts.contains(&old.to_string()));
}

#[tokio::test]
async fn watcher_replaces_stale_address_and_stops_with_server() {
    let root = tempfile::tempdir().unwrap();
    let library = ossia_library::Library::open(root.path()).unwrap();
    std::fs::create_dir(library.home().join("run")).unwrap();
    let stale = "http://stale.invalid:3211";
    let runtime = Runtime::new(library, Arc::new(common::Engine::default()), stale.into());
    let discovery = ipc::Discovery {
        runtime: runtime.info(),
        endpoint: "test".into(),
    };
    ipc::publish_discovery(runtime.library.home(), &discovery).unwrap();
    let (stop, shutdown) = tokio::sync::watch::channel(false);
    let changed = runtime.changed.notified();
    tokio::pin!(changed);
    changed.as_mut().enable();
    let watcher = tokio::spawn(watch_lan(runtime.clone(), discovery, 3211, None, shutdown));
    tokio::time::timeout(Duration::from_secs(10), changed)
        .await
        .unwrap();
    stop.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(5), watcher)
        .await
        .unwrap()
        .unwrap();
    let published = ipc::read_discovery(runtime.library.home()).unwrap().runtime;
    assert_ne!(published.web_base_url, stale);
    assert_eq!(published.web_base_url, runtime.info().web_base_url);
}

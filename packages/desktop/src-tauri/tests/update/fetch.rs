use super::*;
use std::{io::Read, net::TcpListener, process::Command};

#[test]
fn update_client_uses_https_proxy_for_connect_and_socks() {
    const PROBE: &str = "OSSIA_TEST_UPDATE_PROXY";
    if std::env::var_os(PROBE).is_some() {
        let _ = client()
            .unwrap()
            .get("https://update-test.invalid")
            .timeout(Duration::from_secs(3))
            .send();
        return;
    }

    // Isolate proxy environment changes from other concurrent network tests.
    for (scheme, expected) in [
        (
            "http",
            b"CONNECT update-test.invalid:443 HTTP/1.1".as_slice(),
        ),
        ("socks5h", &[5, 1, 0]),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "update::fetch::tests::update_client_uses_https_proxy_for_connect_and_socks",
            ])
            .env(PROBE, "1")
            .env("NO_PROXY", "localhost")
            .env(
                "HTTPS_PROXY",
                format!("{scheme}://{}", listener.local_addr().unwrap()),
            )
            .spawn()
            .unwrap();
        let mut bytes = vec![0; expected.len()];
        loop {
            match listener.accept() {
                Ok((mut socket, _)) => {
                    socket
                        .set_read_timeout(Some(Duration::from_secs(3)))
                        .unwrap();
                    socket.read_exact(&mut bytes).unwrap();
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(
                        child.try_wait().unwrap().is_none(),
                        "{scheme} proxy was not used"
                    );
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => panic!("{e}"),
            }
        }
        assert!(child.wait().unwrap().success());
        assert_eq!(bytes, expected);
    }
}

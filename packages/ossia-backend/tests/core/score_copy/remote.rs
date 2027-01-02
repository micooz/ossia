use super::*;

#[test]
fn origin_must_be_a_private_https_socket_address() {
    for ip in ["192.168.1.1", "172.31.255.254", "10.0.0.1"] {
        assert_eq!(
            address(&format!("https://{ip}:4050/"))
                .unwrap()
                .ip()
                .to_string(),
            ip
        );
    }
    for host in [
        "127.0.0.1:8443",
        "localhost:8443",
        "[::1]:8443",
        "192.168.1.1",
        "172.32.0.1:8443",
        "169.254.1.1:1234",
        "user@example.com:80",
        "192.168.1.1:0",
        "10.0.0.1:123/path",
        "10.0.0.1:321?x",
        "10.0.0.1:321#x",
    ] {
        assert!(address(&format!("https://{host}")).is_err(), "{host}");
    }
    assert!(address("http://10.0.0.1:123").is_err());
    assert!(Remote::new("https://10.0.0.1:123", "").is_err());
}

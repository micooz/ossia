use super::*;
use ossia_types::DocumentId;
use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener},
    thread,
};

/// A loopback-only HTTP fixture. No exception in the production URL parser.
fn respond(reply: String) -> (Link, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let SocketAddr::V4(address) = listener.local_addr().unwrap() else {
        unreachable!()
    };
    let server = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut request = String::new();
        let mut reader = BufReader::new(&socket);
        while !request.ends_with("\r\n\r\n") {
            assert!(reader.read_line(&mut request).unwrap() > 0);
        }
        write!(socket, "HTTP/1.1 {reply}").unwrap();
        request
    });
    (
        Link(Target::Desktop(address, DocumentId::new(), None)),
        server,
    )
}

fn ok(body: impl std::fmt::Display) -> String {
    format!("200 OK\r\nConnection: close\r\n\r\n{body}")
}

#[test]
fn identity_probe_never_sends_the_private_document_or_saved_library_id() {
    let library = Uuid::new_v4();
    for expected in [None, Some(library), Some(Uuid::new_v4())] {
        let (link, server) = respond(ok(serde_json::json!({"libraryId": library})));
        let mut link = link.with_identity(Uuid::new_v4());
        let result = link.resolve(expected);
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /api/v1/library/identity HTTP/1.1\r\n"));
        assert!(!request.contains(&link.document_id().unwrap().to_string()));
        assert!(!request.to_ascii_lowercase().contains(LIBRARY_HEADER));
        if expected.is_some_and(|id| id != library) {
            assert_eq!(result, Err(Error::SourceChanged));
            assert_eq!(link.library_id(), None);
            assert_eq!(link.snapshot().unwrap_err(), Error::SourceChanged);
        } else {
            result.unwrap();
            assert_eq!(link.library_id(), Some(library));
        }
    }
}

#[test]
fn identity_requires_a_nonempty_uuid_and_rejects_old_or_redirecting_hosts() {
    for (reply, error) in [
        (
            "404 Not Found\r\nContent-Length: 0\r\n\r\n".into(),
            Error::Incompatible,
        ),
        (
            "302 Found\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n".into(),
            Error::Corrupt,
        ),
        (ok("{}"), Error::Corrupt),
        (
            ok(serde_json::json!({"libraryId": Uuid::nil()})),
            Error::Corrupt,
        ),
        (
            ok(serde_json::json!({"libraryId": "not-a-uuid"})),
            Error::Corrupt,
        ),
    ] {
        let (mut link, server) = respond(reply);
        assert_eq!(link.resolve(None), Err(error));
        server.join().unwrap();
        assert_eq!(link.library_id(), None);
    }
}

#[test]
fn a_stopped_lan_service_is_unavailable_and_public_links_need_no_lan_probe() {
    let (mut link, server) = respond(ok(serde_json::json!({"libraryId": Uuid::new_v4()})));
    link.resolve(None).unwrap();
    server.join().unwrap();
    assert_eq!(link.resolve(link.library_id()), Err(Error::Unavailable));
    assert_eq!(link.library_id(), None);
    let mut public = Link::parse("https://ossia.apporz.com/scores/example/").unwrap();
    public.resolve(None).unwrap();
    assert_eq!(public.library_id(), None);
    assert_eq!(
        public.resolve(Some(Uuid::new_v4())),
        Err(Error::SourceChanged)
    );
}

#[test]
fn every_private_download_requires_the_server_to_confirm_the_same_library() {
    let library = Uuid::new_v4();
    let private_header = format!("{LIBRARY_HEADER}: {library}\r\n");
    for (status, headers, expected) in [
        ("200 OK", private_header.clone(), Ok(b"ok".to_vec())),
        ("409 Conflict", String::new(), Err(Error::SourceChanged)),
        (
            "400 Bad Request",
            private_header.clone(),
            Err(Error::Rejected),
        ),
        (
            "413 Payload Too Large",
            private_header.clone(),
            Err(Error::Rejected),
        ),
        ("400 Bad Request", String::new(), Err(Error::SourceChanged)),
        (
            "500 Internal Server Error",
            private_header.clone(),
            Err(Error::Corrupt),
        ),
        ("200 OK", String::new(), Err(Error::SourceChanged)),
        (
            "200 OK",
            format!("{LIBRARY_HEADER}: {}\r\n", Uuid::new_v4()),
            Err(Error::SourceChanged),
        ),
        (
            "200 OK",
            private_header.repeat(2),
            Err(Error::SourceChanged),
        ),
    ] {
        let (link, server) = respond(format!("{status}\r\n{headers}Content-Length: 2\r\n\r\nok"));
        let link = link.with_identity(library);
        let get = link.requests(Duration::from_secs(5)).unwrap();
        assert_eq!(get(link.url(), 2), expected);
        let request = server.join().unwrap();
        assert!(request.to_ascii_lowercase().contains(&private_header));
    }
}

#[test]
fn network_caps_announced_and_unannounced_bodies() {
    for reply in [
        "200 OK\r\nContent-Length: 6\r\n\r\n123456",
        "200 OK\r\nConnection: close\r\n\r\n123456",
    ] {
        let (link, server) = respond(reply.into());
        let result = get(
            &client().unwrap(),
            Scope::Website,
            link.url(),
            5,
            Instant::now() + Duration::from_secs(5),
        );
        let request = server.join().unwrap();
        assert!(!request.to_ascii_lowercase().contains(LIBRARY_HEADER));
        assert_eq!(result, Err(Error::Corrupt));
    }
}

#[test]
fn historical_marks_are_read_only_and_bound_to_library_render_and_head() {
    let library = Uuid::new_v4();
    let client = Uuid::new_v4();
    let head = ossia_types::VersionId::new();
    let key = ossia_types::ContentHash::of(b"page");
    let mut snapshot = crate::marks::tests::snapshot(Default::default(), None);
    snapshot.head_version_id = Some(head);
    let body = serde_json::to_string(&snapshot).unwrap();
    let headers = format!("{LIBRARY_HEADER}: {library}\r\n");
    for (status, header, body, expected) in [
        ("200 OK", headers.clone(), body.clone(), Ok(true)),
        (
            "200 OK",
            headers.clone(),
            body.replace(&head.to_string(), &Uuid::new_v4().to_string()),
            Err(Error::VersionChanged),
        ),
        (
            "200 OK",
            headers.clone(),
            body.replace(
                key.as_str(),
                ossia_types::ContentHash::of(b"other").as_str(),
            ),
            Err(Error::VersionChanged),
        ),
        ("404 Not Found", headers.clone(), String::new(), Ok(false)),
        ("409 Conflict", headers, String::new(), Ok(false)),
        (
            "409 Conflict",
            format!("{LIBRARY_HEADER}: {}\r\n", Uuid::new_v4()),
            String::new(),
            Err(Error::SourceChanged),
        ),
        (
            "404 Not Found",
            String::new(),
            String::new(),
            Err(Error::SourceChanged),
        ),
    ] {
        let (link, server) = respond(format!(
            "{status}\r\n{header}Connection: close\r\n\r\n{body}"
        ));
        let result = link
            .with_identity(library)
            .version_marks(&key, head, client);
        let request = server.join().unwrap();
        assert!(request.starts_with("GET "));
        assert!(request.contains(&format!("/marks/{key}/{client}/{head} HTTP/")));
        assert_eq!(result.map(|s| s.is_some()), expected);
    }
}

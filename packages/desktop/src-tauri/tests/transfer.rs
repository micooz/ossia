use super::*;

#[tokio::test]
#[ignore = "requires OSSIA_TEST_DOWNLOAD_URL, OSSIA_TEST_DOWNLOAD_SIZE and OSSIA_TEST_DOWNLOAD_SHA256"]
async fn measure_download() {
    let home = tempfile::tempdir().unwrap();
    let url = std::env::var("OSSIA_TEST_DOWNLOAD_URL").unwrap();
    let hash = std::env::var("OSSIA_TEST_DOWNLOAD_SHA256").unwrap();
    let size = std::env::var("OSSIA_TEST_DOWNLOAD_SIZE")
        .unwrap()
        .parse()
        .unwrap();
    let asset = Asset {
        kind: "model",
        tool: "transfer",
        home: home.path(),
        size,
        hash: &hash,
    };
    let client = reqwest::Client::builder()
        .read_timeout(Duration::from_secs(30))
        .build()
        .unwrap();
    let start = std::time::Instant::now();
    let mut last = 0;
    let mut next = 0;
    let client = &client;
    let url = url.as_str();
    asset
        .receive(
            |range| async move {
                let range = range.filter(|_| std::env::var_os("OSSIA_TEST_SINGLE").is_none());
                let r = ranged(client.get(url), range.as_deref())
                    .send()
                    .await
                    .map_err(network)?;
                eprintln!(
                    "{range:?} {} {:?}",
                    r.status(),
                    r.headers().get("eo-cache-status")
                );
                Ok(r)
            },
            File::create(home.path().join("asset")).unwrap(),
            |n| {
                assert!(n >= last && n <= size);
                last = n;
                if n >= next {
                    eprintln!("{n} bytes at {:?}", start.elapsed());
                    next += 10_000_000;
                }
            },
        )
        .await
        .unwrap();
    assert_eq!(last, size);
    let seconds = start.elapsed().as_secs_f64();
    eprintln!(
        "SHA-256 verified. {size} bytes in {seconds:.3}s, {:.3} MB/s",
        size as f64 / seconds / 1e6
    );
}

use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};

async fn server() -> (TcpListener, reqwest::RequestBuilder) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/asset", listener.local_addr().unwrap());
    let request = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap()
        .get(url);
    (listener, request)
}

async fn accept(listener: &TcpListener) -> (TcpStream, Option<String>) {
    let (mut socket, _) = tokio::time::timeout(Duration::from_secs(6), listener.accept())
        .await
        .unwrap()
        .unwrap();
    let mut reader = BufReader::new(&mut socket);
    let mut range = None;
    loop {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).await.unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
            range = Some(value.trim().to_string());
        }
    }
    (socket, range)
}

async fn reply(socket: &mut TcpStream, status: &str, length: usize, body: &[u8]) {
    socket
        .write_all(
            format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .await
        .unwrap();
    socket.write_all(body).await.unwrap();
}

fn asset<'a>(home: &'a tempfile::TempDir, size: u64, hash: &'a str) -> Asset<'a> {
    Asset {
        kind: "model",
        tool: "transfer",
        home: home.path(),
        size,
        hash,
    }
}

#[tokio::test]
async fn concurrent_downloads_of_a_shared_asset_use_independent_files() {
    let home = tempfile::tempdir().unwrap();
    let hash = hex(&Sha256::digest(b"shared"));
    let download = asset(&home, 6, &hash);
    let (listener, request) = server().await;
    let second = request.try_clone().unwrap();
    let mut left = Vec::new();
    let mut right = Vec::new();
    let serve = async {
        // Keep the first request open until both downloads have claimed storage.
        let (mut first, _) = accept(&listener).await;
        let (mut second, _) = accept(&listener).await;
        reply(&mut first, "200 OK", 6, b"shared").await;
        reply(&mut second, "200 OK", 6, b"shared").await;
    };
    let (first, second, ()) = tokio::join!(
        download.download(request, &mut left, |_| {}),
        download.download(second, &mut right, |_| {}),
        serve
    );
    first.unwrap();
    second.unwrap();
    assert_eq!(left, b"shared");
    assert_eq!(right, left);
}

#[tokio::test]
async fn four_concurrent_ranges_cover_an_uneven_file_and_retry_only_the_broken_tail() {
    let (listener, request) = server().await;
    let home = tempfile::tempdir().unwrap();
    let size = 16 * MIB + 7;
    let bytes: Vec<_> = (0..size).map(|n| (n % 251) as u8).collect();
    let hash = hex(&Sha256::digest(&bytes));
    let download = asset(&home, size, &hash);
    let mut output = Vec::new();
    let mut last = 0;
    let serve = async {
        let mut pending = Vec::new();
        for _ in 0..4 {
            let (mut socket, range) = accept(&listener).await;
            let range = range.unwrap();
            let (start, end) = range.split_once('-').unwrap();
            let start = start.parse::<usize>().unwrap();
            let end = end.parse::<usize>().unwrap();
            let body = &bytes[start..=end];
            reply(
                &mut socket,
                &format!("206 Partial Content\r\nContent-Range: bytes {range}/{size}"),
                body.len(),
                &[],
            )
            .await;
            pending.push((socket, start, body));
        }
        // No body completes until all four requests are in flight.
        for (mut socket, start, body) in pending.into_iter().rev() {
            socket
                .write_all(if start == 0 { &body[..100] } else { body })
                .await
                .unwrap();
        }
        let (mut socket, range) = accept(&listener).await;
        let end = size.div_ceil(4) as usize;
        assert_eq!(range, Some(format!("100-{}", end - 1)));
        reply(
            &mut socket,
            &format!(
                "206 Partial Content\r\nContent-Range: bytes 100-{}/{size}",
                end - 1
            ),
            end - 100,
            &bytes[100..end],
        )
        .await;
    };
    let (result, ()) = tokio::join!(
        download.download(request, &mut output, |done| {
            assert!((last..=size).contains(&done));
            last = done;
        }),
        serve
    );
    result.unwrap();
    assert_eq!(output, bytes);
    assert_eq!(last, size);
}

#[tokio::test]
async fn dropped_transfer_resumes_with_fresh_url_and_retries_transient_status() {
    let home = tempfile::tempdir().unwrap();
    let hash = hex(&Sha256::digest(b"abcdef"));
    let download = asset(&home, 6, &hash);
    let (listener, request) = server().await;
    let (send, mut received) = tokio::sync::mpsc::unbounded_channel();
    let serve = async {
        let (mut socket, range) = accept(&listener).await;
        assert!(range.is_none());
        reply(&mut socket, "200 OK", 6, b"abc").await;
        while received.recv().await.unwrap() != 3 {}
    };
    tokio::select! {
        r=download.download(request,io::sink(),|n|send.send(n).unwrap())=>panic!("premature result {r:?}"),
        _=serve=>{}
    }
    let (listener, request) = server().await;
    let mut output = vec![];
    let mut progress = vec![];
    let serve = async {
        for status in [
            "503 Busy",
            "206 Partial Content\r\nContent-Range: bytes 3-5/6",
        ] {
            let (mut socket, range) = accept(&listener).await;
            assert_eq!(range.as_deref(), Some("3-5"));
            reply(&mut socket, status, 3, b"def").await;
        }
    };
    let (r, ()) = tokio::join!(
        download.download(request, &mut output, |n| progress.push(n)),
        serve
    );
    r.unwrap();
    assert_eq!(output, b"abcdef");
    assert_eq!(progress[0], 3);
    assert_eq!(progress.last(), Some(&6));
}

#[tokio::test]
async fn ignored_range_reuses_one_full_response() {
    let home = tempfile::tempdir().unwrap();
    let bytes = vec![7; 4 * MIB as usize];
    let hash = hex(&Sha256::digest(&bytes));
    let download = asset(&home, 4 * MIB, &hash);
    let (listener, request) = server().await;
    let serve = async {
        let (mut socket, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("0-2097151"));
        reply(&mut socket, "200 OK", bytes.len(), &bytes).await;
    };
    let (r, ()) = tokio::join!(download.download(request, io::sink(), |_| {}), serve);
    r.unwrap();
}

#[tokio::test]
async fn permanent_errors_and_bad_bytes_do_not_poison_subsequent_attempts() {
    let home = tempfile::tempdir().unwrap();
    let hash = hex(&Sha256::digest(b"good"));
    let download = asset(&home, 4, &hash);
    for (status, bytes, expected) in [
        ("404 Missing", "", "404"),
        (
            "206 Partial Content\r\nContent-Range: bytes 1-4/5",
            "good",
            "Content-Range",
        ),
        ("200 OK", "wrong", "exceeds"),
        ("200 OK", "evil", "checksum"),
        ("200 OK", "good", ""),
    ] {
        let (listener, request) = server().await;
        let serve = async {
            let (mut socket, range) = accept(&listener).await;
            assert!(range.is_none());
            reply(&mut socket, status, bytes.len(), bytes.as_bytes()).await;
        };
        let (r, ()) = tokio::join!(download.download(request, io::sink(), |_| {}), serve);
        if expected.is_empty() {
            r.unwrap()
        } else {
            assert!(r.unwrap_err().to_string().contains(expected));
        }
    }
}

#[tokio::test]
#[ignore = "downloads a real update twice with an interruption, requires OSSIA_TEST_DOWNLOAD_*"]
async fn measure_update_resume() {
    use crate::update::download::to_file;
    let home = tempfile::tempdir().unwrap();
    let url = std::env::var("OSSIA_TEST_DOWNLOAD_URL").unwrap();
    let hash = std::env::var("OSSIA_TEST_DOWNLOAD_SHA256").unwrap();
    let size = std::env::var("OSSIA_TEST_DOWNLOAD_SIZE")
        .unwrap()
        .parse()
        .unwrap();
    let asset = || asset(&home, size, &hash);
    let stop = tokio::sync::Notify::new();
    let start = std::time::Instant::now();
    let mut partial = 0;
    let first = home.path().join("first");
    tokio::select! {
        biased;
        _=stop.notified()=>{},
        result=to_file(&url,None,&first,asset(),|n|{
            partial=n;
            if n>=size/3 {stop.notify_one();}
        })=>panic!("unexpected completion {result:?}"),
    }
    eprintln!("Stopped at {partial} bytes after {:?}", start.elapsed());
    let start = std::time::Instant::now();
    let mut resumed = None;
    let second = home.path().join("second");
    to_file(&url, None, &second, asset(), |n| {
        resumed.get_or_insert(n);
    })
    .await
    .unwrap();
    assert_eq!(resumed, Some(partial));
    assert_eq!(fs::metadata(second).unwrap().len(), size);
    eprintln!(
        "Verified after resuming at {partial} bytes, remaining {} bytes took {:?}",
        size - partial,
        start.elapsed()
    );
}

#[tokio::test]
async fn rejected_resume_range_restarts_once_without_appending() {
    let home = tempfile::tempdir().unwrap();
    let hash = hex(&Sha256::digest(b"abcdef"));
    let download = asset(&home, 6, &hash);
    let (listener, request) = server().await;
    let mut output = Vec::new();
    let serve = async {
        {
            let (mut socket, range) = accept(&listener).await;
            assert!(range.is_none());
            reply(&mut socket, "200 OK", 6, b"abc").await;
        }
        {
            let (mut socket, range) = accept(&listener).await;
            assert_eq!(range.as_deref(), Some("3-5"));
            reply(&mut socket, "200 OK", 6, b"abcdef").await;
        }
    };
    let (r, ()) = tokio::join!(download.download(request, &mut output, |_| {}), serve);
    r.unwrap();
    assert_eq!(output, b"abcdef");
}

#[tokio::test]
async fn request_and_body_failures_share_one_retry_budget() {
    let home = tempfile::tempdir().unwrap();
    let hash = hex(&Sha256::digest(b"abcdef"));
    let download = asset(&home, 6, &hash);
    let (listener, request) = server().await;
    let serve = async {
        for i in 0..4 {
            let (mut socket, range) = accept(&listener).await;
            if i == 0 {
                reply(&mut socket, "200 OK", 6, b"abc").await;
            } else {
                assert_eq!(range.as_deref(), Some("3-5"));
                reply(&mut socket, "503 Unavailable", 0, b"").await;
            }
        }
    };
    let (r, ()) = tokio::join!(download.download(request, io::sink(), |_| {}), serve);
    assert!(r.unwrap_err().to_string().contains("503"));
}

#[tokio::test]
async fn slow_last_range_reconnects_only_once_without_losing_bytes() {
    let home = tempfile::tempdir().unwrap();
    let mut part = Part::open(home.path().join("last"), 30, 40).unwrap();
    let counters = Counters::default();
    let meter = Meter {
        counters: &counters,
        progress: Mutex::new((30, |_| {})),
        slow_after: Some(Duration::ZERO),
    };
    let (listener, request) = server().await;
    let get = |range: Option<String>| {
        let request = ranged(request.try_clone().unwrap(), range.as_deref());
        async move { request.send().await.map_err(network) }
    };
    let serve = async {
        let (mut first, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("30-39"));
        reply(
            &mut first,
            "206 Partial Content\r\nContent-Range: bytes 30-39/40",
            10,
            b"ab",
        )
        .await;
        // First connection remains open. The retry must not wait for EOF.
        let (mut second, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("32-39"));
        reply(
            &mut second,
            "206 Partial Content\r\nContent-Range: bytes 32-39/40",
            8,
            b"c",
        )
        .await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        second.write_all(b"defghij").await.unwrap();
    };
    let task = DOWNLOADS.task();
    let (r, ()) = tokio::join!(part.fetch(&task, &get, 40, None, &meter, 0), serve);
    r.unwrap();
    assert_eq!(part.retries, 1);
    assert_eq!(counters.slow.load(Relaxed), 1);
    assert_eq!(counters.received.load(Relaxed), 10);
    assert_eq!(fs::read(part.path).unwrap(), b"abcdefghij");
}

#[test]
fn concurrency_changes_at_binary_size_boundaries() {
    for (boundary, before, after) in [(4 * MIB, 1, 2), (16 * MIB, 2, 4), (64 * MIB, 4, 8)] {
        assert_eq!(concurrency(boundary - 1), before);
        assert_eq!(concurrency(boundary), after);
        assert_eq!(concurrency(boundary + 1), after);
    }
    assert_eq!(concurrency(u64::MAX), 8);
}

#[tokio::test]
async fn large_download_starts_eight_ranges_before_any_body_completes() {
    let home = tempfile::tempdir().unwrap();
    let (listener, request) = server().await;
    let size = 64 * MIB + 1;
    let width = size.div_ceil(8);
    let download = asset(&home, size, "unused");
    let serve = async {
        let mut sockets = Vec::new();
        let mut ranges = Vec::new();
        for _ in 0..8 {
            let (mut socket, range) = accept(&listener).await;
            let range = range.unwrap();
            let (from, to) = range.split_once('-').unwrap();
            let (from, to) = (from.parse::<u64>().unwrap(), to.parse::<u64>().unwrap());
            reply(
                &mut socket,
                &format!("206 Partial Content\r\nContent-Range: bytes {range}/{size}"),
                (to - from + 1) as usize,
                &[],
            )
            .await;
            ranges.push((from, to));
            sockets.push(socket);
        }
        ranges.sort_unstable();
        for (i, (from, to)) in ranges.into_iter().enumerate() {
            assert_eq!(from, i as u64 * width);
            assert_eq!(to, (from + width).min(size) - 1);
        }
    };
    tokio::select! {
        result=download.download(request,io::sink(),|_|{})=>panic!("unexpected completion {result:?}"),
        _=serve=>{}
    }
}

#[tokio::test]
async fn existing_four_part_download_keeps_offsets_with_a_two_request_limit() {
    let home = tempfile::tempdir().unwrap();
    let size = 4 * MIB;
    let bytes = vec![9; size as usize];
    let hash = hex(&Sha256::digest(&bytes));
    let dir = home
        .path()
        .join("downloads")
        .join(hex(&Sha256::digest(format!("{hash}:{size}:4"))));
    fs::create_dir_all(&dir).unwrap();
    for i in 0..4 {
        fs::write(dir.join(i.to_string()), &bytes[..MIB as usize - 100]).unwrap();
    }
    let (listener, request) = server().await;
    let download = asset(&home, size, &hash);
    let mut start = None;
    let serve = async {
        for pair in 0..2 {
            let mut sockets = Vec::new();
            for _ in 0..2 {
                let (mut socket, range) = accept(&listener).await;
                let range = range.unwrap();
                reply(
                    &mut socket,
                    &format!("206 Partial Content\r\nContent-Range: bytes {range}/{size}"),
                    100,
                    &[],
                )
                .await;
                sockets.push((range, socket));
            }
            if pair == 0 {
                assert!(
                    tokio::time::timeout(Duration::from_millis(100), listener.accept())
                        .await
                        .is_err()
                );
            }
            sockets.sort_by_key(|s| s.0.clone());
            for (i, (range, mut socket)) in sockets.into_iter().enumerate() {
                let end = (pair * 2 + i as u64 + 1) * MIB;
                assert_eq!(range, format!("{}-{}", end - 100, end - 1));
                socket.write_all(&[9; 100]).await.unwrap();
            }
        }
    };
    let (result, ()) = tokio::join!(
        download.download(request, io::sink(), |done| {
            start.get_or_insert(done);
        }),
        serve
    );
    result.unwrap();
    assert_eq!(start, Some(size - 400));
    assert!(!dir.exists());
}

#[tokio::test]
async fn late_small_file_gets_a_slot_while_a_large_range_resumes_without_retrying() {
    let pool = scheduler::Scheduler::default();
    let large = pool.task();
    let other = pool.task();
    let small = pool.task();
    let mut occupied = vec![];
    for _ in 0..7 {
        occupied.push(large.acquire().await);
    }
    for _ in 0..4 {
        occupied.push(other.acquire().await);
    }
    let home = tempfile::tempdir().unwrap();
    let mut part = Part::open(home.path().join("part"), 0, 3 * MIB).unwrap();
    let counters = Counters::default();
    let meter = Meter {
        counters: &counters,
        progress: Mutex::new((3 * MIB, |_| {})),
        slow_after: Some(Duration::from_millis(250)),
    };
    let (listener, request) = server().await;
    let get = |range: Option<String>| {
        let request = ranged(request.try_clone().unwrap(), range.as_deref());
        async move { request.send().await.map_err(network) }
    };
    let serve = async {
        let (mut first, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("0-3145727"));
        let mut waiting = Box::pin(small.acquire());
        assert!(futures_util::poll!(&mut waiting).is_pending());
        let bytes = vec![7; MIB as usize];
        reply(
            &mut first,
            "206 Partial Content\r\nContent-Range: bytes 0-3145727/6291456",
            bytes.len() * 3,
            &bytes,
        )
        .await;
        let slot = tokio::time::timeout(Duration::from_secs(2), waiting)
            .await
            .unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(300), listener.accept())
                .await
                .is_err()
        );
        drop(slot);
        let (mut rest, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("1048576-3145727"));
        reply(
            &mut rest,
            "206 Partial Content\r\nContent-Range: bytes 1048576-3145727/6291456",
            bytes.len() * 2,
            &bytes,
        )
        .await;
        rest.write_all(&bytes).await.unwrap();
    };
    let (r, ()) = tokio::join!(part.fetch(&large, &get, 6 * MIB, None, &meter, 0), serve);
    r.unwrap();
    assert_eq!(part.retries, 0);
    assert_eq!(counters.yields.load(Relaxed), 1);
    assert_eq!(counters.retries.load(Relaxed), 0);
    assert_eq!(part.written, 3 * MIB);
    assert_eq!(meter.progress.lock().unwrap().0, 6 * MIB);
    assert_eq!(fs::read(part.path).unwrap(), vec![7; 3 * MIB as usize]);
}

#[tokio::test]
async fn retry_backoff_releases_capacity_before_sleeping() {
    use futures_util::FutureExt;
    let pool = scheduler::Scheduler::default();
    let first = pool.task();
    let second = pool.task();
    let mut occupied = Vec::new();
    for _ in 0..11 {
        occupied.push(first.acquire().await);
    }
    let failure = |_| async { Err(io::Error::from(io::ErrorKind::ConnectionAborted)) };
    let mut retries = 0;
    let counters = Counters::default();
    let mut retry = Box::pin(request(&first, &failure, None, &mut retries, &counters, 0));
    assert!(futures_util::poll!(&mut retry).is_pending());
    let _last = second
        .acquire()
        .now_or_never()
        .expect("backoff held the last slot");
    assert!(second.acquire().now_or_never().is_none());
}

#[tokio::test]
async fn waiting_for_a_slot_does_not_make_a_healthy_last_range_slow() {
    let pool = scheduler::Scheduler::default();
    let owner = pool.task();
    let task = pool.task();
    let mut held = vec![];
    for _ in 0..12 {
        held.push(owner.acquire().await);
    }
    let home = tempfile::tempdir().unwrap();
    let mut part = Part::open(home.path().join("last"), 10, 20).unwrap();
    let counters = Counters::default();
    let meter = Meter {
        counters: &counters,
        progress: Mutex::new((10, |_| {})),
        slow_after: Some(Duration::from_millis(250)),
    };
    let (listener, request) = server().await;
    let get = |range: Option<String>| {
        let request = ranged(request.try_clone().unwrap(), range.as_deref());
        async move { request.send().await.map_err(network) }
    };
    let serve = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        held.pop();
        let (mut socket, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("10-19"));
        reply(
            &mut socket,
            "206 Partial Content\r\nContent-Range: bytes 10-19/20",
            10,
            b"ab",
        )
        .await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        let _ = socket.write_all(b"cdefghij").await;
        let (mut unexpected, _) = accept(&listener).await;
        reply(&mut unexpected, "403 Forbidden", 0, b"").await;
    };
    tokio::select! {
        result = part.fetch(&task, &get, 20, None, &meter,0) => result.unwrap(),
        _ = serve => panic!("healthy range was requested twice"),
    }
    assert_eq!(part.retries, 0);
    assert_eq!(fs::read(part.path).unwrap(), b"abcdefghij");
}

#[test]
fn summaries_distinguish_cancellation_from_redacted_errors() {
    let home = tempfile::tempdir().unwrap();
    let mut report = Report::new(&asset(&home, 100, "secret-digest"));
    report.ready(2, 30);
    assert_eq!(report.summary()["state"], "cancelled");
    report.complete(&Err(io::Error::other("secret-url")));
    let summary = report.summary();
    assert_eq!(summary["state"], "error");
    assert_eq!(summary["resumedBytes"], 30);
    assert!(!summary.to_string().contains("secret"));
    report.complete(&Ok(()));
    assert_eq!(report.summary()["state"], "done");
}

#[tokio::test]
async fn fallback_summary_excludes_discarded_cache_and_unused_ranges() {
    let home = tempfile::tempdir().unwrap();
    let bytes = vec![7; 4 * MIB as usize];
    let hash = hex(&Sha256::digest(&bytes));
    let size = bytes.len() as u64;
    let download = asset(&home, size, &hash);
    let key = hex(&Sha256::digest(format!("{hash}:{size}:2")));
    let dir = home.path().join("downloads").join(key);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("0"), [7; 3]).unwrap();
    let (listener, req) = server().await;
    let get = |range: Option<String>| {
        let request = ranged(req.try_clone().unwrap(), range.as_deref());
        async move { request.send().await.map_err(network) }
    };
    let serve = async {
        let (mut socket, range) = accept(&listener).await;
        assert_eq!(range.as_deref(), Some("3-2097151"));
        reply(&mut socket, "200 OK", bytes.len(), &bytes).await;
    };
    let mut report = Report::new(&download);
    let (r, ()) = tokio::join!(
        download.transfer(get, io::sink(), |_| {}, &mut report),
        serve
    );
    report.complete(&r);
    r.unwrap();
    let summary = report.summary();
    assert_eq!(summary["receivedBytes"], size);
    assert_eq!(summary["resumedBytes"], 0);
    assert_eq!(summary["parts"], 1);
}

#[tokio::test]
async fn cancelled_queue_wait_is_retained_in_diagnostics() {
    let pool = scheduler::Scheduler::default();
    let task = pool.task();
    let mut occupied = Vec::new();
    for _ in 0..12 {
        occupied.push(task.acquire().await);
    }
    let counters = Counters::default();
    let mut retries = 0;
    let get = |_| async { panic!("no slot should be available") };
    let mut waiting = Box::pin(request(&task, &get, None, &mut retries, &counters, 0));
    assert!(futures_util::poll!(&mut waiting).is_pending());
    tokio::time::sleep(Duration::from_millis(5)).await;
    drop(waiting);
    assert!(counters.wait_us.load(Relaxed) >= 1000);
}

//! Verified asset transfers. Each range owns one append-only file, so dropping
//! the future cancels all HTTP requests and leaves exact resume offsets.
mod diagnostics;
use diagnostics::{Counters, Report};
use std::sync::atomic::Ordering::Relaxed;
mod scheduler;
pub(crate) use scheduler::DOWNLOADS;
use scheduler::{Slot, Task};

use futures_util::{stream, StreamExt, TryStreamExt};
use reqwest::{header, RequestBuilder, Response, StatusCode};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    future::Future,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

const MIB: u64 = 1024 * 1024;

fn concurrency(size: u64) -> usize {
    match size / MIB {
        0..=3 => 1,
        4..=15 => 2,
        16..=63 => 4,
        _ => 8,
    }
}

const RETRIES: usize = 3;

/// Apply an idle timeout rather than a deadline for the entire asset.
pub(crate) fn client() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(30))
}

/// Bytes identified by the trusted size and digest in a release manifest.
pub(crate) struct Asset<'a> {
    pub kind: &'static str,
    pub tool: &'static str,
    pub home: &'a Path,
    pub size: u64,
    pub hash: &'a str,
}

pub(crate) fn ranged(request: RequestBuilder, range: Option<&str>) -> RequestBuilder {
    let request = request.header(header::ACCEPT_ENCODING, "identity");
    match range {
        Some(value) => request.header(header::RANGE, value),
        None => request,
    }
}

pub(crate) fn network(error: reqwest::Error) -> io::Error {
    let permanent = error.is_builder() || error.is_redirect();
    let kind = if permanent {
        io::ErrorKind::InvalidInput
    } else {
        io::ErrorKind::ConnectionAborted
    };
    io::Error::new(kind, error.without_url())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Asset<'_> {
    /// Stream into a private staging destination and verify before publication.
    pub async fn download(
        &self,
        request: RequestBuilder,
        output: impl Write,
        progress: impl FnMut(u64) + Send,
    ) -> io::Result<()> {
        self.receive(
            |range| {
                let request = request.try_clone();
                async move {
                    let request =
                        request.ok_or_else(|| io::Error::other("Invalid download request"))?;
                    ranged(request, range.as_deref())
                        .send()
                        .await
                        .map_err(network)
                }
            },
            output,
            progress,
        )
        .await
    }

    /// Use a custom request factory for authenticated update redirects.
    pub async fn receive<F, Fut>(
        &self,
        get: F,
        output: impl Write,
        progress: impl FnMut(u64) + Send,
    ) -> io::Result<()>
    where
        F: Fn(Option<String>) -> Fut,
        Fut: Future<Output = io::Result<Response>>,
    {
        let mut report = Report::new(self);
        let result = self.transfer(get, output, progress, &mut report).await;
        report.complete(&result);
        result
    }

    async fn transfer<F, Fut>(
        &self,
        get: F,
        mut output: impl Write,
        progress: impl FnMut(u64) + Send,
        report: &mut Report,
    ) -> io::Result<()>
    where
        F: Fn(Option<String>) -> Fut,
        Fut: Future<Output = io::Result<Response>>,
    {
        if self.size == 0 || self.size > i64::MAX as u64 {
            return Err(io::Error::other("Invalid download size"));
        }
        let limit = concurrency(self.size);
        let cache = self.home.join("downloads");
        fs::create_dir_all(&cache)?;
        let key_for = |parts| {
            hex(&Sha256::digest(format!(
                "{}:{}:{parts}",
                self.hash, self.size
            )))
        };
        let mut count = limit as u64;
        let mut key = key_for(count);
        // Preserve the byte offsets of unfinished four-part downloads.
        if matches!(limit, 2 | 8) && !cache.join(&key).try_exists()? {
            let previous = key_for(4);
            if cache.join(&previous).is_dir() {
                count = 4;
                key = previous;
            }
        }
        // Windows LockFileEx cannot lock an append-only handle.
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(cache.join(format!("{key}.lock")))?;
        let temporary;
        let dir = match fs2::FileExt::try_lock_exclusive(&lock) {
            Ok(()) => cache.join(key),
            // Different models may independently request the same shared file.
            Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                temporary = tempfile::tempdir_in(&cache)?;
                temporary.path().to_owned()
            }
            Err(e) => return Err(e),
        };
        fs::create_dir_all(&dir)?;
        let width = self.size.div_ceil(count);
        let mut parts = Vec::new();
        for i in 0..count {
            parts.push(Part::open(
                dir.join(i.to_string()),
                i * width,
                ((i + 1) * width).min(self.size),
            )?);
        }
        let cached = parts.iter().map(|p| p.written).sum();
        report.ready(count, cached);
        let meter = Meter {
            counters: &report.counters,
            progress: Mutex::new((cached, progress)),
            slow_after: (count > 1 && cached == 0).then_some(Duration::from_secs(5)),
        };
        meter.advance(0);
        if let Some(first) = parts.iter().position(|p| !p.complete()) {
            let task = DOWNLOADS.task();
            let range = parts[first].range(self.size);
            let mut response = request(
                &task,
                &get,
                range.clone(),
                &mut parts[first].retries,
                meter.counters,
                first,
            )
            .await?;
            if response.0.status() == StatusCode::RANGE_NOT_SATISFIABLE && range.is_some() {
                meter.counters.fallback(416);
                drop(response);
                response = request(
                    &task,
                    &get,
                    None,
                    &mut parts[first].retries,
                    meter.counters,
                    first,
                )
                .await?;
            } else if response.0.status() == StatusCode::OK && range.is_some() {
                meter.counters.fallback(200);
            }
            if response.0.status() == StatusCode::OK && range.is_some() {
                // The server ignored Range. Reuse its body once, never append it
                // to a partial file or issue duplicate full downloads.
                let retries = parts[first].retries;
                parts.clear();
                let mut whole = Part::open(dir.join("whole"), 0, self.size)?;
                whole.reset()?;
                whole.retries = retries;
                meter.reset();
                parts.push(whole);
            }
            let mut initial = Some(response);
            let jobs = parts
                .iter_mut()
                .enumerate()
                .filter(|(_, p)| !p.complete())
                .map(|(index, part)| {
                    part.fetch(&task, &get, self.size, initial.take(), &meter, index)
                })
                .collect::<Vec<_>>();
            stream::iter(jobs)
                .buffer_unordered(limit)
                .try_collect::<Vec<_>>()
                .await?;
        }
        report.phase = "assemble";
        let mut digest = Sha256::new();
        let mut buffer = vec![0; 128 * 1024];
        for part in parts {
            let mut file = File::open(part.path)?;
            loop {
                let n = file.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                output.write_all(&buffer[..n])?;
                digest.update(&buffer[..n]);
                tokio::task::yield_now().await;
            }
        }
        output.flush()?;
        let actual = hex(&digest.finalize());
        fs::remove_dir_all(dir)?;
        report.phase = "verify";
        if actual != self.hash {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Download checksum mismatch, expected {}, got {actual}",
                    self.hash
                ),
            ));
        }
        Ok(())
    }
}

struct Meter<'a, P> {
    counters: &'a Counters,
    progress: Mutex<(u64, P)>,
    slow_after: Option<Duration>,
}
impl<P: FnMut(u64)> Meter<'_, P> {
    fn advance(&self, n: u64) -> u64 {
        let (done, callback) = &mut *self.progress.lock().unwrap();
        *done += n;
        callback(*done);
        *done
    }
    fn reset(&self) {
        self.progress.lock().unwrap().0 = 0;
    }
}

struct Part {
    path: PathBuf,
    start: u64,
    end: u64,
    written: u64,
    retries: usize,
}

impl Part {
    fn open(path: PathBuf, start: u64, end: u64) -> io::Result<Self> {
        let written = File::options()
            .create(true)
            .append(true)
            .open(&path)?
            .metadata()?
            .len();
        let mut part = Self {
            path,
            start,
            end,
            written,
            retries: 0,
        };
        if written > end - start {
            part.reset()?;
        }
        Ok(part)
    }
    fn reset(&mut self) -> io::Result<()> {
        File::create(&self.path)?;
        self.written = 0;
        Ok(())
    }
    fn complete(&self) -> bool {
        self.written == self.end - self.start
    }
    fn range(&self, total: u64) -> Option<String> {
        let offset = self.start + self.written;
        (offset != 0 || self.end != total).then(|| format!("bytes={offset}-{}", self.end - 1))
    }

    async fn fetch<F, Fut>(
        &mut self,
        task: &Task<'_>,
        get: &F,
        total: u64,
        mut initial: Option<(Response, Slot<'_>)>,
        meter: &Meter<'_, impl FnMut(u64)>,
        index: usize,
    ) -> io::Result<()>
    where
        F: Fn(Option<String>) -> Fut,
        Fut: Future<Output = io::Result<Response>>,
    {
        'attempt: loop {
            let (mut response, slot) = match initial.take() {
                Some(response) => response,
                None => {
                    request(
                        task,
                        get,
                        self.range(total),
                        &mut self.retries,
                        meter.counters,
                        index,
                    )
                    .await?
                }
            };
            match response.status() {
                StatusCode::PARTIAL_CONTENT => {
                    let expected = format!(
                        "bytes {}-{}/{}",
                        self.start + self.written,
                        self.end - 1,
                        total
                    );
                    if response
                        .headers()
                        .get(header::CONTENT_RANGE)
                        .and_then(|s| s.to_str().ok())
                        != Some(&expected)
                    {
                        return Err(io::Error::other("Invalid download Content-Range"));
                    }
                }
                StatusCode::OK if self.start == 0 && self.end == total => {
                    if self.written != 0 {
                        meter.counters.fallback(200);
                        self.reset()?;
                        meter.reset();
                    }
                }
                _ => return Err(io::Error::other("Unexpected download response")),
            }
            // Start each observation after admission and response validation.
            // Queue time and earlier attempts, including yields, do not count.
            let body_start = Instant::now();
            let mut checkpoint = self.written;
            let reason;
            let mut file = File::options().append(true).open(&self.path)?;
            loop {
                match response.chunk().await {
                    Ok(Some(chunk)) => {
                        let n = chunk.len() as u64;
                        meter.counters.received.fetch_add(n, Relaxed);
                        if n > self.end - self.start - self.written {
                            return Err(io::Error::other("Download exceeds expected size"));
                        }
                        file.write_all(&chunk)?;
                        self.written += n;
                        let done = meter.advance(n);
                        // Only yield resumable requests, at durable offsets.
                        // Requeuing for fairness does not spend a network retry.
                        if self.written - checkpoint >= MIB
                            && self.end - self.start - self.written >= MIB
                            && response.status() == StatusCode::PARTIAL_CONTENT
                        {
                            checkpoint = self.written;
                            if slot.should_yield() {
                                meter.counters.yields.fetch_add(1, Relaxed);
                                drop(response);
                                drop(slot);
                                continue 'attempt;
                            }
                        }
                        // A trickle keeps the idle timeout alive. If the other
                        // ranges have finished and this one is still
                        // below half, reconnect once at the saved offset.
                        let length = self.end - self.start;
                        if self.retries == 0
                            && length < total
                            && self.written * 2 < length
                            && total - done == length - self.written
                            && meter
                                .slow_after
                                .is_some_and(|threshold| body_start.elapsed() >= threshold)
                        {
                            reason = "slow";
                            break;
                        }
                    }
                    Ok(None) if self.complete() => return Ok(()),
                    Err(e) if self.retries == RETRIES || self.complete() => return Err(network(e)),
                    Ok(None) if self.retries == RETRIES => {
                        return Err(io::Error::other("Incomplete download"))
                    }
                    other => {
                        reason = if other.is_err() {
                            "network"
                        } else {
                            "incomplete"
                        };
                        break;
                    }
                }
            }
            meter.counters.retry(index, self.retries + 1, reason, None);
            drop(response);
            drop(slot);
            backoff(&mut self.retries).await;
        }
    }
}

async fn backoff(retries: &mut usize) {
    tokio::time::sleep(Duration::from_millis(250 << *retries)).await;
    *retries += 1;
}

async fn request<'a, F, Fut>(
    task: &'a Task<'_>,
    get: &F,
    range: Option<String>,
    retries: &mut usize,
    counters: &Counters,
    index: usize,
) -> io::Result<(Response, Slot<'a>)>
where
    F: Fn(Option<String>) -> Fut,
    Fut: Future<Output = io::Result<Response>>,
{
    loop {
        let slot = counters.acquire(task).await;
        match get(range.clone()).await {
            Ok(response) => {
                let status = response.status();
                if status.is_success()
                    || (range.is_some() && status == StatusCode::RANGE_NOT_SATISFIABLE)
                {
                    return Ok((response, slot));
                }
                if *retries == RETRIES
                    || !(status.is_server_error() || matches!(status.as_u16(), 408 | 429))
                {
                    counters.status.store(status.as_u16().into(), Relaxed);
                    return Err(io::Error::other(format!("Download failed: HTTP {status}")));
                }
                counters.retry(index, *retries + 1, "http", Some(status.as_u16()));
            }
            Err(error)
                if *retries == RETRIES || error.kind() != io::ErrorKind::ConnectionAborted =>
            {
                return Err(error)
            }
            Err(_) => counters.retry(index, *retries + 1, "network", None),
        }
        drop(slot);
        backoff(retries).await;
    }
}

#[cfg(test)]
#[path = "../tests/transfer.rs"]
mod tests;

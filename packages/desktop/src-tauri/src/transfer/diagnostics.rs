//! A dropped transfer future represents cancellation, including during backoff.
use super::{Asset, Slot, Task};
use ossia_backend::diagnostics::event;
use serde_json::json;
use std::{
    io,
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Instant,
};

#[derive(Default)]
pub(super) struct Counters {
    pub id: uuid::Uuid,
    pub received: AtomicU64,
    restarted: AtomicBool,
    pub retries: AtomicU64,
    pub slow: AtomicU64,
    pub yields: AtomicU64,
    pub wait_us: AtomicU64,
    pub status: AtomicU64,
}

impl Counters {
    // Dropping a pending request also ends its wait, even without admission.
    pub async fn acquire<'a>(&self, task: &'a Task<'_>) -> Slot<'a> {
        struct Wait<'a> {
            total: &'a AtomicU64,
            start: Instant,
        }
        impl Drop for Wait<'_> {
            fn drop(&mut self) {
                self.total
                    .fetch_add(self.start.elapsed().as_micros() as u64, Relaxed);
            }
        }
        let _wait = Wait {
            total: &self.wait_us,
            start: Instant::now(),
        };
        task.acquire().await
    }

    pub fn retry(&self, part: usize, attempt: usize, reason: &'static str, status: Option<u16>) {
        self.retries.fetch_add(1, Relaxed);
        if reason == "slow" {
            self.slow.fetch_add(1, Relaxed);
        }
        event(
            "debug",
            if reason == "slow" {
                "download.slow_range"
            } else {
                "download.retry"
            },
            json!({"downloadId":self.id,"part":part,"retryCount":attempt,"failure":reason,"status":status}),
        );
    }
    pub fn fallback(&self, status: u16) {
        self.restarted.store(true, Relaxed);
        event(
            "info",
            "download.range_fallback",
            json!({"downloadId":self.id,"status":status}),
        );
    }
}

pub(super) struct Report {
    pub counters: Counters,
    pub phase: &'static str,
    pub parts: u64,
    pub resumed: u64,
    kind: &'static str,
    tool: &'static str,
    size: u64,
    start: Instant,
    result: Option<Result<(), io::ErrorKind>>,
}

impl Report {
    pub fn new(asset: &Asset<'_>) -> Self {
        Self {
            counters: Counters {
                id: uuid::Uuid::new_v4(),
                ..Default::default()
            },
            phase: "prepare",
            parts: 0,
            resumed: 0,
            kind: asset.kind,
            tool: asset.tool,
            size: asset.size,
            start: Instant::now(),
            result: None,
        }
    }

    pub fn ready(&mut self, parts: u64, resumed: u64) {
        self.parts = parts;
        self.resumed = resumed;
        self.phase = "transfer";
        event(
            "info",
            "download.started",
            json!({"downloadId":self.counters.id,"kind":self.kind,"tool":self.tool,"sizeBytes":self.size,"parts":parts,"resumedBytes":resumed}),
        );
    }

    pub fn complete(&mut self, result: &io::Result<()>) {
        self.result = Some(result.as_ref().map(|_| ()).map_err(|e| e.kind()));
    }

    pub fn summary(&self) -> serde_json::Value {
        let c = &self.counters;
        let state = match self.result {
            None => "cancelled",
            Some(Ok(())) => "done",
            Some(Err(_)) => "error",
        };
        let status = c.status.load(Relaxed);
        // The initial plan is recorded at start. Report what survived fallback.
        let (parts, resumed) = if c.restarted.load(Relaxed) {
            (1, 0)
        } else {
            (self.parts, self.resumed)
        };
        json!({
            "downloadId":c.id,"tool":self.tool,"kind":self.kind,"sizeBytes":self.size,
            "state":state,"success":state=="done","phase":self.phase,
            "errorCode":self.result.as_ref().and_then(|r|r.as_ref().err()).map(|e|format!("{e:?}")),
            "status":(status!=0).then_some(status),
            "parts":parts,"resumedBytes":resumed,"receivedBytes":c.received.load(Relaxed),
            "retryCount":c.retries.load(Relaxed),"slowRangeCount":c.slow.load(Relaxed),
            "yieldCount":c.yields.load(Relaxed),"queueWaitMs":c.wait_us.load(Relaxed)/1000,
            "durationMs":self.start.elapsed().as_millis() as u64,
        })
    }
}
impl Drop for Report {
    fn drop(&mut self) {
        event(
            if matches!(self.result, Some(Err(_))) {
                "warn"
            } else {
                "info"
            },
            "download.finished",
            self.summary(),
        );
    }
}

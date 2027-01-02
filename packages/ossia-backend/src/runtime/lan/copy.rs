//! A browser offers one score. Only the receiving backend can claim it, and
//! the owner must approve that claim before any export or download starts.
use super::{Lan, now};
use crate::{DocumentId, Runtime, ScoreChunk, ScoreClaim, ScoreOffer};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ossia_engine::{Cancellation, RunContext};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::Read,
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use uuid::Uuid;

const BLOCK: u64 = 512 * 1024;
const IDLE: i64 = 90_000;
const APPROVAL: i64 = 120_000;

#[derive(Default)]
pub(super) struct Copies {
    sessions: HashMap<Uuid, Session>,
    starts: VecDeque<Instant>,
    reads: VecDeque<Instant>,
}

struct Session {
    id: Uuid,
    device: Uuid,
    ip: IpAddr,
    offer: ScoreOffer,
    document: DocumentId,
    title: String,
    name: String,
    started: Instant,
    expires: i64,
    receiver: Option<(Uuid, Uuid)>,
    offset: u64,
    phase: Phase,
}

enum Phase {
    Waiting,
    Approved,
    Exporting(Cancellation),
    Sending(File, u64),
    Denied,
    Failed,
    Closed,
}

impl Drop for Phase {
    fn drop(&mut self) {
        if let Self::Exporting(token) = self {
            token.cancel();
        }
    }
}

#[derive(Debug)]
pub(crate) enum CopyError {
    Gone,
    Forbidden,
    Busy,
    Failed,
}

impl Copies {
    pub(super) fn reap(&mut self, time: i64) {
        self.sessions.retain(|_, s| s.expires > time);
    }

    pub(super) fn revoke(&mut self, device: Uuid) {
        self.sessions.retain(|_, s| s.device != device);
    }

    pub(super) fn pending(&self) -> Vec<Value> {
        let mut copies = self
            .sessions
            .values()
            .filter(|s| s.receiver.is_some() && matches!(s.phase, Phase::Waiting))
            .collect::<Vec<_>>();
        copies.sort_by_key(|s| s.expires);
        copies
            .into_iter()
            .map(|s| {
                json!({
                    "id": s.id, "name": s.name, "address": s.ip, "title": s.title, "expiresAt": s.expires
                })
            })
            .collect()
    }

    pub(super) fn decide(&mut self, id: Uuid, approve: bool) -> crate::Result<()> {
        let s = self
            .sessions
            .values_mut()
            .find(|s| s.id == id && s.receiver.is_some() && matches!(s.phase, Phase::Waiting))
            .ok_or_else(|| crate::invalid("score-copy-expired"))?;
        s.phase = if approve {
            Phase::Approved
        } else {
            Phase::Denied
        };
        s.expires = now() + IDLE;
        Ok(())
    }
}

fn admit(log: &mut VecDeque<Instant>, seconds: u64, limit: usize) -> Result<(), CopyError> {
    while log
        .front()
        .is_some_and(|t| t.elapsed().as_secs() >= seconds)
    {
        log.pop_front();
    }
    if log.len() >= limit {
        return Err(CopyError::Busy);
    }
    log.push_back(Instant::now());
    Ok(())
}

impl Lan {
    pub(crate) fn offer_copy(
        &self,
        runtime: &Runtime,
        ip: IpAddr,
        device: Uuid,
        offer: ScoreOffer,
        document: DocumentId,
    ) -> Result<(), CopyError> {
        if offer.source.to_string() != runtime.local_info.instance_id
            || offer.ca.as_ref() != Some(&self.authority.pem)
            || offer.ticket.get_version() != Some(uuid::Version::Random)
        {
            return Err(CopyError::Gone);
        }
        admit(&mut self.state.lock().unwrap().copies.starts, 60, 32)?;
        let title = runtime
            .library
            .get_document(document)
            .map_err(|_| CopyError::Gone)?
            .title;
        let mut state = self.state.lock().unwrap();
        let name = state
            .registry
            .devices
            .iter()
            .find(|d| d.id == device && d.browser)
            .ok_or(CopyError::Forbidden)?
            .name
            .clone();
        let copies = &mut state.copies;
        let time = now();
        copies.reap(time);
        if copies.sessions.contains_key(&offer.ticket) {
            return Err(CopyError::Gone);
        }
        if copies
            .sessions
            .values()
            .filter(|s| !matches!(s.phase, Phase::Denied | Phase::Closed | Phase::Failed))
            .count()
            >= 8
        {
            // An abandoned drag has no cancellation callback. Retire only an
            // unclaimed offer, preferring this device's oldest, and keep the
            // spent ticket until expiry so a late drop cannot resurrect it.
            let oldest = copies
                .sessions
                .values_mut()
                .filter(|s| s.receiver.is_none() && matches!(s.phase, Phase::Waiting))
                .min_by_key(|s| (s.device != device, s.started))
                .ok_or(CopyError::Busy)?;
            oldest.phase = Phase::Closed;
        }
        copies.sessions.insert(
            offer.ticket,
            Session {
                id: Uuid::new_v4(),
                device,
                ip,
                offer,
                document,
                title,
                name,
                started: Instant::now(),
                expires: time + APPROVAL,
                receiver: None,
                offset: 0,
                phase: Phase::Waiting,
            },
        );
        Ok(())
    }

    pub(crate) fn claim_copy(
        &self,
        runtime: &Arc<Runtime>,
        ip: IpAddr,
        request: ScoreClaim,
        cancel: bool,
    ) -> Result<Option<ScoreChunk>, CopyError> {
        let mut state = self.state.lock().unwrap();
        let copies = &mut state.copies;
        let time = now();
        copies.reap(time);
        let ticket = request.offer.ticket;
        let s = copies.sessions.get_mut(&ticket).ok_or(CopyError::Gone)?;
        let receiver = (request.target, request.claim);
        if s.ip != ip
            || request.offer != s.offer
            || request.target == s.offer.source
            || request.target.is_nil()
            || request.claim.is_nil()
            || s.receiver.is_some_and(|bound| bound != receiver)
            || (!cancel && s.offset != request.offset)
        {
            return Err(CopyError::Gone);
        }
        admit(&mut copies.reads, 1, 1024)?;
        if cancel {
            s.phase = Phase::Closed;
            return Ok(None);
        }
        s.receiver = Some(receiver);
        match &mut s.phase {
            Phase::Waiting | Phase::Exporting(_) => Ok(None),
            Phase::Denied => Err(CopyError::Forbidden),
            Phase::Failed => Err(CopyError::Failed),
            Phase::Closed => Err(CopyError::Gone),
            Phase::Approved => {
                let run = RunContext::new(Duration::from_secs(90));
                s.phase = Phase::Exporting(run.cancellation.clone());
                s.expires = time + IDLE;
                let document = s.document;
                let id = s.id;
                let runtime = runtime.clone();
                tokio::task::spawn_blocking(move || {
                    let result = export(&runtime, document, &run);
                    let lan = runtime.lan.get().unwrap();
                    let mut state = lan.state.lock().unwrap();
                    if let Some(s) = state.copies.sessions.get_mut(&ticket)
                        && s.id == id
                        && s.expires > now()
                        && matches!(s.phase, Phase::Exporting(_))
                    {
                        s.phase = result.unwrap_or(Phase::Failed);
                        s.expires = now() + IDLE;
                    }
                });
                Ok(None)
            }
            Phase::Sending(file, total) => {
                let total = *total;
                let mut bytes = vec![0; (total - s.offset).min(BLOCK) as usize];
                if file.read_exact(&mut bytes).is_err() {
                    s.phase = Phase::Closed;
                    return Err(CopyError::Failed);
                }
                s.offset += bytes.len() as u64;
                s.expires = time + IDLE;
                if s.offset == total {
                    s.phase = Phase::Closed;
                }
                drop(state);
                Ok(Some(ScoreChunk {
                    total,
                    data: STANDARD.encode(bytes),
                }))
            }
        }
    }
}

fn export(runtime: &Runtime, document: DocumentId, run: &RunContext) -> crate::Result<Phase> {
    let mut file = tempfile::tempfile().map_err(crate::storage)?;
    runtime
        .library
        .export_score_copy(document, &mut file, run)?;
    let total = file.metadata().map_err(crate::storage)?.len();
    if !(1..=crate::score_package::MAX_PACKAGE_BYTES).contains(&total) {
        return Err(crate::invalid("invalid copy size"));
    }
    Ok(Phase::Sending(file, total))
}

#[cfg(test)]
#[path = "../../../tests/runtime/lan/copy.rs"]
mod tests;

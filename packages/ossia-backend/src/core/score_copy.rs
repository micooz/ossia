//! Drag offers are short-lived and can be claimed by one receiver only.
//! Temporary files keep both process and HTTP messages independent of score size.
mod remote;
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ossia_engine::Cancellation;
use remote::Remote;
use std::{
    fs::File,
    io::{Read, Write},
    time::Duration,
};
use uuid::Uuid;

const BLOCK: usize = 512 * 1024;
const MAX_COPY: u64 = crate::score_package::MAX_PACKAGE_BYTES;
const IDLE: Duration = Duration::from_secs(90);
const MAX_SESSIONS: usize = 8;

struct Outgoing {
    file: File,
    owner: Option<(Uuid, Uuid)>,
    total: u64,
    offset: u64,
}

enum Session {
    Preparing(Cancellation),
    Sending(Outgoing),
    Receiving {
        request: ScoreClaim,
        remote: Option<Arc<Remote>>,
        reading: bool,
        file: File,
        total: Option<u64>,
    },
    Publishing(Cancellation),
    Finished(DocumentId, String),
    Failed(AppError),
    Closed,
}

#[derive(Default)]
pub(super) struct Copies(Mutex<HashMap<Uuid, (Instant, Session)>>);

fn expired() -> AppError {
    AppError::new(ErrorCode::Conflict, "score-copy-expired")
}

impl Copies {
    fn sessions(&self) -> Result<std::sync::MutexGuard<'_, HashMap<Uuid, (Instant, Session)>>> {
        let mut map = self.0.lock().map_err(storage)?;
        map.retain(|_, (at, _)| at.elapsed() < IDLE);
        Ok(map)
    }
    fn reserve(&self, key: Uuid, session: Session) -> Result<()> {
        let mut map = self.sessions()?;
        if map.contains_key(&key) {
            return Err(expired());
        }
        if map
            .values()
            .filter(|(_, s)| {
                matches!(
                    s,
                    Session::Preparing(_)
                        | Session::Sending(_)
                        | Session::Receiving { .. }
                        | Session::Publishing(_)
                )
            })
            .count()
            >= MAX_SESSIONS
        {
            // A cancelled OS drag has no receiver. Reclaim the oldest unclaimed
            // offer before refusing a new transfer. Never evict an active reader.
            let oldest = map
                .iter()
                .filter(|(_, (_, state))| {
                    matches!(state, Session::Sending(Outgoing { owner: None, .. }))
                })
                .min_by_key(|(_, (at, _))| *at)
                .map(|(key, _)| *key);
            if let Some(ticket) = oldest {
                map.remove(&ticket);
            } else {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    "too many active score copies",
                ));
            }
        }
        map.insert(key, (Instant::now(), session));
        Ok(())
    }
}

impl Runtime {
    pub(crate) fn reap_copies(&self) {
        drop(self.copies.sessions());
    }

    fn prepare_copy(&self, offer: ScoreOffer, id: DocumentId) -> Result<ScoreCopyResult> {
        if offer.source.to_string() != self.local_info.instance_id || offer.ca.is_some() {
            return Err(expired());
        }
        let run = RunContext::new(IDLE);
        self.copies
            .reserve(offer.ticket, Session::Preparing(run.cancellation.clone()))?;
        let export = (|| -> Result<Outgoing> {
            let mut file = tempfile::tempfile().map_err(storage)?;
            self.library.export_score_copy(id, &mut file, &run)?;
            let total = file.metadata().map_err(storage)?.len();
            if total > MAX_COPY {
                return Err(invalid("score copy too large"));
            }
            Ok(Outgoing {
                file,
                total,
                offset: 0,
                owner: None,
            })
        })();
        let mut sessions = self.copies.sessions()?;
        let slot = sessions.get_mut(&offer.ticket).ok_or_else(expired)?;
        if !matches!(slot.1, Session::Preparing(_)) {
            return Err(expired());
        }
        match export {
            Ok(out) => {
                *slot = (Instant::now(), Session::Sending(out));
                Ok(ScoreCopyResult::Ready)
            }
            Err(err) => {
                slot.1 = Session::Failed(err.clone());
                Err(err)
            }
        }
    }

    /// Only the private local socket can read a locally prepared offer.
    pub(crate) fn read_copy(&self, request: ScoreClaim) -> Result<Option<ScoreChunk>> {
        self.available()?;
        if request.offer.source.to_string() != self.local_info.instance_id
            || request.offer.ca.is_some()
            || request.target == request.offer.source
        {
            return Err(expired());
        }
        let mut sessions = self.copies.sessions()?;
        let Some((at, slot)) = sessions.get_mut(&request.offer.ticket) else {
            return Ok(None);
        };
        let out = match slot {
            Session::Preparing(_) => return Ok(None),
            Session::Sending(out) => out,
            Session::Failed(error) => return Err(error.clone()),
            _ => return Err(expired()),
        };
        let owner = (request.target, request.claim);
        if out.offset != request.offset || out.owner.is_some_and(|v| v != owner) {
            return Err(expired());
        }
        out.owner = Some(owner);
        let mut bytes = vec![0; (out.total - out.offset).min(BLOCK as u64) as usize];
        out.file.read_exact(&mut bytes).map_err(storage)?;
        out.offset += bytes.len() as u64;
        let total = out.total;
        *at = Instant::now();
        if out.offset == total {
            *slot = Session::Closed;
        }
        drop(sessions);
        Ok(Some(ScoreChunk {
            total,
            data: STANDARD.encode(bytes),
        }))
    }

    pub(crate) fn score_copy(&self, args: ScoreCopyRequest) -> Result<ScoreCopyResult> {
        self.available()?;
        match args {
            ScoreCopyRequest::Prepare { offer, document_id } => {
                self.prepare_copy(offer, document_id)
            }
            ScoreCopyRequest::Cancel { ticket } => {
                let mut sessions = self.copies.sessions()?;
                let mut notify = None;
                if let Some((_, slot)) = sessions.get_mut(&ticket)
                    && !matches!(slot, Session::Finished(..))
                {
                    match slot {
                        Session::Preparing(token) | Session::Publishing(token) => token.cancel(),
                        Session::Receiving {
                            remote: Some(peer),
                            request,
                            ..
                        } => {
                            notify = Some((peer.clone(), request.clone()));
                        }
                        _ => {}
                    }
                    *slot = Session::Closed;
                }
                drop(sessions);
                if let Some((peer, request)) = notify {
                    tokio::runtime::Handle::current().spawn(async move {
                        peer.cancel(&request).await;
                    });
                }
                Ok(ScoreCopyResult::Ready)
            }
            ScoreCopyRequest::Receive { request } => self.receive_copy(request),
        }
    }

    fn receive_copy(&self, request: ScoreClaim) -> Result<ScoreCopyResult> {
        if request.target.to_string() != self.local_info.instance_id {
            return Err(expired());
        }
        if request.target == request.offer.source {
            return Err(invalid("score-copy-self"));
        }
        let ticket = request.offer.ticket;
        let new = {
            let sessions = self.copies.sessions()?;
            match sessions.get(&ticket) {
                Some((_, Session::Finished(id, title))) => {
                    return Ok(ScoreCopyResult::Copied {
                        document_id: *id,
                        title: title.clone(),
                    });
                }
                Some((_, Session::Receiving { .. })) => false,
                None if request.offset == 0 => true,
                _ => return Err(expired()),
            }
        };
        if new {
            let remote = request
                .offer
                .ca
                .as_deref()
                .map(|ca| Remote::new(&request.offer.origin, ca).map(Arc::new))
                .transpose()?;
            self.copies.reserve(
                ticket,
                Session::Receiving {
                    request: request.clone(),
                    remote,
                    reading: false,
                    file: tempfile::tempfile().map_err(storage)?,
                    total: None,
                },
            )?;
        }
        // Bind every poll and block to the original address, certificate and
        // claim. Only one read may advance the source file at a time.
        let remote = {
            let mut sessions = self.copies.sessions()?;
            let (
                _,
                Session::Receiving {
                    request: bound,
                    remote,
                    reading,
                    ..
                },
            ) = sessions.get_mut(&ticket).ok_or_else(expired)?
            else {
                return Err(expired());
            };
            if *bound != request || *reading {
                return Err(expired());
            }
            *reading = true;
            remote.clone()
        };
        let response = tokio::runtime::Handle::current().block_on(async {
            match remote {
                Some(peer) => peer.read(&request).await,
                None => ipc::read_score_copy(&request).await,
            }
        });
        let mut sessions = self.copies.sessions()?;
        let (at, state) = sessions.get_mut(&ticket).ok_or_else(expired)?;
        let Session::Receiving {
            request: bound,
            file,
            total,
            reading,
            ..
        } = state
        else {
            return Err(expired());
        };
        if *bound != request || !*reading {
            return Err(expired());
        }
        *reading = false;
        *at = Instant::now();
        let Some(chunk) = response? else {
            return Ok(ScoreCopyResult::Waiting);
        };
        let bytes = STANDARD
            .decode(chunk.data)
            .map_err(|_| invalid("invalid score copy block"))?;
        if request.offset == 0 && !bytes.starts_with(b"PK\x03\x04") {
            return Err(AppError::new(
                ErrorCode::RuntimeIncompatible,
                "score-copy-incompatible",
            ));
        }
        if chunk.total > MAX_COPY
            || bytes.is_empty()
            || bytes.len() > BLOCK
            || request.offset + bytes.len() as u64 > chunk.total
        {
            return Err(invalid("invalid score copy size"));
        }
        if *total.get_or_insert(chunk.total) != chunk.total {
            return Err(expired());
        }
        file.write_all(&bytes).map_err(storage)?;
        bound.offset += bytes.len() as u64;
        if bound.offset < chunk.total {
            return Ok(ScoreCopyResult::Progress {
                offset: bound.offset,
                total: chunk.total,
            });
        }
        let run = RunContext::new(IDLE);
        let Session::Receiving { mut file, .. } =
            std::mem::replace(state, Session::Publishing(run.cancellation.clone()))
        else {
            unreachable!()
        };
        drop(sessions);
        let copy = self
            .library
            .import_score_copy(&mut file, &run, context::validate_annotations, || {
                if !matches!(
                    self.copies.sessions()?.get(&ticket),
                    Some((_, Session::Publishing(_)))
                ) {
                    return Err(AppError::new(ErrorCode::Cancelled, "score-copy-cancelled"));
                }
                Ok(())
            })
            .inspect_err(|_| {
                if let Ok(mut sessions) = self.copies.sessions() {
                    sessions.insert(ticket, (Instant::now(), Session::Closed));
                }
            })?;
        let id = copy.document_id;
        let title = copy.title.clone();
        self.publish_copy(copy);
        self.copies.sessions()?.insert(
            ticket,
            (Instant::now(), Session::Finished(id, title.clone())),
        );

        Ok(ScoreCopyResult::Copied {
            document_id: id,
            title,
        })
    }

    pub(super) fn publish_copy(&self, copy: ossia_library::CopiedScore) {
        let id = copy.document_id;
        let hash = copy.workspace_hash;
        self.state().observed.insert(id, hash.clone());
        self.emit("document-created", Some(id), Some(hash), json!({}));
    }
}

#[cfg(test)]
#[path = "../../tests/core/score_copy.rs"]
mod tests;

//! Drag offers are short-lived and can be claimed by one receiver only.
//! Temporary files keep both process and HTTP messages independent of score size.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{
    fs::File,
    io::{Read, Write},
    time::Duration,
};
use uuid::Uuid;

const BLOCK: usize = 512 * 1024;
const MAX_COPY: u64 = 2 * 1024 * 1024 * 1024;
const IDLE: Duration = Duration::from_secs(90);
const MAX_SESSIONS: usize = 8;

struct Outgoing {
    allow_lan: bool,
    file: File,
    owner: Option<(Uuid, Uuid, bool)>,
    total: u64,
    offset: u64,
}

enum Session {
    Preparing,
    Sending(Outgoing),
    Receiving {
        source: Uuid,
        claim: Uuid,
        lan: bool,
        file: File,
        total: Option<u64>,
        offset: u64,
    },
    Publishing,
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
                    Session::Preparing
                        | Session::Sending(_)
                        | Session::Receiving { .. }
                        | Session::Publishing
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
    fn permits_copy(&self) -> Result<()> {
        if !preferences::load(self.library.home())?.allow_lan_score_copy {
            return Err(AppError::new(ErrorCode::Forbidden, "score-copy-disabled"));
        }
        Ok(())
    }

    pub(crate) fn reap_copies(&self) {
        if let Ok(mut sessions) = self.copies.sessions() {
            if !sessions.is_empty() && self.permits_copy().is_err() {
                for (_, state) in sessions.values_mut() {
                    if let Session::Sending(out) = state {
                        out.allow_lan = false;
                    }
                    if matches!(
                        state,
                        Session::Receiving { lan: true, .. }
                            | Session::Sending(Outgoing {
                                owner: Some((_, _, true)),
                                ..
                            })
                    ) {
                        *state = Session::Closed;
                    }
                }
            }
        }
    }

    fn prepare_copy(&self, offer: ScoreOffer, id: DocumentId) -> Result<ScoreCopyResult> {
        if offer.source.to_string() != self.local_info.instance_id {
            return Err(expired());
        }
        let allow_lan = self.permits_copy().is_ok();
        self.copies.reserve(offer.ticket, Session::Preparing)?;
        let export = (|| -> Result<Outgoing> {
            let mut file = tempfile::tempfile().map_err(storage)?;
            self.library.export_score_copy(id, &mut file, |hash| {
                let state = self.state();
                state
                    .selections
                    .get(&id)
                    .filter(|s| s.selection.source_hash == *hash)
                    .map(|s| {
                        (
                            s.selection.annotations.clone(),
                            s.annotation_regions.clone(),
                        )
                    })
                    .unwrap_or_default()
            })?;
            let total = file.metadata().map_err(storage)?.len();
            if total > MAX_COPY {
                return Err(invalid("score copy too large"));
            }
            Ok(Outgoing {
                allow_lan,
                file,
                total,
                offset: 0,
                owner: None,
            })
        })();
        let mut sessions = self.copies.sessions()?;
        let slot = sessions.get_mut(&offer.ticket).ok_or_else(expired)?;
        if !matches!(slot.1, Session::Preparing) {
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

    /// Only the private local socket can set lan=false.
    pub(crate) fn read_copy(&self, request: ScoreClaim, lan: bool) -> Result<Option<ScoreChunk>> {
        self.available()?;
        if request.offer.source.to_string() != self.local_info.instance_id
            || request.target == request.offer.source
        {
            return Err(expired());
        }
        if lan {
            self.permits_copy()?;
        }
        let mut sessions = self.copies.sessions()?;
        let Some((at, slot)) = sessions.get_mut(&request.offer.ticket) else {
            return Ok(None);
        };
        let out = match slot {
            Session::Preparing => return Ok(None),
            Session::Sending(out) => out,
            Session::Failed(error) => return Err(error.clone()),
            _ => return Err(expired()),
        };
        if lan && !out.allow_lan {
            return Err(AppError::new(ErrorCode::Forbidden, "score-copy-disabled"));
        }
        let owner = (request.target, request.claim, lan);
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
                if let Some((_, slot)) = sessions.get_mut(&ticket) {
                    if !matches!(slot, Session::Finished(..)) {
                        *slot = Session::Closed;
                    }
                }
                Ok(ScoreCopyResult::Ready)
            }
            ScoreCopyRequest::Receive { request } => self.receive_copy(request, None),
            ScoreCopyRequest::Append { request, chunk } => self.receive_copy(request, Some(chunk)),
        }
    }

    fn receive_copy(
        &self,
        request: ScoreClaim,
        relay: Option<ScoreChunk>,
    ) -> Result<ScoreCopyResult> {
        if request.target.to_string() != self.local_info.instance_id {
            return Err(expired());
        }
        if request.target == request.offer.source {
            return Err(invalid("score-copy-self"));
        }
        let ticket = request.offer.ticket;
        let lan = match self.copies.sessions()?.get(&ticket) {
            Some((_, Session::Finished(id, title))) => {
                return Ok(ScoreCopyResult::Copied {
                    document_id: *id,
                    title: title.clone(),
                })
            }
            Some((
                _,
                Session::Receiving {
                    source,
                    claim,
                    lan,
                    offset,
                    ..
                },
            )) if *source == request.offer.source
                && *claim == request.claim
                && *offset == request.offset =>
            {
                Some(*lan)
            }
            None if request.offset == 0 && relay.is_none() => None,
            _ => return Err(expired()),
        };
        let chunk = if let Some(chunk) = relay {
            if lan != Some(true) {
                return Err(expired());
            }
            chunk
        } else {
            if lan == Some(true) {
                return Err(expired());
            }
            let local = tokio::runtime::Handle::current().block_on(ipc::read_score_copy(&request));
            match local {
                Ok(Some(chunk)) => chunk,
                Ok(None) => return Ok(ScoreCopyResult::Waiting),
                Err(e) if e.code == ErrorCode::RuntimeUnavailable && lan.is_none() => {
                    self.permits_copy()?;
                    self.start_receiving(&request, true)?;
                    return Ok(ScoreCopyResult::Relay);
                }
                Err(e) => return Err(e),
            }
        };
        if lan.is_none() {
            self.start_receiving(&request, false)?;
        }
        let is_lan = lan == Some(true);
        if is_lan {
            self.permits_copy()?;
        }
        let bytes = STANDARD
            .decode(chunk.data)
            .map_err(|_| invalid("invalid score copy block"))?;
        if chunk.total > MAX_COPY
            || bytes.is_empty()
            || bytes.len() > BLOCK
            || request.offset + bytes.len() as u64 > chunk.total
        {
            return Err(invalid("invalid score copy size"));
        }
        let mut sessions = self.copies.sessions()?;
        let (at, state) = sessions.get_mut(&ticket).ok_or_else(expired)?;
        let Session::Receiving {
            file,
            total,
            offset,
            claim,
            lan,
            ..
        } = state
        else {
            return Err(expired());
        };
        if *offset != request.offset
            || *claim != request.claim
            || *lan != is_lan
            || *total.get_or_insert(chunk.total) != chunk.total
        {
            return Err(expired());
        }
        file.write_all(&bytes).map_err(storage)?;
        *offset += bytes.len() as u64;
        *at = Instant::now();
        if *offset < chunk.total {
            return Ok(ScoreCopyResult::Progress {
                offset: *offset,
                total: chunk.total,
            });
        }
        let Session::Receiving { mut file, .. } = std::mem::replace(state, Session::Publishing)
        else {
            unreachable!()
        };
        drop(sessions);
        let copy = self
            .library
            .import_score_copy(&mut file, context::validate_annotations, || {
                if is_lan {
                    self.permits_copy()?;
                }
                if !matches!(
                    self.copies.sessions()?.get(&ticket),
                    Some((_, Session::Publishing))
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
        let hash = copy.workspace_hash;
        if !copy.annotations.is_empty() {
            let mut state = self.state();
            state.observed.insert(id, hash.clone());
            state.selections.insert(
                id,
                SelectionState {
                    selection: Selection {
                        document_id: id,
                        source_hash: hash.clone(),
                        targets: vec![],
                        annotations: copy.annotations,
                    },
                    regions: vec![],
                    annotation_regions: copy.annotation_regions,
                },
            );
        }
        self.copies.sessions()?.insert(
            ticket,
            (Instant::now(), Session::Finished(id, copy.title.clone())),
        );
        self.emit("document-created", Some(id), Some(hash), json!({}));
        Ok(ScoreCopyResult::Copied {
            document_id: id,
            title: copy.title,
        })
    }

    fn start_receiving(&self, request: &ScoreClaim, lan: bool) -> Result<()> {
        self.copies.reserve(
            request.offer.ticket,
            Session::Receiving {
                source: request.offer.source,
                claim: request.claim,
                lan,
                file: tempfile::tempfile().map_err(storage)?,
                total: None,
                offset: 0,
            },
        )
    }
}

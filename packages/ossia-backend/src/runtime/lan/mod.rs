//! Device approval is owned by the resident backend. Only its local IPC
//! endpoint may enumerate requests, approve devices or revoke access.
use crate::{AppError, ErrorCode, Result, invalid, storage};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

mod copy;
pub(crate) use copy::CopyError;
mod discovery;
pub(crate) mod transport;
pub(crate) use discovery::advertise;
use transport::Authority;

pub(crate) struct Lan {
    pub(crate) authority: Authority,
    state: Mutex<State>,
    path: PathBuf,
}

struct State {
    copies: copy::Copies,
    registry: Registry,
    requests: HashMap<Uuid, Request>,
    commitments: HashMap<Uuid, (String, i64)>,
    starts: VecDeque<std::time::Instant>,
    jobs: HashMap<Uuid, VecDeque<crate::JobId>>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Registry {
    name: String,
    devices: Vec<Device>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Device {
    id: Uuid,
    name: String,
    digest: String,
    last_seen: i64,
    browser: bool,
}

struct Request {
    name: String,
    code: String,
    expires: i64,
    decision: Option<bool>,
    browser: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    action: String,
    value: String,
}

fn save(path: &Path, data: &impl Serialize) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(storage)?;
    serde_json::to_writer(&file, data).map_err(storage)?;
    file.as_file_mut().sync_all().map_err(storage)?;
    file.persist(path).map_err(storage)?;
    Ok(())
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn label(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 63 || name.chars().any(char::is_control) {
        return Err(invalid("expected a device name of 1 to 63 bytes"));
    }
    Ok(name.into())
}

fn digest(value: &str) -> String {
    crate::ContentHash::of(value.as_bytes()).to_string()
}

impl Lan {
    pub(crate) fn open(home: &Path) -> Result<Self> {
        let path = home.join("lan-devices.json");
        let registry = if path.try_exists().map_err(storage)? {
            serde_json::from_reader(std::fs::File::open(&path).map_err(storage)?)
                .map_err(storage)?
        } else {
            let name = hostname::get()
                .ok()
                .and_then(|s| s.into_string().ok())
                .and_then(|s| label(s.trim_end_matches(".local")).ok())
                .unwrap_or_else(|| "Ossia".into());
            Registry {
                name,
                devices: vec![],
            }
        };
        Ok(Self {
            authority: Authority::open(home)?,
            state: Mutex::new(State {
                copies: Default::default(),
                registry,
                requests: HashMap::new(),
                commitments: HashMap::new(),
                starts: Default::default(),
                jobs: HashMap::new(),
            }),
            path,
        })
    }

    pub(crate) fn name(&self) -> String {
        self.state.lock().unwrap().registry.name.clone()
    }

    /// Bind the native client's secret UUID and pinned issuer before revealing
    /// the random challenge. Both sides then compute the display code independently.
    pub(crate) fn prepare(&self, commitment: String) -> Result<Uuid> {
        let mut state = self.state.lock().unwrap();
        let now = now();
        state.commitments.retain(|_, (_, expiry)| *expiry > now);
        if state.commitments.len() >= 32
            || commitment.len() != 64
            || !commitment.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(invalid("invalid or too many pairing commitments"));
        }
        let nonce = Uuid::new_v4();
        state.commitments.insert(nonce, (commitment, now + 30_000));
        Ok(nonce)
    }

    pub(crate) fn start(
        &self,
        id: Uuid,
        name: &str,
        browser: bool,
        nonce: Option<Uuid>,
    ) -> Result<Value> {
        let mut state = self.state.lock().unwrap();
        let now = now();
        state.requests.retain(|_, p| p.expires > now);
        while state
            .starts
            .front()
            .is_some_and(|t| t.elapsed().as_secs() >= 60)
        {
            state.starts.pop_front();
        }
        if state.starts.len() >= 20
            || state.requests.len() >= 16
            || state.requests.contains_key(&id)
            || id.get_version_num() != 4
        {
            return Err(invalid("invalid or too many pairing requests"));
        }
        let name = label(name)?;
        let nonce = match (browser, nonce) {
            (true, None) => Uuid::new_v4(),
            (false, Some(nonce)) => {
                let expected = digest(&format!("{id}{}", self.authority.pem));
                if !state
                    .commitments
                    .remove(&nonce)
                    .is_some_and(|(commitment, expiry)| expiry > now && commitment == expected)
                {
                    return Err(invalid("invalid pairing commitment"));
                }
                nonce
            }
            _ => return Err(invalid("invalid pairing challenge")),
        };
        let hash = Sha256::digest(format!("{id}{}{nonce}", self.authority.pem));
        let code = format!(
            "{:06}",
            u32::from_be_bytes(hash[..4].try_into().unwrap()) % 1_000_000
        );
        state.starts.push_back(std::time::Instant::now());
        state.requests.insert(
            id,
            Request {
                name,
                code: code.clone(),
                expires: now + 120_000,
                decision: None,
                browser,
            },
        );
        Ok(json!({"requestId":id,"code":code,"nonce":nonce}))
    }

    pub(crate) fn poll(
        &self,
        id: Uuid,
        browser: bool,
        cancel: bool,
    ) -> Result<(Value, Option<String>)> {
        let mut state = self.state.lock().unwrap();
        let Some(request) = state.requests.get(&id).filter(|p| p.browser == browser) else {
            return Ok((json!({"state":"expired"}), None));
        };
        if cancel || request.expires <= now() {
            state.requests.remove(&id);
            return Ok((json!({"state":"expired"}), None));
        }
        match request.decision {
            None => Ok((json!({"state":"pending"}), None)),
            Some(false) => {
                state.requests.remove(&id);
                Ok((json!({"state":"denied"}), None))
            }
            Some(true) => {
                // The client-chosen request ID is a one-time capability.
                // Management receives a distinct ID for each issued credential.
                let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
                let mut updated = state.registry.clone();
                updated.devices.push(Device {
                    id: Uuid::new_v4(),
                    name: request.name.clone(),
                    digest: digest(&token),
                    last_seen: now(),
                    browser,
                });
                save(&self.path, &updated)?;
                state.registry = updated;
                state.requests.remove(&id);
                Ok((json!({"state":"approved"}), Some(token)))
            }
        }
    }

    pub(crate) fn authenticate(&self, token: &str, browser: bool) -> Option<Uuid> {
        if token.len() != 64 {
            return None;
        }
        let hash = digest(token);
        let mut state = self.state.lock().unwrap();
        let device = state
            .registry
            .devices
            .iter_mut()
            .find(|d| d.browser == browser && d.digest == hash)?;
        device.last_seen = now();
        Some(device.id)
    }

    // Only the submitting device may inspect its jobs or download their results.
    // Limit each device independently so heavy imports cannot evict another device's jobs.
    pub(crate) fn remember_job(&self, device: Uuid, job: crate::JobId) {
        let mut state = self.state.lock().unwrap();
        if !state.registry.devices.iter().any(|d| d.id == device) {
            return;
        }
        let jobs = state.jobs.entry(device).or_default();
        if jobs.len() == 2048 {
            jobs.pop_front();
        }
        jobs.push_back(job);
    }

    pub(crate) fn owns_job(&self, device: Uuid, job: crate::JobId) -> bool {
        self.state
            .lock()
            .unwrap()
            .jobs
            .get(&device)
            .is_some_and(|jobs| jobs.contains(&job))
    }

    pub(crate) fn active(&self, id: Uuid) -> bool {
        self.state
            .lock()
            .unwrap()
            .registry
            .devices
            .iter()
            .any(|d| d.id == id)
    }

    pub(crate) fn manage(&self, change: Option<Change>) -> Result<Value> {
        let mut state = self.state.lock().unwrap();
        let now = now();
        state.requests.retain(|_, p| p.expires > now);
        state.copies.reap(now);
        if let Some(change) = change {
            match change.action.as_str() {
                "approveCopy" | "denyCopy" => {
                    let id = change
                        .value
                        .parse()
                        .map_err(|_| invalid("invalid copy request"))?;
                    state.copies.decide(id, change.action == "approveCopy")?;
                }
                "approve" | "deny" => {
                    let id = change
                        .value
                        .parse::<Uuid>()
                        .map_err(|_| invalid("invalid request"))?;
                    let pending = state
                        .requests
                        .get_mut(&id)
                        .filter(|p| p.decision.is_none())
                        .ok_or_else(|| {
                            AppError::new(ErrorCode::NotFound, "pairing request expired")
                        })?;
                    pending.decision = Some(change.action == "approve");
                }
                "rename" | "revoke" => {
                    let mut updated = state.registry.clone();
                    if change.action == "rename" {
                        updated.name = label(&change.value)?;
                    } else {
                        let id = change
                            .value
                            .parse::<Uuid>()
                            .map_err(|_| invalid("invalid device"))?;
                        updated.devices.retain(|d| d.id != id);
                        state.jobs.remove(&id);
                        state.copies.revoke(id);
                    }
                    save(&self.path, &updated)?;
                    state.registry = updated;
                }
                _ => return Err(invalid("invalid device action")),
            }
        }
        let mut pending = state
            .requests
            .iter()
            .filter(|(_, p)| p.decision.is_none())
            .collect::<Vec<_>>();
        pending.sort_by_key(|(_, p)| p.expires);
        let pending = pending
            .into_iter()
            .map(|(id, p)| json!({"id":id,"name":p.name,"code":p.code,"expiresAt":p.expires}))
            .collect::<Vec<_>>();
        let devices = state
            .registry
            .devices
            .iter()
            .map(|d| json!({"id":d.id,"name":d.name,"lastSeen":d.last_seen}))
            .collect::<Vec<_>>();
        Ok(
            json!({"enabled":true,"name":state.registry.name,"pending":pending,"devices":devices,"copies":state.copies.pending()}),
        )
    }
}

#[cfg(test)]
#[path = "../../../tests/runtime/lan/mod.rs"]
mod tests;

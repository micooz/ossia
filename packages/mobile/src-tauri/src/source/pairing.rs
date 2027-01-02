//! Discover a desktop by address. Only send private data on a connection
//! anchored exclusively in the certificate confirmed during pairing.
use super::{
    ContentHash, DocumentId, Error, Link, MIB, SocketAddrV4, Target, Uuid,
    network::{Scope, client, get, send},
};
use reqwest::{
    Certificate, Method,
    blocking::{Client, RequestBuilder},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize)]
struct Credential {
    root: String,
    token: Option<String>,
}

#[cfg(all(target_vendor = "apple", not(test)))]
mod credentials {
    use super::*;
    use security_framework::passwords::{get_generic_password, set_generic_password};
    const SERVICE: &str = "dev.ossia.mobile.library";
    pub(super) fn read(id: Uuid) -> Result<Option<Credential>, Error> {
        match get_generic_password(SERVICE, &id.to_string()) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| Error::Corrupt),
            Err(error) if error.code() == -25300 => Ok(None),
            Err(_) => Err(Error::Storage),
        }
    }
    pub(super) fn save(id: Uuid, value: &Credential) -> Result<(), Error> {
        let data = serde_json::to_vec(value).map_err(|_| Error::Storage)?;
        set_generic_password(SERVICE, &id.to_string(), &data).map_err(|_| Error::Storage)
    }
}

// Other targets only run the browser development harness. Never persist
// credentials on a platform without a system secret store.
#[cfg(all(not(target_vendor = "apple"), not(test)))]
mod credentials {
    use super::*;
    pub(super) fn read(_: Uuid) -> Result<Option<Credential>, Error> {
        Ok(None)
    }
    pub(super) fn save(_: Uuid, _: &Credential) -> Result<(), Error> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
#[path = "../../tests/source/credentials.rs"]
mod credentials;

pub(super) fn revoke(id: Uuid) -> Result<(), Error> {
    if let Some(mut value) = credentials::read(id)? {
        value.token = None;
        credentials::save(id, &value)?;
    }
    Ok(())
}

pub(super) struct Session {
    client: Client,
    desktop: Option<(SocketAddrV4, String)>,
}

fn pinned(root: &str) -> Result<Client, Error> {
    let cert = Certificate::from_pem(root.as_bytes()).map_err(|_| Error::Incompatible)?;
    Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .tls_certs_only([cert])
        .build()
        .map_err(|_| Error::Incompatible)
}

impl Session {
    pub(super) fn website() -> Result<Self, Error> {
        Ok(Self {
            client: client()?,
            desktop: None,
        })
    }

    pub(super) fn authorized(address: SocketAddrV4, id: Uuid) -> Result<Self, Error> {
        #[cfg(test)]
        if address.ip().is_loopback() {
            return Self::website();
        }
        let saved = credentials::read(id)?.ok_or(Error::Unauthorized)?;
        Ok(Self {
            client: pinned(&saved.root)?,
            desktop: Some((address, saved.token.ok_or(Error::Unauthorized)?)),
        })
    }

    pub(super) fn request(&self, method: Method, url: &str) -> Result<RequestBuilder, Error> {
        match &self.desktop {
            None => Ok(self.client.request(method, url)),
            Some((address, token)) => {
                let path = url
                    .strip_prefix(&format!("http://{address}/"))
                    .ok_or(Error::SourceChanged)?;
                Ok(self
                    .client
                    .request(method, format!("https://{address}/{path}"))
                    .bearer_auth(token))
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LibraryInfo {
    pub library_id: Uuid,
    pub name: String,
    pub address: String,
    #[serde(skip_deserializing)]
    pub authorized: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    library_id: Uuid,
    name: String,
    tls_root: String,
}

pub(crate) struct Probe {
    pub info: LibraryInfo,
    host: SocketAddrV4,
    root: String,
}

fn address(url: &str) -> Result<SocketAddrV4, Error> {
    // Reuse the same host and port validation as the single-score scanner.
    let raw = url.trim();
    let link = if raw.contains('?') {
        Link::parse(raw)?
    } else {
        Link::parse(&format!(
            "{}/scores?documentId={}",
            raw.strip_suffix('/').unwrap_or(raw),
            DocumentId::new()
        ))?
    };
    match link.0 {
        Target::Desktop(host, ..) => Ok(host),
        _ => Err(Error::Invalid),
    }
}

impl LibraryInfo {
    pub(crate) fn check(&mut self) -> Result<(), Error> {
        self.authorized =
            credentials::read(self.library_id)?.is_some_and(|item| item.token.is_some());
        Ok(())
    }

    pub(crate) fn remote(&self, offset: usize) -> Result<RemotePage, Error> {
        let host = address(&self.address)?;
        let session = Session::authorized(host, self.library_id)?;
        let url = format!("http://{host}/api/v1/library/scores?limit=100&offset={offset}");
        let raw = send(
            session.request(Method::GET, &url)?,
            Scope::Desktop(self.library_id),
            4 * MIB,
            Instant::now() + Duration::from_secs(20),
        )?;
        let page: ossia_types::ManagementScorePage =
            serde_json::from_slice(&raw).map_err(|_| Error::Corrupt)?;
        if page.offset != offset
            || page.items.len() > 100
            || page
                .next_offset
                .is_some_and(|n| n <= offset || n != offset.saturating_add(page.items.len()))
        {
            return Err(Error::Corrupt);
        }
        let items = page
            .items
            .into_iter()
            .map(|item| RemoteScore {
                url: Link(Target::Desktop(
                    host,
                    item.document_id,
                    Some(self.library_id),
                ))
                .url(),
                document_id: item.document_id,
                title: item.title,
                updated_at: item.updated_at,
            })
            .collect();
        Ok(RemotePage {
            items,
            total: page.total,
            next_offset: page.next_offset,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemotePage {
    items: Vec<RemoteScore>,
    total: usize,
    next_offset: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteScore {
    document_id: DocumentId,
    title: String,
    url: String,
    updated_at: String,
}

#[derive(Serialize)]
pub(crate) struct Pairing {
    pub id: Uuid,
    code: String,
}

impl Probe {
    pub(crate) fn fetch(url: &str) -> Result<Self, Error> {
        let host = address(url)?;
        let bytes = get(
            &client()?,
            Scope::Identity,
            format!("http://{host}/api/v1/library/identity"),
            16384,
            Instant::now() + Duration::from_secs(5),
        )?;
        let Identity {
            library_id,
            name,
            tls_root,
        } = serde_json::from_slice(&bytes).map_err(|_| Error::Incompatible)?;
        if library_id.is_nil()
            || name.trim().is_empty()
            || name.chars().count() > 200
            || name.chars().any(char::is_control)
        {
            return Err(Error::Corrupt);
        }
        let mut info = LibraryInfo {
            library_id,
            name,
            address: format!("http://{host}"),
            authorized: false,
        };
        if let Some(saved) = credentials::read(library_id)? {
            if saved.root != tls_root {
                return Err(Error::SourceChanged);
            }
            if saved.token.is_some() {
                // Do not adopt a discovered address until the pinned TLS
                // endpoint has proved that it really is the same library.
                match info.remote(0) {
                    Ok(_) => info.authorized = true,
                    Err(Error::Unauthorized) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(Self {
            info,
            host,
            root: tls_root,
        })
    }

    fn post(&self, path: &str, body: serde_json::Value) -> Result<serde_json::Value, Error> {
        let request = pinned(&self.root)?
            .post(format!("https://{}/api/v1/pair/{path}", self.host))
            .header("content-type", "application/json")
            .body(body.to_string());
        let bytes = send(
            request,
            Scope::Identity,
            16384,
            Instant::now() + Duration::from_secs(15),
        )?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)
    }

    pub(crate) fn start(&self, name: String) -> Result<Pairing, Error> {
        let id = Uuid::new_v4();
        // Commit to the request and the observed root before learning
        // the server challenge. Never retry with the old one-step protocol.
        let commitment = ContentHash::of(format!("{id}{}", self.root).as_bytes());
        let prepared = self.post("prepare", serde_json::json!({"commitment":commitment}))?;
        let nonce = Self::challenge(&prepared)?;
        let value = self.post(
            "start",
            serde_json::json!({"requestId":id,"name":name,"nonce":nonce}),
        )?;
        self.confirm(id, nonce, &value)
    }

    fn challenge(value: &serde_json::Value) -> Result<Uuid, Error> {
        let raw = value["nonce"].as_str().ok_or(Error::Corrupt)?;
        let nonce = Uuid::parse_str(raw).map_err(|_| Error::Corrupt)?;
        if nonce.get_version() != Some(uuid::Version::Random)
            || nonce.get_variant() != uuid::Variant::RFC4122
            || nonce.to_string() != raw
        {
            return Err(Error::Corrupt);
        }
        Ok(nonce)
    }

    fn confirm(&self, id: Uuid, nonce: Uuid, value: &serde_json::Value) -> Result<Pairing, Error> {
        if value["nonce"] != nonce.to_string() {
            return Err(Error::SourceChanged);
        }
        let digest = ContentHash::of(format!("{id}{}{nonce}", self.root).as_bytes());
        let code = format!(
            "{:06}",
            u32::from_str_radix(&digest.as_str()[..8], 16).map_err(|_| Error::Corrupt)? % 1_000_000
        );
        if value["requestId"] != id.to_string() || value["code"] != code {
            return Err(Error::SourceChanged);
        }
        Ok(Pairing { id, code })
    }

    pub(crate) fn cancel(&self, id: Uuid) -> Result<(), Error> {
        self.post("cancel", serde_json::json!({"requestId":id}))?;
        Ok(())
    }

    pub(crate) fn poll(&self, id: Uuid) -> Result<Option<String>, Error> {
        let value = self.post("poll", serde_json::json!({"requestId":id}))?;
        match value["state"].as_str() {
            Some("pending") => Ok(None),
            Some("denied") => Err(Error::Denied),
            Some("expired") => Err(Error::Expired),
            Some("approved") => value["token"]
                .as_str()
                .filter(|token| !token.is_empty())
                .map(|token| Some(token.to_owned()))
                .ok_or(Error::Corrupt),
            _ => Err(Error::Corrupt),
        }
    }

    pub(crate) fn approve(&self, token: String) -> Result<LibraryInfo, Error> {
        let mut info = self.info.clone();
        credentials::save(
            info.library_id,
            &Credential {
                root: self.root.clone(),
                token: Some(token),
            },
        )?;
        info.authorized = true;
        Ok(info)
    }
}

#[cfg(test)]
#[path = "../../tests/source/pairing.rs"]
mod tests;

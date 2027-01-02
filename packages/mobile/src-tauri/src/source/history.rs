//! Bound version enumeration and historical renders to one verified desktop.
use super::*;
use network::{Scope, send};
use ossia_types::{Drawing, Job, JobOutcome, JobState, Version, VersionId, VersionPage};
use pairing::Session;
use std::{collections::HashSet, time::Instant};

impl Link {
    pub(crate) fn versions(&self) -> Result<Vec<Version>, Error> {
        let Target::Desktop(host, doc, Some(_)) = self.0 else {
            return Err(Error::Unverified);
        };
        let get = self.requests(Duration::from_secs(60))?;
        versions(doc, |offset| {
            let url =
                format!("http://{host}/api/v1/documents/{doc}/versions?limit=200&offset={offset}");
            serde_json::from_slice(&get(url, 4 * MIB)?).map_err(|_| Error::Corrupt)
        })
    }

    pub(crate) fn historical_snapshot(
        &self,
        version: &Version,
        title: Title,
    ) -> Result<Snapshot, Error> {
        let Target::Desktop(host, doc, Some(id)) = self.0 else {
            return Err(Error::Unverified);
        };
        if version.document_id != doc {
            return Err(Error::SourceChanged);
        }
        let session = Session::authorized(host, id)?;
        let url = format!(
            "http://{host}/api/v1/documents/{doc}/versions/{}/render",
            version.version_id
        );
        let deadline = Instant::now() + Duration::from_secs(180);
        let bytes = send(
            session
                .request(reqwest::Method::POST, &url)?
                .header("content-type", "application/json")
                .body("{}"),
            Scope::Desktop(id),
            4 * MIB,
            deadline,
        )?;
        let job: Job = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        let url = format!("http://{host}/api/v1/jobs/{}", job.job_id);
        let get = |url: &str, limit| {
            send(
                session.request(reqwest::Method::GET, url)?,
                Scope::Desktop(id),
                limit,
                deadline,
            )
        };
        let mut current = job;
        let job_id = current.job_id;
        loop {
            if current.document_id != Some(doc)
                || current.job_id != job_id
                || current.kind != "version-render"
            {
                return Err(Error::SourceChanged);
            }
            match current.state {
                JobState::Done => break,
                JobState::Queued | JobState::Running => {}
                _ => return Err(Error::Incomplete),
            }
            std::thread::sleep(Duration::from_millis(350));
            current = serde_json::from_slice::<JobOutcome>(&get(&url, 4 * MIB)?)
                .map_err(|_| Error::Corrupt)?
                .job;
        }
        let render: RenderReference =
            serde_json::from_value(current.result.ok_or(Error::Incomplete)?)
                .map_err(|_| Error::Corrupt)?;
        if render.manifest.source_hash != version.source_hash {
            return Err(Error::VersionChanged);
        }
        let settings = settings(host, doc, |url, limit| get(&url, limit))?;
        let snapshot = Snapshot {
            title,
            revision: private_revision(&render.render_key, &settings)?,
            render,
            head: Some(version.version_id),
            draft: false,
        };
        snapshot.validate()?;
        Ok(snapshot)
    }

    pub(crate) fn historical_drawing(
        &self,
        key: &ContentHash,
        version: VersionId,
        change: Option<&Drawing>,
    ) -> Result<Drawing, Error> {
        let Target::Desktop(host, doc, Some(id)) = self.0 else {
            return Err(Error::Unverified);
        };
        let session = Session::authorized(host, id)?;
        let url = format!("http://{host}/api/v1/documents/{doc}/drawing/{key}?version={version}");
        let request = match change {
            None => session.request(reqwest::Method::GET, &url)?,
            Some(drawing) => session
                .request(reqwest::Method::PUT, &url)?
                .header("content-type", "application/json")
                .body(serde_json::to_vec(drawing).map_err(|_| Error::Corrupt)?),
        };
        let bytes = send(
            request,
            Scope::Desktop(id),
            34 * MIB,
            Instant::now() + Duration::from_secs(20),
        )?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)
    }
}

/// An inconsistent page is never evidence of a deleted version.
fn versions(
    doc: DocumentId,
    mut page: impl FnMut(usize) -> Result<VersionPage, Error>,
) -> Result<Vec<Version>, Error> {
    let mut ids = HashSet::new();
    let mut items = Vec::new();
    let mut expected = None;
    loop {
        let part = page(items.len())?;
        if part.offset != items.len()
            || part.items.len() > 200
            || expected.is_some_and(|n| n != part.total)
            || !part
                .items
                .iter()
                .all(|v| v.document_id == doc && ids.insert(v.version_id))
        {
            return Err(Error::VersionChanged);
        }
        expected = Some(part.total);
        items.extend(part.items);
        match part.next_offset {
            None if items.len() == part.total => return Ok(items),
            Some(n) if n > part.offset && n == items.len() && n < part.total => {}
            _ => return Err(Error::VersionChanged),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/source/history.rs"]
mod tests;

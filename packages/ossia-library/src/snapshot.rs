//! A copy consists of a length-prefixed manifest, unique source blobs in first
//! reference order, the raw imported original, and a SHA-256 of all prior bytes.
use crate::*;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{self, Read, Seek, Write},
};

#[cfg(test)]
#[path = "../tests/snapshot.rs"]
mod tests;

const FORMAT: u32 = 1;
const STAGING: &str = "imports/score-copies";
const MAX_RECORD: usize = 64 * 1024 * 1024;

/// Newly published score and the source-bound annotations to restore in its runtime.
pub struct CopiedScore {
    pub document_id: DocumentId,
    pub title: String,
    pub workspace_hash: ContentHash,
    pub annotations: Vec<SelectionAnnotation>,
    pub annotation_regions: Vec<SelectionRegion>,
}

fn sources(snapshot: &ScoreSnapshot) -> impl Iterator<Item = &ContentHash> {
    let mut seen = HashSet::new();
    [&snapshot.initial_hash, &snapshot.workspace_hash]
        .into_iter()
        .chain(snapshot.versions.iter().map(|v| &v.source_hash))
        .filter(move |hash| seen.insert(*hash))
}

fn write_record(file: &mut File, bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_RECORD {
        return Err(AppError::invalid("score copy record too large"));
    }
    file.write_all(&(bytes.len() as u32).to_be_bytes())
        .map_err(storage_error)?;
    file.write_all(bytes).map_err(storage_error)
}

fn read_record(file: &mut File) -> Result<Vec<u8>> {
    let mut size = [0; 4];
    file.read_exact(&mut size).map_err(storage_error)?;
    let size = u32::from_be_bytes(size) as usize;
    if size > MAX_RECORD {
        return Err(AppError::invalid("score copy record too large"));
    }
    let mut data = Vec::new();
    file.take(size as u64)
        .read_to_end(&mut data)
        .map_err(storage_error)?;
    if data.len() != size {
        return Err(AppError::invalid("incomplete score copy"));
    }
    Ok(data)
}

fn checksum(file: &mut File, len: u64) -> Result<[u8; 32]> {
    file.rewind().map_err(storage_error)?;
    let mut input = file.take(len);
    let mut buffer = vec![0; 128 * 1024];
    let mut digest = Sha256::new();
    loop {
        let count = input.read(&mut buffer).map_err(storage_error)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest.finalize().into())
}

fn validate(snapshot: &ScoreSnapshot) -> Result<()> {
    if snapshot.format_version != FORMAT {
        return Err(AppError::new(
            ErrorCode::RuntimeIncompatible,
            "unsupported score copy format",
        ));
    }
    if snapshot.title.trim().is_empty() || snapshot.title.chars().any(char::is_control) {
        return Err(AppError::invalid("invalid score title"));
    }
    let mut previous = None;
    let mut seq = 0;
    let mut ids = HashSet::new();
    for version in &snapshot.versions {
        if version.seq <= seq
            || version.seq >= i64::MAX as u64
            || previous != version.parent_version_id
            || !ids.insert(version.version_id)
            || version.document_id != snapshot.versions[0].document_id
        {
            return Err(AppError::invalid("invalid score version history"));
        }
        seq = version.seq;
        previous = Some(version.version_id);
    }
    if previous != snapshot.head_version_id {
        return Err(AppError::invalid("invalid score head"));
    }
    if let Some(drawing) = &snapshot.drawing {
        documents::drawing::validate(drawing)?;
    }
    if let Some(settings) = &snapshot.settings {
        documents::score_settings::validate(settings)?;
    }
    Ok(())
}

fn copy_title(conn: &Connection, title: &str) -> Result<String> {
    let mut query = conn
        .prepare("SELECT title FROM documents")
        .map_err(storage_error)?;
    let names = query
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(storage_error)?
        .collect::<rusqlite::Result<HashSet<_>>>()
        .map_err(storage_error)?;
    let mut candidate = title.to_owned();
    let mut number = 2;
    while names.contains(&candidate) {
        let suffix = format!(" ({number})");
        candidate = title.chars().take(200 - suffix.len()).collect();
        candidate.push_str(&suffix);
        number += 1;
    }
    Ok(candidate)
}

impl Library {
    /// Capture the workspace and committed sources without taking over an edit.
    pub fn export_score_copy(
        &self,
        document: DocumentId,
        file: &mut File,
        annotations: impl FnOnce(&ContentHash) -> (Vec<SelectionAnnotation>, Vec<SelectionRegion>),
    ) -> Result<()> {
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        let doc = db::document(&tx, document)?;
        self.no_intent(&tx, document)?;
        let workspace = self.snapshot(&doc)?;
        let (annotations, annotation_regions) = annotations(workspace.source_hash());
        let (format, drawing, settings) = tx
            .query_row(
                "SELECT input_format,drawings.body,score_settings.body FROM documents
             LEFT JOIN drawings USING(document_id) LEFT JOIN score_settings USING(document_id)
             WHERE document_id=?1",
                [document.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                },
            )
            .map_err(storage_error)?;
        let input_format: InputFormat = db::decode(format)?;
        let mut original = File::open(self.store.path(&format!(
            "documents/{document}/original/{}",
            input_format.original_name()
        ))?)
        .map_err(storage_error)?;
        if !original.metadata().map_err(storage_error)?.is_file() {
            return Err(storage_error("invalid original"));
        }
        let versions = tx
            .prepare("SELECT body FROM versions WHERE document_id=?1 ORDER BY seq")
            .map_err(storage_error)?
            .query_map([document.to_string()], |row| row.get(0))
            .map_err(storage_error)?
            .map(|row| db::decode(row.map_err(storage_error)?))
            .collect::<Result<Vec<_>>>()?;
        let snapshot = ScoreSnapshot {
            format_version: FORMAT,
            title: doc.title.clone(),
            input_format,
            initial_hash: doc.initial_hash.clone(),
            workspace_hash: workspace.source_hash().clone(),
            head_version_id: doc.head,
            versions,
            drawing: drawing.map(db::decode).transpose()?,
            settings: settings.map(db::decode).transpose()?,
            annotations,
            annotation_regions,
        };
        validate(&snapshot)?;
        write_record(file, &serde_json::to_vec(&snapshot).map_err(storage_error)?)?;
        for hash in sources(&snapshot) {
            if hash == workspace.source_hash() {
                write_record(file, workspace.bytes())?;
            } else {
                write_record(file, &self.store.get(hash)?)?;
            }
        }
        self.expect_snapshot(&doc, workspace.source_hash())?;
        tx.commit().map_err(storage_error)?;
        drop(conn);
        let original_size = original.metadata().map_err(storage_error)?.len();
        if io::copy(&mut original, file).map_err(storage_error)? != original_size {
            return Err(conflict("imported original changed during copy"));
        }
        let len = file.stream_position().map_err(storage_error)?;
        let hash = checksum(file, len)?;
        file.write_all(&hash).map_err(storage_error)?;
        file.rewind().map_err(storage_error)
    }

    /// Publish one validated copy. Neither a successful render nor a clean workspace is required.
    pub fn import_score_copy(
        &self,
        file: &mut File,
        validate_annotations: impl FnOnce(&mut Vec<SelectionAnnotation>) -> Result<()>,
        before_publish: impl FnOnce() -> Result<()>,
    ) -> Result<CopiedScore> {
        let end = file
            .metadata()
            .map_err(storage_error)?
            .len()
            .checked_sub(32)
            .ok_or_else(|| AppError::invalid("truncated score copy"))?;
        let hash = checksum(file, end)?;
        let mut trailer = [0; 32];
        file.read_exact(&mut trailer).map_err(storage_error)?;
        if trailer != hash {
            return Err(AppError::invalid("score copy checksum mismatch"));
        }
        file.rewind().map_err(storage_error)?;
        let mut snapshot: ScoreSnapshot = serde_json::from_slice(&read_record(file)?)
            .map_err(|_| AppError::invalid("invalid score copy manifest"))?;
        validate(&snapshot)?;
        validate_annotations(&mut snapshot.annotations)?;
        let id = DocumentId::new();
        let imports = self.store.path(STAGING)?;
        storage::ensure_directory(&imports)?;
        let staged = tempfile::Builder::new()
            .prefix("copy-")
            .tempdir_in(&imports)
            .map_err(storage_error)?;
        let mut blobs = Vec::new();
        for hash in sources(&snapshot) {
            let bytes = read_record(file)?;
            if ContentHash::of(&bytes) != *hash || std::str::from_utf8(&bytes).is_err() {
                return Err(AppError::invalid("invalid score copy source"));
            }
            if *hash == snapshot.workspace_hash {
                atomic_write(&staged.path().join("score.ly"), &bytes)?;
            }
            // Keep untrusted bytes out of the content store until all records validate.
            let path = staged.path().join(hash.as_str());
            fs::write(&path, &bytes).map_err(storage_error)?;
            blobs.push((hash.clone(), path));
        }
        let remaining = end
            .checked_sub(file.stream_position().map_err(storage_error)?)
            .ok_or_else(|| AppError::invalid("invalid original length"))?;
        let originals = staged.path().join("original");
        storage::ensure_directory(&originals)?;
        let mut original = File::create(originals.join(snapshot.input_format.original_name()))
            .map_err(storage_error)?;
        if io::copy(&mut file.take(remaining), &mut original).map_err(storage_error)? != remaining {
            return Err(AppError::invalid("incomplete original"));
        }
        original.sync_all().map_err(storage_error)?;
        drop(original);
        storage::sync_directory(&originals)?;
        let mut conn = self.db()?;
        let tx = conn.transaction().map_err(storage_error)?;
        let title = copy_title(&tx, &snapshot.title)?;
        for (hash, path) in blobs {
            let bytes = fs::read(&path).map_err(storage_error)?;
            if self.store.put(&bytes)? != hash {
                return Err(storage_error("staged source changed"));
            }
            db::record_content(&tx, &hash, bytes.len())?;
            fs::remove_file(path).map_err(storage_error)?;
        }
        tx.execute("INSERT INTO documents(document_id,title,input_format,source_path,initial_hash,created_at,updated_at)
                    VALUES (?1,?2,?3,?4,?5,?6,?6)",
            params![id.to_string(),title,db::encode(&snapshot.input_format)?,format!("documents/{id}/score.ly"),snapshot.initial_hash.to_string(),db::now()]).map_err(storage_error)?;
        let mut parent = None;
        for version in &mut snapshot.versions {
            version.document_id = id;
            version.version_id = VersionId::new();
            version.parent_version_id = parent;
            db::publish_version(&tx, version)?;
            parent = Some(version.version_id);
        }
        if let Some(drawing) = &snapshot.drawing {
            tx.execute(
                "INSERT INTO drawings VALUES (?1,?2,?3)",
                params![
                    id.to_string(),
                    i64::try_from(drawing.revision).map_err(storage_error)?,
                    db::encode(drawing)?
                ],
            )
            .map_err(storage_error)?;
        }
        if let Some(settings) = &snapshot.settings {
            tx.execute(
                "INSERT INTO score_settings VALUES (?1,?2,?3)",
                params![
                    id.to_string(),
                    i64::try_from(settings.revision).map_err(storage_error)?,
                    db::encode(settings)?
                ],
            )
            .map_err(storage_error)?;
        }
        let destination = self.store.path(&format!("documents/{id}"))?;
        let documents = self.store.path("documents")?;
        storage::ensure_directory(&documents)?;
        storage::sync_directory(staged.path())?;
        // The marker bridges the filesystem rename and SQLite commit across a crash.
        let marker = imports.join(format!("publishing-{id}"));
        before_publish()?;
        atomic_write(&marker, b"")?;
        fs::rename(staged.path(), &destination).map_err(storage_error)?;
        storage::sync_directory(&documents)?;
        tx.commit().map_err(storage_error)?;
        let _ = fs::remove_file(marker);
        Ok(CopiedScore {
            document_id: id,
            title,
            workspace_hash: snapshot.workspace_hash,
            annotations: snapshot.annotations,
            annotation_regions: snapshot.annotation_regions,
        })
    }

    pub(crate) fn recover_score_copies(&self) -> Result<()> {
        let imports = self.store.path(STAGING)?;
        if !imports.exists() {
            return Ok(());
        }
        let conn = self.db()?;
        for item in fs::read_dir(imports).map_err(storage_error)? {
            let item = item.map_err(storage_error)?;
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("copy-") && item.file_type().map_err(storage_error)?.is_dir() {
                fs::remove_dir_all(item.path()).map_err(storage_error)?;
            } else if let Some(id) = name
                .strip_prefix("publishing-")
                .and_then(|s| s.parse::<DocumentId>().ok())
            {
                let exists: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM documents WHERE document_id=?1)",
                        [id.to_string()],
                        |r| r.get(0),
                    )
                    .map_err(storage_error)?;
                let destination = self.store.path(&format!("documents/{id}"))?;
                if !exists && destination.is_dir() {
                    fs::remove_dir_all(destination).map_err(storage_error)?;
                }
                fs::remove_file(item.path()).map_err(storage_error)?;
            }
        }
        Ok(())
    }
}

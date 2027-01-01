use crate::db;
use crate::storage::{self, Store};
use crate::*;
use fs2::FileExt;
use rusqlite::{Connection, OptionalExtension};
use std::{
    fs::OpenOptions,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

impl Library {
    pub fn open(home: &Path) -> Result<Self> {
        storage::preflight(home)?;
        storage::ensure_directory(home)?;
        let store = Store {
            home: home.canonicalize().map_err(storage_error)?,
        };
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(store.path("library.lock")?)
            .map_err(storage_error)?;
        lock.try_lock_exclusive().map_err(|e| {
            let busy = e.kind() == std::io::ErrorKind::WouldBlock
                || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)));
            if busy {
                AppError::new(ErrorCode::LibraryBusy, "another process owns this library")
            } else {
                storage_error(e)
            }
        })?;
        let previous_schema = storage::preflight(&store.home)?;
        if previous_schema.is_none() {
            storage::initialize(&store)?;
        }
        let mut conn = Connection::open(store.path(storage::DATABASE)?).map_err(storage_error)?;
        if let Some(previous) = previous_schema {
            let result = storage::migrate(&mut conn, previous);
            if previous != SCHEMA_VERSION || result.is_err() {
                let fields=serde_json::json!({"fromSchema":previous,"toSchema":SCHEMA_VERSION,"success":result.is_ok(),"errorCode":result.as_ref().err().map(|e|e.code)}).to_string();
                tracing::info!(target:"ossia_diagnostics",event_name="library.migration",event_fields=fields.as_str());
            }
            result?;
        }
        let schema: u32 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(storage_error)?;
        if schema != SCHEMA_VERSION {
            return Err(AppError::new(
                ErrorCode::RuntimeIncompatible,
                "unsupported library schema",
            ));
        }
        // The database owns one stable UUID, independent of the current process
        // and its listening address. Read it once while holding the library lock.
        let library_id = conn
            .query_one("SELECT library_id FROM library_meta", [], |r| {
                r.get::<_, String>(0)
            })
            .map_err(storage_error)?
            .parse::<DocumentId>()
            .map_err(storage_error)?
            .to_string();
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(storage_error)?;
        conn.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;",
        )
        .map_err(storage_error)?;
        let library = Self {
            library_id,
            store,
            conn: Mutex::new(conn),
            _lock: lock,
            #[cfg(test)]
            hooks: Mutex::default(),
        };
        library.recover().inspect_err(|error|{
            let fields=serde_json::json!({"errorCode":error.code}).to_string();
            tracing::warn!(target:"ossia_diagnostics",event_name="library.recovery_failed",event_fields=fields.as_str());
        })?;
        Ok(library)
    }

    /// Stable UUID stored in this library's database, including across restarts.
    pub fn library_id(&self) -> &str {
        &self.library_id
    }

    pub fn home(&self) -> &Path {
        &self.store.home
    }

    pub fn artifact_root(&self) -> Result<PathBuf> {
        self.store.path("artifacts")
    }

    pub(crate) fn db(&self) -> Result<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| storage_error("library database mutex poisoned"))
    }

    pub(crate) fn hit(&self, point: &'static str) -> Result<()> {
        #[cfg(test)]
        {
            let hook = self.hooks.lock().unwrap().remove(point);
            if let Some(hook) = hook {
                hook(self)?;
            }
        }
        let _ = point;
        Ok(())
    }

    pub(crate) fn no_intent(&self, conn: &Connection, document: DocumentId) -> Result<()> {
        if conn
            .query_row(
                "SELECT 1 FROM worktree_intents WHERE document_id=?1",
                [document.to_string()],
                |r| r.get::<_, i32>(0),
            )
            .optional()
            .map_err(storage_error)?
            .is_some()
        {
            return Err(conflict("document has an unresolved worktree operation"));
        }
        Ok(())
    }

    pub(crate) fn snapshot(&self, doc: &db::Document) -> Result<SourceSnapshot> {
        SourceSnapshot::new(doc.id, self.store.read_source(&doc.source_path)?)
    }

    pub(crate) fn expect_snapshot(
        &self,
        doc: &db::Document,
        expected: &ContentHash,
    ) -> Result<SourceSnapshot> {
        let snapshot = self.snapshot(doc)?;
        if snapshot.source_hash() != expected {
            let mut error = conflict("public source changed");
            error.detail = Some(serde_json::json!({
                "currentSourceHash": snapshot.source_hash(),
                "headVersionId": doc.head,
            }));
            return Err(error);
        }
        Ok(snapshot)
    }

    pub(crate) fn expect_head(&self, doc: &db::Document, base: Option<VersionId>) -> Result<()> {
        if doc.head != base {
            let mut error = conflict("base version is stale");
            error.detail = Some(serde_json::json!({"headVersionId": doc.head}));
            Err(error)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "../tests/lifecycle.rs"]
mod tests;

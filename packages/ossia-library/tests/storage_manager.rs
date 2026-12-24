use super::*;
use crate::test_support::Fixture;
use std::time::SystemTime;

fn set_modified(path: &std::path::Path, time: SystemTime) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_WRITE_ATTRIBUTES: u32 = 0x0000_0100;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        std::fs::OpenOptions::new()
            .access_mode(FILE_WRITE_ATTRIBUTES)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)?
            .set_modified(time)
    }
    #[cfg(not(windows))]
    {
        std::fs::File::open(path)?.set_modified(time)
    }
}

fn large_policy() -> StoragePolicy {
    StoragePolicy {
        cache_limit_bytes: 1 << 40,
        job_retention_ms: 365 * 24 * 60 * 60 * 1000,
        render_retention_ms: 365 * 24 * 60 * 60 * 1000,
        jobs_per_document: 10_000,
        renders_per_document: 10_000,
        latest_per_document: 10_000,
        lock_retention: Duration::from_secs(7 * 24 * 60 * 60),
        scratch_retention: Duration::from_secs(60 * 60),
    }
}

#[test]
fn core_warning_threshold_is_two_gibibytes() {
    let fixture = Fixture::new();
    let large = fixture.library.home().join("documents/large-sparse.bin");
    let file = fs::File::create(&large).unwrap();
    file.set_len(2 * 1024 * 1024 * 1024 + 1).unwrap();
    let status = fixture
        .library
        .storage_status(StorageCacheLimit::Gib1)
        .unwrap();
    assert!(status.core_warning);
    assert_eq!(status.home, path_text(fixture.library.home()));
    assert!(!status.home.contains(r"\\?\"));
}

#[test]
fn audio_cache_counts_and_evicts_old_results_preserving_originals_and_confirmations() {
    let fixture = Fixture::new();
    let root = fixture.library.home().join("imports/audio/muscriptor");
    fs::create_dir_all(&root).unwrap();
    let name = |c: char| format!("{}-{}-1", c.to_string().repeat(64), "a".repeat(40));
    let old = root.join(format!("{}-{}", name('1'), "b".repeat(64)));
    let recent = root.join(name('2'));
    let pending = root.join(format!("{}-{}", name('3'), "c".repeat(64)));
    for path in [&old, &recent, &pending] {
        fs::create_dir(path).unwrap();
        fs::write(path.join("output.mid"), vec![0; 4096]).unwrap();
        fs::write(path.join("output.sha256"), b"digest").unwrap();
    }
    fs::write(pending.join("confirmation-token"), b"").unwrap();
    let original = root.join(format!("{}.wav", "1".repeat(64)));
    fs::write(&original, vec![1; 100]).unwrap();
    set_modified(
        &old.join("output.mid"),
        SystemTime::now() - Duration::from_secs(3600),
    )
    .unwrap();
    let status = fixture
        .library
        .storage_status(StorageCacheLimit::Gib1)
        .unwrap();
    assert!(status.cache_bytes >= 3 * 4096);
    assert_eq!(status.transient_bytes, 100);
    let mut policy = large_policy();
    policy.cache_limit_bytes = 14_000;
    fixture.library.storage_cleanup_with_policy(policy).unwrap();
    assert!(!old.exists());
    assert!(recent.exists());
    assert!(pending.exists());
    assert!(original.exists());
}

#[test]
fn mobimml_piano_cache_respects_confirmation_protection() {
    let fixture = Fixture::new();
    let root = fixture.library.home().join("imports/audio/mobimml-piano");
    let name = format!("{}-{}-1-{}", "a".repeat(64), "b".repeat(40), "c".repeat(64));
    let path = root.join(name);
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("output.mid"), b"midi").unwrap();
    fs::write(path.join("confirmation-token"), b"").unwrap();
    let entries = audio_cache::entries(fixture.library.home()).unwrap();
    let entry = entries.iter().find(|e| e.path == path).unwrap();
    assert!(entry.protected);
    assert!(entry.bytes >= 4);
}

#[test]
fn retention_prunes_terminal_jobs_but_keeps_newest_and_active_receipts() {
    let fixture = Fixture::new();
    let now = db::now_millis();
    for _ in 0..25 {
        let job = fixture
            .library
            .create_job("synthetic", Some(fixture.doc.document_id), None)
            .unwrap();
        fixture
            .library
            .transition_job(
                job.job_id,
                JobState::Queued,
                JobState::Running,
                "execute",
                None,
                None,
            )
            .unwrap();
        fixture
            .library
            .transition_job(
                job.job_id,
                JobState::Running,
                JobState::Done,
                "finished",
                None,
                None,
            )
            .unwrap();
    }
    {
        let conn = fixture.library.db().unwrap();
        conn.execute(
            "UPDATE jobs SET created_at=?1,updated_at=?1 WHERE kind='synthetic'",
            [now - 2 * 24 * 60 * 60 * 1000],
        )
        .unwrap();
    }
    let mut policy = large_policy();
    policy.job_retention_ms = 24 * 60 * 60 * 1000;
    policy.jobs_per_document = 5;
    policy.latest_per_document = 2;
    let report = fixture.library.storage_cleanup_with_policy(policy).unwrap();
    let remaining: i64 = fixture
        .library
        .db()
        .unwrap()
        .query_row(
            "SELECT count(*) FROM jobs WHERE kind='synthetic'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(report.removed_jobs, 21);
    assert_eq!(remaining, 4);
    assert!(fixture
        .library
        .get_document(fixture.doc.document_id)
        .unwrap()
        .last_successful_render
        .is_some());
}

#[test]
fn active_edit_job_and_render_survive_retention_and_cleanup_can_still_commit() {
    let fixture = Fixture::new();
    let edit = fixture.begin();
    let hash = fixture.write("B c'1");
    fixture.check(&edit, &hash);
    let old = db::now_millis() - 365 * 24 * 60 * 60 * 1000;
    {
        let conn = fixture.library.db().unwrap();
        conn.execute("UPDATE jobs SET created_at=?1,updated_at=?1", [old])
            .unwrap();
        conn.execute("UPDATE renders SET created_at=?1,last_used_at=?1", [old])
            .unwrap();
    }
    let mut policy = large_policy();
    policy.job_retention_ms = 1;
    policy.render_retention_ms = 1;
    policy.jobs_per_document = 0;
    policy.renders_per_document = 0;
    policy.latest_per_document = 0;
    fixture.library.storage_cleanup_with_policy(policy).unwrap();
    fixture.commit(&edit, &hash).unwrap();
}

#[test]
fn cache_limit_evicts_lru_assets_without_breaking_the_current_preview() {
    let fixture = Fixture::new();
    let current = fixture
        .library
        .get_document(fixture.doc.document_id)
        .unwrap();
    let current_manifest = current.last_successful_render.unwrap();
    let root = fixture.library.artifact_root().unwrap();
    fs::create_dir_all(root.join("assets")).unwrap();
    let mut old_assets = Vec::new();
    for index in 0..4 {
        let bytes = vec![index as u8; 4096];
        let hash = ContentHash::of(&bytes);
        let source_hash = ContentHash::of(format!("old-source-{index}").as_bytes());
        let path = format!("assets/{hash}.svg");
        fs::write(root.join(&path), &bytes).unwrap();
        old_assets.push(path.clone());
        let manifest = RenderManifest {
            source_hash: source_hash.clone(),
            engine_build_id: format!("old-{index}"),
            options_hash: ContentHash::of(format!("old-{index}").as_bytes()),
            pages: vec![RenderPage {
                page: 1,
                artifact: ArtifactRef {
                    path,
                    sha256: hash,
                    bytes: 4096,
                },
            }],
            pdf: None,
            midi: None,
            diagnostics: vec![],
            format_errors: vec![],
        };
        let conn = fixture.library.db().unwrap();
        db::record_content(&conn, &source_hash, 32).unwrap();
        db::record_render(&conn, fixture.doc.document_id, &manifest).unwrap();
    }
    {
        let conn = fixture.library.db().unwrap();
        conn.execute(
            "UPDATE renders SET created_at=?1,last_used_at=?1 WHERE engine_build_id LIKE 'old-%'",
            [db::now_millis() - 24 * 60 * 60 * 1000],
        )
        .unwrap();
        conn.execute(
            "UPDATE renders SET last_used_at=?1 WHERE engine_build_id='test-engine-1'",
            [db::now_millis()],
        )
        .unwrap();
    }
    let mut policy = large_policy();
    policy.cache_limit_bytes = 4096;
    policy.latest_per_document = 0;
    let report = fixture.library.storage_cleanup_with_policy(policy).unwrap();
    assert!(report.removed_renders >= 4, "{report:?}");
    let remaining: Vec<_> = old_assets
        .iter()
        .filter(|asset| {
            fixture
                .library
                .artifact_root()
                .unwrap()
                .join(asset)
                .exists()
        })
        .collect();
    assert!(remaining.is_empty(), "old assets remain: {remaining:?}");
    let current = fixture
        .library
        .get_document(fixture.doc.document_id)
        .unwrap();
    let manifest = current.last_successful_render.unwrap();
    let key = render_key(fixture.doc.document_id, &manifest);
    fixture
        .library
        .read_render_page(&key, 1)
        .expect("current preview survives");
    assert_eq!(manifest, current_manifest);
}

#[test]
fn stale_staging_locks_docs_and_orphan_contents_are_removed() {
    let fixture = Fixture::new();
    let home = fixture.library.home();
    let old = SystemTime::now() - Duration::from_secs(8 * 24 * 60 * 60);
    let imports = home.join("imports/import-leftover");
    fs::create_dir_all(&imports).unwrap();
    fs::write(imports.join("score.ly"), b"unfinished").unwrap();
    let scratch_root = home.join("run/scratch");
    let scratch = home.join("run/scratch/ossia-engine-old");
    fs::create_dir_all(&scratch).unwrap();
    let loose = scratch_root.join("leftover.pdf");
    fs::write(&loose, b"stale engine output").unwrap();
    let current = scratch_root.join("current.tmp");
    fs::write(&current, b"current engine output").unwrap();
    set_modified(&scratch, old).unwrap();
    set_modified(&loose, old).unwrap();
    let locks = home.join("artifacts/locks");
    fs::create_dir_all(&locks).unwrap();
    let lock = locks.join("stale.lock");
    fs::write(&lock, b"").unwrap();
    set_modified(&lock, old).unwrap();
    let docs = home
        .join("docs/lilypond")
        .join(ossia_engine::LILYPOND_VERSION);
    fs::create_dir_all(docs.join("current")).unwrap();
    fs::create_dir_all(docs.join("old")).unwrap();
    fs::write(
        home.join("docs/lilypond/current.json"),
        br#"{"contentHash":"current"}"#,
    )
    .unwrap();
    let orphan = fixture.library.store.put(b"orphan").unwrap();
    let orphan_path = home.join(format!("contents/{orphan}.gz"));
    assert!(orphan_path.exists());
    let report = fixture
        .library
        .storage_cleanup_with_policy(large_policy())
        .unwrap();
    assert!(!imports.exists());
    assert!(!scratch.exists());
    assert!(!loose.exists());
    assert!(current.exists());
    assert!(!lock.exists());
    assert!(!docs.join("old").exists());
    assert!(docs.join("current").exists());
    assert!(!orphan_path.exists());
    assert!(report.removed_content_objects >= 1);
}

#[test]
fn evidence_references_protect_content_from_cleanup() {
    let fixture = Fixture::new();
    let bytes = b"evidence-only";
    let hash = fixture.library.store.put(bytes).unwrap();
    let path = fixture
        .library
        .store
        .path(&format!("contents/{hash}.gz"))
        .unwrap();
    {
        let conn = fixture.library.db().unwrap();
        conn.execute(
            "INSERT INTO contents(hash,bytes) VALUES (?1,?2)",
            rusqlite::params![hash.to_string(), bytes.len() as i64],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO evidence_runs(document_id,source_hash,engine_build_id,analysis_version,body,created_at,last_used_at)
             VALUES (?1,?2,'test-engine',?3,'{}',?4,?4)",
            rusqlite::params![
                fixture.doc.document_id.to_string(),
                hash.to_string(),
                i64::from(EVIDENCE_ANALYSIS_VERSION),
                db::now_millis()
            ],
        )
        .unwrap();
    }
    fixture
        .library
        .storage_cleanup_with_policy(large_policy())
        .unwrap();
    assert!(path.exists());
    let count: i64 = fixture
        .library
        .db()
        .unwrap()
        .query_row(
            "SELECT count(*) FROM evidence_runs WHERE source_hash=?1",
            [hash.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

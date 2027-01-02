use super::*;

use ossia_types::ScoreSettings;
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

fn scores() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../website/public/scores")
}

fn sounds() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../resources/audio")
}

pub(super) fn fixture(slug: &str) -> (Link, Snapshot) {
    let snapshot: Snapshot =
        serde_json::from_slice(&fs::read(scores().join(slug).join("manifest.json")).unwrap())
            .unwrap();
    let link = Link::parse(&format!("https://ossia.apporz.com/scores/{slug}/")).unwrap();
    (link, snapshot)
}

pub(super) fn website(url: &str) -> Vec<u8> {
    if let Some(file) = url.strip_prefix("https://ossia.apporz.com/audio/") {
        return fs::read(sounds().join(file)).unwrap();
    }
    let path = url
        .strip_prefix("https://ossia.apporz.com/scores/")
        .unwrap();
    let (slug, revision) = path.split_once("/playback.json?v=").unwrap();
    assert_eq!(fixture(slug).1.revision.as_str(), revision);
    fs::read(scores().join(slug).join("playback.json")).unwrap()
}

#[test]
#[ignore = "requires OSSIA_TEST_SCORE_URL for a reachable LAN or published score"]
fn live_audio() {
    let mut link = Link::parse(&std::env::var("OSSIA_TEST_SCORE_URL").unwrap()).unwrap();
    link.resolve(None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let start = std::time::Instant::now();
    let score = link.snapshot().unwrap();
    link.download_pages(root, &score).unwrap();
    let audio = link.prepare_audio(&score, root, |_, _| {}).unwrap();
    let elapsed = start.elapsed();
    let restored: Audio = serde_json::from_slice(&serde_json::to_vec(&audio).unwrap()).unwrap();
    restored.verify(root).unwrap();
    let (_, bytes) = restored.resource(root, "playback.json").unwrap();
    let timeline: ScorePlayback = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(timeline.render_key, score.render.render_key);
    let (_, bytes) = restored.resource(root, "audio/manifest.json").unwrap();
    let catalog: Value = serde_json::from_slice(&bytes).unwrap();
    let mut total = 0;
    let mut count = 0;
    for bank in catalog["instruments"].as_object().unwrap().values() {
        for sample in bank["samples"].as_array().unwrap() {
            let path = format!("audio/{}", sample["mp3"].as_str().unwrap());
            let (mime, bytes) = restored.resource(root, &path).unwrap();
            assert_eq!(mime, "audio/mpeg");
            total += bytes.len();
            count += 1;
        }
    }
    assert_eq!(count, audio.samples.len());
    println!(
        "{}: {} pages, {} notes, {:.2} s, {count} MP3s ({total} bytes), prepared in {elapsed:?}",
        score.title.zh,
        score.render.manifest.pages.len(),
        timeline.notes.len(),
        timeline.duration_seconds
    );
}

#[test]
fn published_integer_gains_match_the_same_decimal_value_but_not_other_levels() {
    let (link, snapshot) = fixture("air-on-the-g-string");
    let timeline = link
        .timeline(&snapshot, |url, _| Ok(website(&url)))
        .unwrap();
    let catalog: Value =
        serde_json::from_slice(&fs::read(sounds().join("manifest.json")).unwrap()).unwrap();
    // The static publisher uses JSON.stringify and turns integer-valued
    // floating point numbers such as 3.0 into integers.
    let mut bank = catalog["instruments"]["guitar"].clone();
    let gain = bank["gain"].as_f64().unwrap();
    assert_eq!(gain.fract(), 0.);
    let verify = |bank| {
        link.bank(
            bank,
            SampleInstrument::Guitar,
            &timeline,
            "https://ossia.apporz.com/audio/",
            &mut Vec::new(),
        )
    };
    bank["gain"] = json!(gain as i64);
    assert!(verify(bank.clone()).is_ok());
    bank["gain"] = json!(gain + 0.001);
    assert_eq!(verify(bank), Err(Reason::Damaged));
}

#[test]
fn all_published_scores_share_verified_recordings_and_reopen_offline() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fetched = Mutex::new(BTreeSet::new());
    for entry in fs::read_dir(scores()).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        let slug = path.file_name().unwrap().to_str().unwrap();
        let (link, snapshot) = fixture(slug);
        let progress = Mutex::new(Vec::new());
        let audio = link
            .prepare_audio_with(
                &snapshot,
                root,
                |done, total| progress.lock().unwrap().push((done, total)),
                |url, limit| {
                    let bytes = website(&url);
                    assert!(bytes.len() as u64 <= limit);
                    if url.ends_with(".mp3") {
                        assert!(
                            fetched.lock().unwrap().insert(url),
                            "downloaded a sample twice"
                        );
                    }
                    Ok(bytes)
                },
            )
            .unwrap_or_else(|e| panic!("{slug}: {e:?}"));
        let count = audio.samples.len();
        assert!(count > 0);
        assert_eq!(
            progress.into_inner().unwrap(),
            (0..=count).map(|n| (n, count)).collect::<Vec<_>>()
        );
        let saved = serde_json::to_vec(&audio).unwrap();
        let restored: Audio = serde_json::from_slice(&saved).unwrap();
        let (_, bytes) = restored.resource(root, "playback.json").unwrap();
        let timeline: ScorePlayback = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(timeline.render_key, snapshot.render.render_key);
        let (_, bytes) = restored.resource(root, "audio/manifest.json").unwrap();
        let catalog: Value = serde_json::from_slice(&bytes).unwrap();
        for bank in catalog["instruments"].as_object().unwrap().values() {
            assert!(bank.get("revision").is_none());
            for sample in bank["samples"].as_array().unwrap() {
                assert_eq!(sample["mp3"], sample["ogg"]);
                let path = sample["mp3"].as_str().unwrap();
                assert!(path.ends_with(".mp3"));
                let hash = path.strip_suffix(".mp3").unwrap();
                assert!(restored.samples.iter().any(|s| s.hash.as_str() == hash));
            }
        }
    }
    assert!(!fetched.into_inner().unwrap().is_empty());
}

#[test]
fn rejects_empty_and_mixed_timelines_before_requesting_audio() {
    let dir = tempfile::tempdir().unwrap();
    let (link, snapshot) = fixture("jasmine-flower");
    let timeline: Value =
        serde_json::from_slice(&fs::read(scores().join("jasmine-flower/playback.json")).unwrap())
            .unwrap();
    for (field, value) in [
        ("/sourceHash", json!(ContentHash::of(b"wrong"))),
        ("/renderKey", json!(ContentHash::of(b"other"))),
        ("/notes", json!([])),
        ("/durationSeconds", json!(0)),
        ("/notes/0/velocity", json!(128)),
        ("/systems/0/page", json!(0)),
    ] {
        let mut invalid = timeline.clone();
        *invalid.pointer_mut(field).unwrap() = value;
        let issues = link
            .prepare_audio_with(
                &snapshot,
                dir.path(),
                |_, _| {},
                |url, _| {
                    assert!(url.contains("/playback.json?"));
                    Ok(serde_json::to_vec(&invalid).unwrap())
                },
            )
            .unwrap_err();
        assert_eq!(issues, [Issue::new(None, Reason::Timeline)], "{field}");
    }
}

#[test]
fn rejects_untrusted_mappings_and_damaged_recordings_before_publication() {
    let dir = tempfile::tempdir().unwrap();
    let (link, snapshot) = fixture("jasmine-flower");
    let catalog: Value =
        serde_json::from_slice(&fs::read(sounds().join("manifest.json")).unwrap()).unwrap();
    for (field, value) in [
        (
            "/samples/0/mp3",
            json!("https://untrusted.example/song.mp3"),
        ),
        ("/samples/0/pitch", json!(0)),
        ("/samples", json!([])),
    ] {
        let mut invalid = catalog.clone();
        *invalid["instruments"]["flute"].pointer_mut(field).unwrap() = value;
        let issues = link
            .prepare_audio_with(
                &snapshot,
                dir.path(),
                |_, _| {},
                |url, _| {
                    if url.ends_with("manifest.json") {
                        return Ok(serde_json::to_vec(&invalid).unwrap());
                    }
                    assert!(url.contains("/playback.json?"));
                    Ok(website(&url))
                },
            )
            .unwrap_err();
        assert_eq!(
            issues,
            [Issue::new(SampleInstrument::Flute, Reason::Damaged)]
        );
    }
    let issues = link
        .prepare_audio_with(
            &snapshot,
            dir.path(),
            |_, _| {},
            |url, _| {
                let mut data = website(&url);
                if url.ends_with(".mp3") {
                    data[0] ^= 1;
                }
                Ok(data)
            },
        )
        .unwrap_err();
    assert_eq!(
        issues,
        [Issue::new(SampleInstrument::Flute, Reason::Damaged)]
    );
    assert_eq!(fs::read_dir(dir.path().join("audio")).unwrap().count(), 0);
}

#[test]
fn interrupted_download_reuses_only_verified_files_and_repairs_a_damaged_sample() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (link, snapshot) = fixture("jasmine-flower");
    let calls = AtomicUsize::new(0);
    let error = link
        .prepare_audio_with(
            &snapshot,
            root,
            |_, _| {},
            |url, _| {
                if url.ends_with(".mp3") && calls.fetch_add(1, Ordering::Relaxed) >= 4 {
                    return Err(Error::Interrupted);
                }
                Ok(website(&url))
            },
        )
        .unwrap_err();
    assert_eq!(
        error,
        [Issue::new(SampleInstrument::Flute, Reason::Interrupted)]
    );
    assert_eq!(fs::read_dir(root.join("audio")).unwrap().count(), 4);
    let retry = || {
        calls.store(0, Ordering::Relaxed);
        link.prepare_audio_with(
            &snapshot,
            root,
            |_, _| {},
            |url, _| {
                if url.ends_with(".mp3") {
                    calls.fetch_add(1, Ordering::Relaxed);
                }
                Ok(website(&url))
            },
        )
        .unwrap()
    };
    let audio = retry();
    assert_eq!(calls.load(Ordering::Relaxed), audio.samples.len() - 4);
    audio.verify(root).unwrap();
    let hash = &audio.samples[0].hash;
    let path = format!("audio/{hash}.mp3");
    assert_eq!(audio.resource(root, &path).unwrap().0, "audio/mpeg");
    for name in [
        "audio/../manifest.json",
        "audio/unknown.mp3",
        &format!("{path}?v=stale"),
        &format!("audio/{}.mp3", audio.playback),
    ] {
        assert!(audio.resource(root, name).is_none());
    }
    fs::write(root.join("audio").join(hash.as_str()), b"bad").unwrap();
    assert!(audio.resource(root, &path).is_none());
    assert_eq!(
        audio.verify(root).unwrap_err(),
        [Issue::new(SampleInstrument::Flute, Reason::Damaged)]
    );
    retry().verify(root).unwrap();
    assert_eq!(calls.load(Ordering::Relaxed), 1);
}

#[test]
fn mixed_ensemble_downloads_enabled_banks_without_substituting_for_disabled_parts() {
    let dir = tempfile::tempdir().unwrap();
    let (link, snapshot) = fixture("mozart-k525-allegro");
    let mut catalog: Value =
        serde_json::from_slice(&fs::read(sounds().join("manifest.json")).unwrap()).unwrap();
    catalog["instruments"]["viola"] = json!({"unavailable":"disabled"});
    catalog["instruments"]["violin"] = json!({"unavailable":"missing"});
    let calls = AtomicUsize::new(0);
    let issues = link
        .prepare_audio_with(
            &snapshot,
            dir.path(),
            |_, _| {},
            |url, _| {
                if url.ends_with("manifest.json") {
                    return Ok(serde_json::to_vec(&catalog).unwrap());
                }
                if url.ends_with(".mp3") {
                    assert!(url.contains("/audio/cello/"));
                    calls.fetch_add(1, Ordering::Relaxed);
                }
                Ok(website(&url))
            },
        )
        .unwrap_err();
    assert_eq!(
        issues,
        [
            Issue::new(SampleInstrument::Violin, Reason::Missing),
            Issue::new(SampleInstrument::Viola, Reason::Disabled)
        ]
    );
    assert_eq!(calls.load(Ordering::Relaxed), BANKS["cello"].files.len());
}

#[test]
fn private_settings_choose_only_compatible_enabled_banks_and_pin_remote_revision() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut snapshot) = fixture("jasmine-flower");
    let id = ossia_types::DocumentId::new();
    let origin = "http://10.0.1.20:3212";
    let link = Link::parse(&format!("{origin}/scores?documentId={id}")).unwrap();
    let timeline = fs::read(scores().join("jasmine-flower/playback.json")).unwrap();
    let source: ScorePlayback = serde_json::from_slice(&timeline).unwrap();
    let settings = ScoreSettings {
        instruments: source
            .parts
            .iter()
            .map(|p| (p.id.clone(), SampleInstrument::Guitar))
            .collect(),
        ..Default::default()
    };
    snapshot.revision = private_revision(&snapshot.render.render_key, &settings).unwrap();
    let mut catalog: Value =
        serde_json::from_slice(&fs::read(sounds().join("manifest.json")).unwrap()).unwrap();
    let revision = BANKS["guitar"].revision.as_deref().unwrap();
    catalog["instruments"]["guitar"]["revision"] = json!(revision);
    let prepare = |catalog: &Value| {
        link.prepare_audio_with(
            &snapshot,
            dir.path(),
            |_, _| {},
            |url, _| {
                let route = url.strip_prefix(origin).unwrap();
                if route == format!("/api/v1/renders/{}/playback", snapshot.render.render_key) {
                    return Ok(timeline.clone());
                }
                if route == format!("/api/v1/documents/{id}/settings") {
                    return Ok(serde_json::to_vec(&settings).unwrap());
                }
                if route == "/audio/manifest.json" {
                    return Ok(serde_json::to_vec(catalog).unwrap());
                }
                let file = route
                    .strip_prefix("/audio/")
                    .unwrap()
                    .strip_suffix(&format!("?v={revision}"))
                    .unwrap();
                assert!(file.starts_with("guitar/"));
                Ok(fs::read(sounds().join(file)).unwrap())
            },
        )
    };
    let saved = prepare(&catalog).unwrap();
    let (_, bytes) = saved.resource(dir.path(), "playback.json").unwrap();
    let playback: ScorePlayback = serde_json::from_slice(&bytes).unwrap();
    assert!(
        playback
            .notes
            .iter()
            .all(|n| n.instrument == SampleInstrument::Guitar)
    );
    assert!(
        playback
            .parts
            .iter()
            .all(|p| p.instrument == SampleInstrument::Guitar)
    );
    let mut stale = catalog["instruments"]["guitar"].clone();
    stale["revision"] = json!("0000000000000000");
    for (bank, reason) in [
        (stale, Reason::Damaged),
        (Value::Null, Reason::Missing),
        (json!({"unavailable": "disabled"}), Reason::Disabled),
        (json!({"unavailable": "damaged"}), Reason::Damaged),
        (json!({"unavailable": "missing"}), Reason::Missing),
    ] {
        catalog["instruments"]["guitar"] = bank;
        assert_eq!(
            prepare(&catalog).unwrap_err(),
            [Issue::new(SampleInstrument::Guitar, reason)]
        );
    }
}

#[test]
fn changed_settings_or_library_interrupt_playback_preparation_before_sample_requests() {
    let dir = tempfile::tempdir().unwrap();
    let (_, mut snapshot) = fixture("jasmine-flower");
    snapshot.revision =
        private_revision(&snapshot.render.render_key, &ScoreSettings::default()).unwrap();
    let link = Link::parse(&format!(
        "http://10.0.1.20:3212/scores?documentId={}",
        ossia_types::DocumentId::new()
    ))
    .unwrap();
    let changed = ScoreSettings {
        instruments: [("part".into(), SampleInstrument::Guitar)].into(),
        ..Default::default()
    };
    let timeline = fs::read(scores().join("jasmine-flower/playback.json")).unwrap();
    for (response, reason) in [
        (
            Ok(serde_json::to_vec(&changed).unwrap()),
            Reason::Interrupted,
        ),
        (Err(Error::SourceChanged), Reason::SourceChanged),
    ] {
        let issues = link
            .prepare_audio_with(
                &snapshot,
                dir.path(),
                |_, _| {},
                |url, _| {
                    if url.ends_with("/playback") {
                        return Ok(timeline.clone());
                    }
                    assert!(url.ends_with("/settings"));
                    response.clone()
                },
            )
            .unwrap_err();
        assert_eq!(issues, [Issue::new(None, reason)]);
        assert!(!dir.path().join("audio").exists());
    }
}

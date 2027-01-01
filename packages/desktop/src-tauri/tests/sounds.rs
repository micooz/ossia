use super::*;

fn config(home: &Path) -> Config {
    Config {
        home: home.into(),
        port: 0,
        engine_root: home.into(),
        static_dir: Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../resources")),
        docs_root: home.into(),
        dev_origin: None,
        listen: None,
        public_url: None,
    }
}

#[test]
fn dev_sounds_use_shared_audio_even_when_dist_is_stale() {
    let dir = tempfile::tempdir().unwrap();
    let ui = dir.path().join("packages/desktop");
    let dist = ui.join("dist");
    let public = dir.path().join("resources/audio");
    fs::create_dir_all(dist.join("audio")).unwrap();
    fs::create_dir_all(&public).unwrap();
    let manifest = include_bytes!("../../../../resources/audio/manifest.json");
    fs::write(public.join("manifest.json"), manifest).unwrap();
    let mut stale: serde_json::Value = serde_json::from_slice(manifest).unwrap();
    stale["instruments"]
        .as_object_mut()
        .unwrap()
        .remove("drums");
    fs::write(dist.join("audio/manifest.json"), stale.to_string()).unwrap();

    let mut config = config(dir.path());
    config.static_dir = Some(dist);
    config.dev_origin = Some("http://127.0.0.1:5173".into());
    let manager = Manager::default();
    let list = manager.list(&config).unwrap();
    assert!(list.iter().any(|s| s.instrument == SampleInstrument::Drums));
    assert_eq!(audio(&config).unwrap(), public);

    config.dev_origin = None;
    assert_eq!(audio(&config).unwrap(), ui.join("dist/audio"));
}

#[test]
fn fresh_install_and_invalid_archives() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(dir.path());
    let manager = Manager::default();
    let list = manager.list(&config).unwrap();
    assert_eq!(list.len(), SampleInstrument::ALL.len());
    for s in list {
        assert_eq!(s.enabled, s.instrument == SampleInstrument::Piano);
        assert_eq!(s.installed, s.enabled);
        assert!(!s.sources.is_empty());
        for source in &s.sources {
            assert!(!source.name.is_empty() && !source.source.is_empty());
            assert!(!source.license.is_empty() && !source.license_url.is_empty());
        }
        if s.instrument == SampleInstrument::Drums {
            assert_eq!(s.sources.len(), 2);
            assert!(s.sources[0].name.contains("MuldjordKit"));
            assert_eq!(s.sources[0].license, "CC-BY-4.0");
            assert!(s.sources[1].name.contains("Black Pearl"));
            assert_eq!(s.sources[1].license, "CC-BY-SA-3.0");
        }
        if s.installed {
            assert!(
                manager
                    .change(config.clone(), s.instrument, SoundAction::Delete)
                    .is_err()
            );
            assert!(preview(&config, s.instrument).unwrap().starts_with(b"RIFF"));
        } else {
            assert!(
                preview(&config, s.instrument)
                    .unwrap_err()
                    .message
                    .contains("download")
            );
            let target = sounds::releases(s.instrument).next().unwrap();
            assert!(unpack(dir.path(), target, b"bad").is_err());
            assert!(!target.root(dir.path()).exists());
        }
    }
}

#[test]
#[ignore = "requires archives from node scripts/audio/packs.mjs <OSSIA_TEST_SOUND_PACKS>"]
fn verify_sound_archives() {
    let packs = std::path::PathBuf::from(std::env::var_os("OSSIA_TEST_SOUND_PACKS").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let config = config(home);
    let audio = audio(&config).unwrap();
    let manager = Manager::default();
    for &id in SampleInstrument::ALL
        .iter()
        .filter(|s| **s != SampleInstrument::Piano)
    {
        let target = sounds::releases(id).next().unwrap();
        let bytes = fs::read(packs.join(&target.file)).unwrap();
        if id == SampleInstrument::Guitar {
            download_with_retry(&manager, &config, target, &bytes);
        } else {
            publish(home, target, unpack(home, target, &bytes).unwrap(), true).unwrap();
        }
        let status = || {
            manager
                .list(&config)
                .unwrap()
                .into_iter()
                .find(|s| s.instrument == id)
                .unwrap()
        };
        assert!(status().enabled);
        assert_eq!(status().installed_bytes, target.unpacked);
        let catalog = sounds::catalog(home, &audio).unwrap();
        let bank = &catalog["instruments"][id.catalog_key()];
        assert_eq!(bank["revision"], target.revision);
        let name = bank["samples"][0]["ogg"].as_str().unwrap();
        assert!(sounds::sample(home, &audio, name, Some("stale")).is_err());
        assert!(
            sounds::sample(home, &audio, name, Some(&target.revision))
                .unwrap()
                .starts_with(b"OggS")
        );
        assert!(sounds::sample(home, &audio, "../preferences.json", None).is_err());
        let lease = sounds::lease(home, id).unwrap();
        assert!(
            manager
                .change(config.clone(), id, SoundAction::Delete)
                .is_err()
        );
        drop(lease);
        manager
            .change(config.clone(), id, SoundAction::Disable)
            .unwrap();
        assert!(!status().enabled && status().installed);
        assert!(sounds::sample(home, &audio, name, Some(&target.revision)).is_err());
        assert!(preview(&config, id).unwrap().starts_with(b"RIFF"));
        manager
            .change(config.clone(), id, SoundAction::Enable)
            .unwrap();
        assert!(status().enabled);
        fs::write(target.root(home).join(name), b"broken").unwrap();
        assert!(status().damaged);
        assert!(preview(&config, id).unwrap_err().message.contains("repair"));
        publish(home, target, unpack(home, target, &bytes).unwrap(), true).unwrap();
        assert!(status().enabled);
        manager
            .change(config.clone(), id, SoundAction::Delete)
            .unwrap();
        assert!(!status().installed);
    }
}

fn download_with_retry(manager: &Manager, config: &Config, target: &'static Release, bytes: &[u8]) {
    use std::{io::Write, net::TcpListener, time::Instant};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/{}", listener.local_addr().unwrap(), target.file);
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let key = target.id.catalog_key();
    let wait = |ready: fn(&Task) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let task = manager.0.lock().unwrap()[key].clone();
            if ready(&task) {
                return task;
            }
            assert!(
                Instant::now() < deadline,
                "transfer stalled: {:?}",
                task.error
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    let start = |enable| {
        manager.start(
            manager.0.lock().unwrap().entry(key).or_default(),
            config.clone(),
            target,
            client.get(&url),
            enable,
        );
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = [0; 4096];
        assert!(stream.read(&mut request).unwrap() > 0);
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        stream
    };
    let mut partial = start(true);
    partial.write_all(&bytes[..bytes.len() / 2]).unwrap();
    wait(|task| task.progress > 0);
    manager
        .change(config.clone(), target.id, SoundAction::Cancel)
        .unwrap();
    assert!(wait(|task| task.cancel.is_none()).error.is_none());
    assert!(!target.root(&config.home).exists());
    drop(partial);

    let mut corrupt = bytes.to_vec();
    corrupt[0] ^= 1;
    start(true).write_all(&corrupt).unwrap();
    assert!(
        wait(|task| task.cancel.is_none())
            .error
            .unwrap()
            .contains("checksum")
    );
    assert!(!target.root(&config.home).exists());

    start(true).write_all(bytes).unwrap();
    assert!(wait(|task| task.cancel.is_none()).error.is_none());

    // Updating an installed bank must not lose the active copy on failure
    // or silently turn a disabled instrument back on.
    start(false).write_all(&corrupt).unwrap();
    assert!(wait(|task| task.cancel.is_none()).error.is_some());
    target.verify(&target.root(&config.home)).unwrap();
    assert!(
        preferences::load(&config.home)
            .unwrap()
            .enabled_sounds
            .contains(&target.id)
    );
    manager
        .change(config.clone(), target.id, SoundAction::Disable)
        .unwrap();
    start(false).write_all(bytes).unwrap();
    assert!(wait(|task| task.cancel.is_none()).error.is_none());
    assert!(
        !preferences::load(&config.home)
            .unwrap()
            .enabled_sounds
            .contains(&target.id)
    );
    manager
        .change(config.clone(), target.id, SoundAction::Enable)
        .unwrap();
}

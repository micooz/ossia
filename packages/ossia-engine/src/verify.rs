use crate::{
    cache, failure, host_target, io_error,
    process::{executable_path, tool_path, Scratch},
    resources::{self, resource_files, Inventory, ResourceFile},
    AppError, ContentHash, Engine, ErrorCode, RunContext,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

#[derive(Clone, Copy)]
enum Verification<'a> {
    Full,
    Startup { svg_marker: &'a Path },
}

impl Engine {
    /// Verifies prepared, immutable resources and runs native converter/version and SVG smoke probes.
    pub fn verify(
        root: &Path,
        scratch_root: &Path,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Self::verify_with_log_root(root, scratch_root, None, context)
    }

    /// Verify resources and the LilyPond version on every backend start. Reuse a successful
    /// SVG probe in the private runtime directory while the engine stays unchanged.
    pub fn verify_for_startup(
        root: &Path,
        run_root: &Path,
        log_root: Option<PathBuf>,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Self::verify_inner(
            root,
            &run_root.join("scratch"),
            log_root,
            Verification::Startup {
                svg_marker: &run_root.join("engine-svg.sha256"),
            },
            context,
        )
    }

    /// Verify the engine and place temporary process logs in the supplied directory.
    pub fn verify_with_log_root(
        root: &Path,
        scratch_root: &Path,
        log_root: Option<PathBuf>,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        Self::verify_inner(root, scratch_root, log_root, Verification::Full, context)
    }

    fn verify_inner(
        root: &Path,
        scratch_root: &Path,
        log_root: Option<PathBuf>,
        verification: Verification<'_>,
        context: &RunContext,
    ) -> Result<Self, AppError> {
        context.check()?;
        let lock = resources::load_lock()?;
        if lock.schema_version != 1 || lock.version != ossia_convert_ly::TARGET {
            return Err(failure("engine-lock", "unsupported engine lock"));
        }
        let target_name = host_target()?;
        let target = lock
            .targets
            .get(target_name)
            .ok_or_else(|| failure("target", "engine target is not locked"))?
            .clone();
        let archive = target.archive.as_ref().ok_or_else(|| {
            AppError::new(
                ErrorCode::RuntimeIncompatible,
                "engine target has not been built and locked",
            )
        })?;
        let root = root.canonicalize().map_err(io_error)?;
        let inventory_bytes =
            fs::read(cache::confined(&root, "resources.json")?).map_err(io_error)?;
        let inventory: Inventory = serde_json::from_slice(&inventory_bytes).map_err(|_| {
            failure(
                "integrity",
                "invalid engine resource inventory; prepare the engine again",
            )
        })?;
        if inventory.schema_version != 1
            || inventory.target != target_name
            || inventory.engine_build_id != target.engine_build_id
            || inventory.archive_sha256 != archive.sha256
        {
            return Err(failure(
                "integrity",
                "engine resources do not match the locked build",
            ));
        }
        let paths = resources(&root, &inventory.files, context)?;
        let mut actual = BTreeSet::new();
        resource_files(&root, &root, &mut actual)?;
        if actual != paths {
            return Err(failure(
                "integrity",
                "engine resource inventory is incomplete",
            ));
        }
        for required in &target.required_directories {
            let path = cache::confined(&root, required)?;
            if !path.is_dir() || fs::read_dir(path).map_err(io_error)?.next().is_none() {
                return Err(failure(
                    "missing-resource",
                    "engine dependency directory is missing or empty",
                ));
            }
        }
        for name in ["lilypond", "musicxml2ly"] {
            let tool = target
                .tools
                .get(name)
                .ok_or_else(|| failure("missing-tool", "engine tool is not declared"))?;
            tool_path(&root, &tool.program)?;
            for arg in &tool.args {
                tool_path(&root, arg)?;
            }
        }
        fs::create_dir_all(scratch_root).map_err(io_error)?;
        let scratch_root = executable_path(&scratch_root.canonicalize().map_err(io_error)?);
        let engine = Self {
            root,
            scratch_root,
            log_root,
            version: lock.version,
            target,
            audio_root: None,
        };
        probes(&engine, context, verification, &inventory_bytes)?;
        Ok(engine)
    }
}

fn resource_file(root: &Path, file: &ResourceFile, context: &RunContext) -> Result<(), AppError> {
    context.check()?;
    let path = cache::confined(root, &file.path)?;
    let bytes = fs::read(&path).map_err(io_error)?;
    if bytes.len() as u64 != file.bytes || ContentHash::of(&bytes) != file.sha256 {
        return Err(failure("integrity", "engine resource is damaged"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if file.executable
            && fs::metadata(path).map_err(io_error)?.permissions().mode() & 0o111 == 0
        {
            return Err(failure(
                "integrity",
                "engine resource lost executable permissions",
            ));
        }
    }
    #[cfg(not(unix))]
    let _ = file.executable;
    Ok(())
}

fn resources(
    root: &Path,
    files: &[ResourceFile],
    context: &RunContext,
) -> Result<BTreeSet<String>, AppError> {
    let mut paths = BTreeSet::new();
    for file in files {
        if !paths.insert(file.path.clone()) {
            return Err(failure("integrity", "duplicate resource entry"));
        }
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, |count| count.get())
        .min(files.len());
    if workers <= 1 {
        for file in files {
            resource_file(root, file, context)?;
        }
        return Ok(paths);
    }
    // Integrity checks are read-only and cancellation-aware, so large immutable
    // resource sets can be hashed concurrently without changing their order.
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let first_failure = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            handles.push(scope.spawn(|| {
                let mut first = None;
                loop {
                    if failed.load(Ordering::Acquire) {
                        break;
                    }
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(file) = files.get(index) else {
                        break;
                    };
                    if let Err(error) = resource_file(root, file, context) {
                        failed.store(true, Ordering::Release);
                        first = Some((index, error));
                        break;
                    }
                }
                first
            }));
        }
        handles
            .into_iter()
            .filter_map(|handle| {
                handle
                    .join()
                    .expect("engine resource verifier thread panicked")
            })
            .min_by_key(|(index, _)| *index)
    });
    match first_failure {
        Some((_, error)) => Err(error),
        None => Ok(paths),
    }
}

fn tool_version(
    engine: &Engine,
    name: &str,
    version: &regex::Regex,
    context: &RunContext,
) -> Result<(), AppError> {
    let scratch = Scratch::new(&engine.scratch_root)?;
    let output = engine.run(name, &["--version"], &scratch, context)?;
    if !output.success || !version.is_match(&output.log) {
        return Err(AppError::new(
            ErrorCode::RuntimeIncompatible,
            format!("{name} version does not match {}", engine.version),
        ));
    }
    Ok(())
}

const SVG_SOURCE: &str = "\\score { { c'1 } \\layout {} }\n";
const SVG_ARGS: &[&str] = &["--svg", "-o", "score", "score.ly"];

fn svg_probe_key(engine: &Engine, inventory: &[u8]) -> ContentHash {
    // The verified inventory binds the target, build ID, archive and every file digest.
    let tool = &engine.target.tools["lilypond"];
    let key = (
        engine.root.as_os_str().as_encoded_bytes(),
        &engine.version,
        ContentHash::of(inventory),
        &tool.program,
        &tool.args,
        SVG_SOURCE,
        SVG_ARGS,
    );
    ContentHash::of(&serde_json::to_vec(&key).expect("SVG probe key serializes"))
}

fn svg_smoke(engine: &Engine, context: &RunContext) -> Result<(), AppError> {
    let scratch = Scratch::new(&engine.scratch_root)?;
    let source = format!("\\version \"{}\"\n{SVG_SOURCE}", engine.version);
    fs::write(scratch.path().join("score.ly"), source).map_err(io_error)?;
    let output = engine.run("lilypond", SVG_ARGS, &scratch, context)?;
    if !output.success || !scratch.path().join("score.svg").is_file() {
        return Err(failure("engine-smoke", "engine SVG smoke test failed"));
    }
    Ok(())
}

fn probes(
    engine: &Engine,
    context: &RunContext,
    verification: Verification<'_>,
    inventory: &[u8],
) -> Result<(), AppError> {
    // The native worker handles default imports. Python is only needed when
    // the caller explicitly requests musicxml2ly, or during a full check.
    let (tools, marker): (&[&str], _) = match verification {
        Verification::Full => (&["lilypond", "musicxml2ly"], None),
        Verification::Startup { svg_marker } => (
            &["lilypond"],
            Some((svg_marker, svg_probe_key(engine, inventory))),
        ),
    };
    let cached = marker.as_ref().is_some_and(|(path, key)| {
        fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && m.len() == 64)
            && fs::read(path).is_ok_and(|bytes| bytes == key.as_str().as_bytes())
    });
    let version =
        regex::Regex::new(&format!(r"\b{}(?:\s|$)", regex::escape(&engine.version))).unwrap();
    // Every probe has its own scratch directory and can fail independently.
    let first_failure = std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(3);
        for (index, &name) in tools.iter().enumerate() {
            let version = &version;
            handles
                .push(scope.spawn(move || (index, tool_version(engine, name, version, context))));
        }
        if !cached {
            handles.push(scope.spawn(|| (2, svg_smoke(engine, context))));
        }
        handles
            .into_iter()
            .filter_map(|handle| {
                let (index, result) = handle
                    .join()
                    .expect("engine verification probe thread panicked");
                result.err().map(|error| (index, error))
            })
            .min_by_key(|(index, _)| *index)
    });
    if let Some((_, error)) = first_failure {
        return Err(error);
    }
    if let Some((path, key)) = marker.filter(|_| !cached) {
        // A failed cache write only costs another probe on the next startup.
        if cache::atomic_write(path, key.as_str().as_bytes()).is_err() {
            tracing::warn!(target: "ossia_diagnostics", event_name = "engine.probe_cache_write_failed", event_fields = "{}");
        }
    }
    Ok(())
}

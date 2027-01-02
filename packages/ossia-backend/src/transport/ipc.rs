use crate::*;
use interprocess::local_socket::{
    GenericFilePath, ListenerOptions,
    tokio::{Listener, Stream, prelude::*},
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const MAX_FRAME: usize = 64 * 1024 * 1024;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    pub runtime: RuntimeInfo,
    pub endpoint: String,
}

pub fn endpoint(home: &Path) -> Result<PathBuf> {
    let hash = ContentHash::of(home.as_os_str().as_encoded_bytes());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let uid = unsafe { libc::geteuid() };
        let directory = std::env::temp_dir().join(format!("ossia-ipc-{uid}"));
        if !directory.exists() {
            let mut builder = std::fs::DirBuilder::new();
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
            match builder.create(&directory) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(storage(e)),
            }
        }
        let meta = std::fs::symlink_metadata(&directory).map_err(storage)?;
        if !meta.is_dir()
            || meta.file_type().is_symlink()
            || meta.uid() != uid
            || meta.permissions().mode() & 0o077 != 0
        {
            return Err(storage(
                "IPC directory must be private and owned by the current user",
            ));
        }
        // A fixed short path also supports deep library roots on macOS's 104-byte socket limit.
        let directory = if directory.as_os_str().len() > 35 {
            PathBuf::from("/tmp").join(format!("ossia-ipc-{uid}"))
        } else {
            directory
        };
        if !directory.exists() {
            let mut builder = std::fs::DirBuilder::new();
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
            match builder.create(&directory) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(storage(e)),
            }
        }
        let meta = std::fs::symlink_metadata(&directory).map_err(storage)?;
        if !meta.is_dir()
            || meta.file_type().is_symlink()
            || meta.uid() != uid
            || meta.permissions().mode() & 0o077 != 0
        {
            return Err(storage("untrusted IPC directory"));
        }
        Ok(directory.join(format!("{}.sock", &hash.as_str()[..48])))
    }
    #[cfg(windows)]
    {
        Ok(PathBuf::from(format!(r"\\.\pipe\ossia-{}", hash)))
    }
}

pub fn listen(path: &Path) -> Result<Listener> {
    let name = path.to_fs_name::<GenericFilePath>().map_err(storage)?;
    let options = ListenerOptions::new()
        .name(name)
        .reclaim_name(true)
        .try_overwrite(true);
    #[cfg(windows)]
    let options = {
        use interprocess::os::windows::{
            local_socket::ListenerOptionsExt, security_descriptor::SecurityDescriptor,
        };
        let descriptor = current_user_descriptor()?;
        options.security_descriptor(SecurityDescriptor::deserialize(&descriptor).map_err(storage)?)
    };
    let listener = options
        .create_tokio()
        .map_err(|e| storage(format!("IPC listener at {}: {e}", path.display())))?;
    // The parent is already 0700; chmod by path works on macOS where fchmod(socket) does not.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(storage)?;
    }
    Ok(listener)
}

#[cfg(windows)]
pub(crate) fn current_user_descriptor() -> Result<widestring::U16CString> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree},
        Security::Authorization::ConvertSidToStringSidW,
        Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(storage(std::io::Error::last_os_error()));
        }
        let mut length = 0;
        GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut length);
        let mut buffer = vec![0u64; (length as usize).div_ceil(8)];
        if GetTokenInformation(
            token,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            length,
            &mut length,
        ) == 0
        {
            CloseHandle(token);
            return Err(storage(std::io::Error::last_os_error()));
        }
        CloseHandle(token);
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut sid = std::ptr::null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut sid) == 0 {
            return Err(storage(std::io::Error::last_os_error()));
        }
        let mut count = 0;
        while *sid.add(count) != 0 {
            count += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(sid, count));
        LocalFree(sid.cast());
        widestring::U16CString::from_str(format!("D:P(A;;GA;;;{text})")).map_err(storage)
    }
}

async fn read_frame(stream: &mut Stream) -> Result<Vec<u8>> {
    let size = stream.read_u32().await.map_err(storage)? as usize;
    if size > MAX_FRAME {
        return Err(invalid("IPC frame too large"));
    }
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes).await.map_err(storage)?;
    Ok(bytes)
}
async fn write_frame(stream: &mut Stream, data: &impl serde::Serialize) -> Result<()> {
    let bytes = serde_json::to_vec(data).map_err(storage)?;
    if bytes.len() > MAX_FRAME {
        return Err(invalid("IPC frame too large"));
    }
    stream
        .write_u32(bytes.len() as u32)
        .await
        .map_err(storage)?;
    stream.write_all(&bytes).await.map_err(storage)?;
    stream.flush().await.map_err(storage)
}

fn is_package_import(params: &Value) -> bool {
    params
        .get("path")
        .and_then(Value::as_str)
        .and_then(|path| Path::new(path).extension())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ossia"))
}

pub async fn call(endpoint: &str, method: &str, params: Value) -> Result<Value> {
    let name = Path::new(endpoint)
        .to_fs_name::<GenericFilePath>()
        .map_err(storage)?;
    let mut stream = tokio::time::timeout(Duration::from_secs(10), Stream::connect(name))
        .await
        .map_err(|_| AppError::new(ErrorCode::RuntimeUnavailable, "IPC connection timed out"))?
        .map_err(|e| AppError::new(ErrorCode::RuntimeUnavailable, e.to_string()))?;
    let package_import = method == "import" && is_package_import(&params);
    write_frame(
        &mut stream,
        &RpcRequest {
            method: method.into(),
            params,
            request_id: Some(uuid::Uuid::new_v4()),
            source: Some(crate::diagnostics::rpc_source()),
        },
    )
    .await?;
    let response_timeout = match method {
        "import" if package_import => Duration::from_secs(200),
        "score-package.open" | "website.import" | "website.lookup" => Duration::from_secs(200),
        "docs" => Duration::from_secs(60),
        "utils" => Duration::from_secs(120),
        "convert"
        | "import"
        | "check"
        | "restore"
        | "output"
        | "job"
        | "evidence"
        | "delete"
        | "purge"
        | "management-archive-score" => Duration::from_secs(45),
        "management-score-copy" | "storage-cleanup" => Duration::from_secs(120),
        _ => Duration::from_secs(15),
    };
    let bytes = tokio::time::timeout(response_timeout, read_frame(&mut stream))
        .await
        .map_err(|_| AppError::new(ErrorCode::RuntimeUnavailable, "runtime did not respond"))??;
    let response: RpcResponse = serde_json::from_slice(&bytes).map_err(storage)?;
    match (response.result, response.error) {
        (_, Some(error)) => Err(error),
        (Some(result), None) => Ok(result),
        _ => Err(storage("invalid IPC response")),
    }
}

mod score_copy;
pub(crate) use score_copy::{read_score_copy, score_copy_listener, serve_score_copies};

pub async fn serve(runtime: Arc<Runtime>, listener: Listener) -> Result<()> {
    loop {
        tokio::select! {
            result=listener.accept()=>{let mut stream=result.map_err(storage)?;let runtime=runtime.clone();tokio::spawn(async move{
                let result:Result<Value>=async{let bytes=tokio::time::timeout(Duration::from_secs(10),read_frame(&mut stream)).await.map_err(|_|invalid("IPC request timed out"))??;let request:RpcRequest=serde_json::from_slice(&bytes).map_err(|e|invalid(e.to_string()))?;
                    let worker=runtime.clone();tokio::task::spawn_blocking(move|| {
                        let request_id = request.request_id.map(|id| id.to_string());
                        crate::diagnostics::with_request(request_id, || {
                            let start = std::time::Instant::now();
                            let result = dispatch(&worker,&request.method,request.params);
                            let method = if tools_method(&request.method) { request.method.as_str() } else { "internal" };
                            let level = if result.is_err() { "warn" } else if matches!(method, "edit" | "check" | "commit" | "import" | "restore" | "output" | "delete" | "purge" | "untrash") { "info" } else { "debug" };
                            crate::diagnostics::event(level, "ipc.operation", json!({"operation":method,"source":request.source,"errorCode":result.as_ref().err().map(|error| error.code),"durationMs":start.elapsed().as_millis() as u64}));
                            result
                        })
                    }).await.map_err(storage)?}.await;
                let response=rpc_response(result);let _=write_frame(&mut stream,&response).await;
            });},
            _=tokio::time::sleep(Duration::from_millis(50))=>{if runtime.stopping.load(std::sync::atomic::Ordering::Acquire){break;}}
        }
    }
    Ok(())
}

fn tools_method(method: &str) -> bool {
    static METHODS: std::sync::OnceLock<std::collections::HashSet<String>> =
        std::sync::OnceLock::new();
    METHODS
        .get_or_init(|| {
            crate::mcp::tools()
                .iter()
                .filter_map(|tool| tool.name.strip_prefix("ossia_").map(str::to_owned))
                .collect()
        })
        .contains(method)
}

fn rpc_response(result: Result<Value>) -> RpcResponse {
    match result {
        Ok(mut value) => {
            normalize_outbound_paths(&mut value);
            RpcResponse {
                result: Some(value),
                error: None,
            }
        }
        Err(mut error) => {
            normalize_outbound_error(&mut error);
            RpcResponse {
                result: None,
                error: Some(error),
            }
        }
    }
}

pub fn dispatch(runtime: &Runtime, method: &str, params: Value) -> Result<Value> {
    match method {
        "handshake" => value(runtime.info()),
        "guide" => {
            let args: crate::guide::GuideArgs = decode(params)?;
            value(crate::guide::document(
                runtime.library.home(),
                args.document.as_deref(),
            )?)
        }
        "status" => {
            let _: EmptyArgs = decode(params)?;
            value(runtime.agent_status()?)
        }
        "skills_list" => {
            let args: AgentSkillsListArgs = decode(params)?;
            value(crate::skills::agent_list(
                runtime.library.home(),
                args.filter,
            )?)
        }
        "skills_read" => {
            let args: AgentSkillReadArgs = decode(params)?;
            value(crate::skills::agent_read(runtime.library.home(), &args.id)?)
        }
        "skills_change" => crate::skills::agent_change(runtime.library.home(), decode(params)?),
        "docs" => value(runtime.docs(decode(params)?)?),
        "doctor" => {
            let _: EmptyArgs = decode(params)?;
            value(runtime.doctor())
        }
        "storage-status" => {
            let _: EmptyArgs = decode(params)?;
            value(runtime.storage_status()?)
        }
        "storage-cleanup" => {
            let _: EmptyArgs = decode(params)?;
            value(runtime.storage_cleanup()?)
        }
        "score-package.open" => runtime.open_local_package(decode(params)?),
        "website.lookup" => runtime.website_lookup(decode(params)?),
        "website.import" => runtime.website_import(decode(params)?),
        "management-lan" => match runtime.lan.get() {
            Some(lan) => lan.manage(decode(params)?),
            None if params.is_null() => {
                Ok(json!({"enabled":false,"name":"","devices":[],"pending":[]}))
            }
            None => Err(invalid("LAN service is disabled")),
        },
        "management-score-copy" => value(runtime.score_copy(decode(params)?)?),
        "management-scores" => value(runtime.management_scores(decode(params)?)?),
        "management-archived-scores" => value(runtime.management_archived_scores(decode(params)?)?),
        "management-score-preview" => value(runtime.management_score_preview(decode(params)?)?),
        "management-archive-score" => value(runtime.management_archive_score(decode(params)?)?),
        "management-service-url" => value(runtime.management_service_url()),
        "management-score-url" => value(runtime.management_score_url(decode(params)?)?),
        "model_services" => value(runtime.model_catalog(decode(params)?)?),
        "midi_notes" => {
            let args: crate::midi_notes::MidiNotesArgs = decode(params)?;
            let bytes = read_input_file(&args.path, "midi notes")?;
            crate::midi_notes::inspect(&bytes, &args)
        }
        "utils" => {
            let args: crate::utils::UtilsArgs = decode(params)?;
            match args {
                crate::utils::UtilsArgs::EnhanceImage {
                    path,
                    output_path,
                    model,
                } => {
                    let bytes = read_input_file(&path, "enhance image")?;
                    value(crate::agent::summarize_job(runtime.enhance_image(
                        path,
                        output_path,
                        model,
                        bytes,
                    )?))
                }
                crate::utils::UtilsArgs::SeparateAudio {
                    path,
                    output_dir,
                    model,
                    stems,
                } => {
                    let bytes = read_input_file(&path, "separate audio")?;
                    value(crate::agent::summarize_job(
                        runtime.separate_audio(path, output_dir, model, stems, bytes)?,
                    ))
                }
                args => crate::utils::run(args),
            }
        }
        "list" => value(runtime.agent_list(decode(params)?)?),
        "update_metadata" => value(runtime.update_metadata(decode(params)?)?),
        "context" => value(runtime.agent_context(decode::<ContextArgs>(params)?.document_id)?),
        "convert" => {
            let args: ConvertArgs = decode(params)?;
            let bytes = read_input_file(&args.path, "convert")?;
            value(crate::agent::summarize_job(runtime.convert(args, bytes)?))
        }
        "import" if is_package_import(&params) => runtime.import_local_package(decode(params)?),
        "import" => {
            let args: ImportArgs = decode(params)?;
            let bytes = read_input_file(&args.path, "import")?;
            value(crate::agent::summarize_job(runtime.import(args, bytes)?))
        }
        "write_source" => value(runtime.write_source(decode(params)?)?),
        "read_source" => value(runtime.read_source(decode(params)?)?),
        "read_drawing" => value(runtime.read_drawing(decode(params)?)?),
        "write_drawing" => value(runtime.write_drawing(decode(params)?)?),
        "edit" => runtime.edit(decode(params)?),
        "check" => value(crate::agent::summarize_job(
            runtime.check(decode(params)?, false)?,
        )),
        "layout" => value(runtime.layout(decode(params)?)?),
        "evidence" => value(runtime.evidence(decode(params)?)?),
        "commit" => value(runtime.commit(decode(params)?)?),
        "history" => value(runtime.agent_history(decode(params)?)?),
        "delete" => value(runtime.delete_document(decode(params)?)?),
        "trash" => value(runtime.trash(decode(params)?)?),
        "untrash" => value(runtime.untrash(decode(params)?)?),
        "purge" => value(runtime.purge(decode(params)?)?),
        "restore" => value(runtime.restore(decode(params)?)?),
        "output" => value(runtime.output(decode(params)?)?),
        "job" => value(runtime.job_outcome(decode(params)?)?),
        "stop" => {
            runtime.stop()?;
            Ok(json!({"stopping":true}))
        }
        "ui-language" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase", deny_unknown_fields)]
            struct LanguageChange {
                #[serde(rename = "language")]
                _language: Option<UiLanguage>,
            }
            let _: LanguageChange = decode(params)?;
            let _guard = preferences::lock(runtime.library.home())?;
            let current = preferences::load(runtime.library.home())?;
            runtime.set_ui_language(current.language);
            value(runtime.ui_language())
        }
        "watch-parent" => {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase", deny_unknown_fields)]
            struct ParentWatch {
                pid: u32,
            }
            let watch: ParentWatch = decode(params)?;
            runtime.set_parent_pid(watch.pid);
            Ok(json!({"watching":true}))
        }
        "integrate" => Err(AppError::unsupported(
            "host integration is not available through backend IPC; use the integrate CLI",
        )),
        _ => Err(invalid("unknown runtime operation")),
    }
}

pub(crate) fn publish_discovery(home: &Path, discovery: &ipc::Discovery) -> Result<()> {
    let run = home.join("run");
    let mut temp = tempfile::NamedTempFile::new_in(&run).map_err(storage)?;
    serde_json::to_writer(&mut temp, discovery).map_err(storage)?;
    temp.as_file().sync_all().map_err(storage)?;
    temp.persist(run.join("runtime.json")).map_err(storage)?;
    Ok(())
}

pub fn read_discovery(home: &Path) -> Result<Discovery> {
    let path = home.join("run/runtime.json");
    let meta = std::fs::symlink_metadata(&path)
        .map_err(|e| AppError::new(ErrorCode::RuntimeUnavailable, e.to_string()))?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(storage("invalid runtime discovery file"));
    }
    let bytes = std::fs::read(path).map_err(storage)?;
    serde_json::from_slice(&bytes).map_err(|_| storage("invalid runtime discovery file"))
}

pub fn verify_handshake(home: &Path, info: &RuntimeInfo) -> Result<()> {
    if info.protocol_version != PROTOCOL_VERSION
        || info.schema_version != SCHEMA_VERSION
        || normalize_path(&info.home) != path_text(home)
    {
        return Err(AppError::new(
            ErrorCode::RuntimeIncompatible,
            "runtime home, protocol or schema mismatch",
        ));
    }
    Ok(())
}

pub async fn connect(home: &Path) -> Result<Discovery> {
    let discovery = read_discovery(home)?;
    let expected = endpoint(home)?;
    if Path::new(&discovery.endpoint) != expected {
        return Err(storage("discovery endpoint does not match library"));
    }
    let info: RuntimeInfo = decode(call(&discovery.endpoint, "handshake", json!({})).await?)?;
    verify_handshake(home, &info)?;
    if info.instance_id != discovery.runtime.instance_id {
        return Err(AppError::new(
            ErrorCode::RuntimeUnavailable,
            "runtime discovery changed; retry",
        ));
    }
    Ok(Discovery {
        runtime: info,
        endpoint: discovery.endpoint,
    })
}

#[cfg(test)]
#[path = "../../tests/transport/ipc.rs"]
mod tests;

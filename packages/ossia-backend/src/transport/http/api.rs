use super::transfer::{events, upload};
use super::{
    AppErrorResponse, CLIENT_ID_HEADER, RequestId, WebState, bind_document, body, id, job_args,
    page_args,
};
use crate::*;
use axum::{
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde_json::json;

pub(super) async fn api(
    State(state): State<WebState>,
    request: Request,
) -> std::result::Result<Response, AppErrorResponse> {
    let path = request
        .uri()
        .path()
        .trim_start_matches("/api/v1/")
        .to_owned();
    let parts: Vec<_> = path.split('/').collect();
    let method = request.method().clone();
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .map(|id| id.0.clone());
    let remote = request.extensions().get::<super::lan::Remote>().copied();
    if parts == ["library", "identity"] && method == "GET" {
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            axum::Json(if let Some(lan)=state.runtime.lan.get(){
               json!({"libraryId":state.runtime.library.library_id(),"name":lan.name(),"tlsRoot":lan.authority.pem})
            }else{json!({"libraryId": state.runtime.library.library_id()})}),
        )
            .into_response());
    }
    if parts == ["library", "score-package"] && method == "POST" {
        return Ok(super::transfer::score_package(state.runtime, request).await?);
    }
    if parts == ["diagnostics", "browser"] && method == "POST" {
        if !request.headers().contains_key(header::ORIGIN) {
            return Err(AppError::new(ErrorCode::Forbidden, "Origin is required").into());
        }
        let diagnostic: BrowserDiagnostic = decode(body(request, 1024).await?)?;
        let mut recent = state
            .runtime
            .browser_diagnostics
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let now = std::time::Instant::now();
        while recent
            .front()
            .is_some_and(|time| now.duration_since(*time) >= std::time::Duration::from_secs(60))
        {
            recent.pop_front();
        }
        if recent.len() >= 30 {
            return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
        }
        recent.push_back(now);
        let (level, name) = match diagnostic.failure {
            BrowserFailure::EventRecovered => ("info", "browser.recovered"),
            BrowserFailure::EventResync => ("info", "browser.resync"),
            BrowserFailure::PlaybackSlow => ("warn", "browser.slow"),
            _ => ("warn", "browser.failure"),
        };
        crate::diagnostics::event(
            level,
            name,
            serde_json::to_value(diagnostic).map_err(storage)?,
        );
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    if method == "POST" && parts == ["library", "score-copy"] {
        if !request.headers().contains_key(header::ORIGIN)
            || request
                .headers()
                .get(header::CONTENT_TYPE)
                .is_none_or(|v| v != "application/json")
        {
            return Err(AppError::new(
                ErrorCode::Forbidden,
                "score copy requires an origin and JSON",
            )
            .into());
        }
        let data = body(request, 16384).await?;
        let result =
            tokio::task::spawn_blocking(move || value(state.runtime.score_copy(decode(data)?)?))
                .await
                .map_err(storage)??;
        return Ok(([(header::CACHE_CONTROL, "no-store")], axum::Json(result)).into_response());
    }
    let pagination = page_args(request.uri().query().unwrap_or(""))?;
    let client_id = request
        .headers()
        .get(CLIENT_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| value.len() <= 128 && value.bytes().all(|byte| byte.is_ascii_graphic()))
        .map(str::to_owned);
    if parts == ["events"] && method == "GET" {
        return events(state, request.uri().query().unwrap_or(""), remote).map_err(Into::into);
    }
    if parts == ["documents"] && method == "POST" {
        return upload(state.runtime, request, request_id)
            .await
            .map_err(Into::into);
    }
    if parts.len() == 4 && parts[0] == "renders" && parts[2] == "pages" && method == "GET" {
        let key: ContentHash = parts[1].to_string().try_into()?;
        let page: u32 = id(parts[3])?;
        let condition = request
            .headers()
            .get(header::IF_NONE_MATCH)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let library = state.runtime.library.clone();
        let (etag, bytes) = tokio::task::spawn_blocking(move || -> Result<_> {
            let (_, render) = library.render(&key)?;
            let asset = &render
                .pages
                .iter()
                .find(|candidate| candidate.page == page)
                .ok_or_else(|| AppError::new(ErrorCode::NotFound, "render page not found"))?
                .artifact;
            let etag = format!("\"{}\"", asset.sha256);
            let unchanged = condition.as_deref().is_some_and(|condition| {
                condition.split(',').any(|value| {
                    let value = value.trim();
                    value == "*" || value.strip_prefix("W/").unwrap_or(value) == etag
                })
            });
            let bytes = if unchanged {
                None
            } else {
                Some(library.read_artifact(asset)?)
            };
            Ok((etag, bytes))
        })
        .await
        .map_err(storage)??;
        return Ok((
            if bytes.is_some() {
                StatusCode::OK
            } else {
                StatusCode::NOT_MODIFIED
            },
            [
                (header::CONTENT_TYPE, "image/svg+xml".to_owned()),
                (header::CACHE_CONTROL, "private, no-cache".to_owned()),
                (header::ETAG, etag),
                (
                    header::CONTENT_SECURITY_POLICY,
                    "default-src 'none'; style-src 'unsafe-inline'; sandbox".to_owned(),
                ),
            ],
            bytes.unwrap_or_default(),
        )
            .into_response());
    }

    if parts.len() == 3 && parts[0] == "jobs" && parts[2] == "output" && method == "GET" {
        let filename = output_filename(request.uri().query().unwrap_or(""))?;
        let job = id(parts[1])?;
        let (outcome, file) =
            tokio::task::spawn_blocking(move || state.runtime.export_download(job))
                .await
                .map_err(storage)??;
        let mut response = match file {
            tempfile::SpooledData::InMemory(bytes) => bytes.into_inner().into_response(),
            tempfile::SpooledData::OnDisk(file) => {
                let stream = tokio_util::io::ReaderStream::new(tokio::fs::File::from_std(file));
                Response::new(axum::body::Body::from_stream(stream))
            }
        };
        response
            .headers_mut()
            .insert(header::CONTENT_LENGTH, outcome.bytes.into());
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&outcome.media_type)
                .map_err(|_| storage("invalid output media type"))?,
        );
        response.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            attachment_header(filename.as_deref())?,
        );
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
        return Ok(response);
    }
    if parts.len() == 4 && parts[0] == "jobs" && parts[2] == "outputs" && method == "GET" {
        let index = parts[3]
            .parse::<usize>()
            .map_err(|_| invalid("output file index must be a nonnegative integer"))?;
        let (media_type, bytes) = state.runtime.export_bytes_at(id(parts[1])?, index)?;
        let mut response = bytes.into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&media_type).map_err(|_| storage("invalid output media type"))?,
        );
        response.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_static("attachment"),
        );
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
        return Ok(response);
    }
    let pinned = request.headers().contains_key(super::LIBRARY_ID_HEADER);
    let runtime = state.runtime.clone();
    let query = request.uri().query().unwrap_or("").to_owned();
    let data = if method == "POST" || method == "PUT" {
        let limit = match (method.as_str(), parts.as_slice()) {
            ("PUT", ["documents", _, "marks", _, _]) => 33 * 1024 * 1024,
            ("PUT", ["documents", _, "drawing"] | ["documents", _, "drawing", _]) => {
                32 * 1024 * 1024
            }
            // Browser writes include the previous and proposed annotations.
            ("PUT", ["documents", _, "selection"]) => 2 * 1024 * 1024,
            _ => 1024 * 1024,
        };
        body(request, limit).await?
    } else {
        json!({})
    };
    let path = parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let work = move || -> Result<(Value, bool)> {
        let p: Vec<_> = path.iter().map(String::as_str).collect();
        let mut queued = false;
        let result = match (method.as_str(), p.as_slice()) {
            ("GET", ["renders", left, "compare", right]) => value(
                runtime
                    .compare_renders(left.to_string().try_into()?, right.to_string().try_into()?)?,
            )?,
            ("GET", ["renders", key, "geometry"]) => {
                value(runtime.geometry(&key.to_string().try_into()?)?)?
            }
            ("GET", ["renders", key, "playback"]) => {
                value(runtime.playback(&key.to_string().try_into()?)?)?
            }
            ("POST", ["documents", doc, "versions", version, "render"]) => {
                queued = true;
                let job = runtime.render_version(id(doc)?, id(version)?)?;
                if let Some(device) = remote {
                    runtime
                        .lan
                        .get()
                        .unwrap()
                        .remember_job(device.0, job.job_id);
                }
                value(job)?
            }
            ("POST", ["jobs", job, "reveal"]) => {
                runtime.reveal_export(id(job)?)?;
                json!({"opened":true})
            }
            ("POST", ["jobs", job, "outputs", index, "reveal"]) => {
                let index = index
                    .parse::<usize>()
                    .map_err(|_| invalid("output file index must be a nonnegative integer"))?;
                runtime.reveal_export_at(id(job)?, index)?;
                json!({"opened":true})
            }
            ("GET", ["status"]) => {
                let mut status = runtime.agent_status()?;
                if remote.is_some() {
                    status.runtime.home.clear();
                    status.documentation.root = None;
                    status.documentation.error = None;
                    status.runtime.capabilities.clear();
                    status.update = None;
                    status.dependency_updates.clear();
                    for job in &mut status.jobs {
                        job.result = None;
                        job.error = None;
                    }
                }
                value(status)?
            }
            ("PUT", ["ui-language"]) => {
                #[derive(serde::Deserialize)]
                #[serde(deny_unknown_fields)]
                struct LanguageChange {
                    language: UiLanguage,
                }
                let change: LanguageChange = decode(data)?;
                let _guard = preferences::lock(runtime.library.home())?;
                let mut current = preferences::load(runtime.library.home())?;
                current.language = Some(change.language);
                preferences::save(runtime.library.home(), &current)?;
                runtime.set_ui_language(current.language);
                value(change.language)?
            }

            ("GET", ["library", "instance"]) => {
                let mut instance = json!({
                    "instanceId": runtime.local_info.instance_id,
                    "webBaseUrl": runtime.web_access().base_url,
                });
                if remote.is_some()
                    && let Some(lan) = runtime.lan.get()
                {
                    instance["tlsRoot"] = json!(lan.authority.pem);
                }
                instance
            }
            ("GET", ["library", "scores"]) => {
                value(runtime.management_scores(pagination.clone())?)?
            }
            ("POST", ["library", "scores", doc, "preview"]) => {
                let retry = data.get("retry").and_then(Value::as_bool).unwrap_or(false);
                value(
                    runtime.management_score_preview(ManagementScorePreviewArgs {
                        document_id: id(doc)?,
                        retry,
                    })?,
                )?
            }
            ("GET", ["documents"]) => value(runtime.agent_list(pagination.clone())?)?,
            ("GET", ["documents", doc]) => {
                let doc = id(doc)?;
                json!({
                    "document": runtime.observe(doc)?,
                    "versions": runtime.agent_history(HistoryArgs {
                        document_id: doc,
                        limit: pagination.limit,
                        offset: pagination.offset,
                    })?
                })
            }
            ("GET", ["documents", doc, "marks", render, client, version]) => {
                if !pinned || !query.is_empty() {
                    return Err(invalid("expected a pinned version request"));
                }
                value(runtime.library.version_marks(
                    id(doc)?,
                    &render.to_string().try_into()?,
                    id(version)?,
                    id(client)?,
                )?)?
            }
            ("GET" | "PUT", ["documents", doc, "marks", render, client]) => {
                if !pinned || !query.is_empty() {
                    return Err(invalid("expected a pinned workspace request"));
                }
                let change = (method == "PUT").then(|| decode(data)).transpose()?;
                value(runtime.sync_marks(
                    id(doc)?,
                    render.to_string().try_into()?,
                    id(client)?,
                    change,
                )?)?
            }
            ("GET", ["documents", doc, "context"]) => {
                let mut context = runtime.context(id(doc)?)?;
                if remote.is_some() {
                    context.document.source_path.clear();
                    if let Some(job) = &mut context.document.last_check {
                        job.result = None;
                        job.error = None;
                    }
                }
                value(context)?
            }
            ("GET", ["documents", doc, "settings"]) => {
                value(runtime.library.score_settings(id(doc)?)?)?
            }
            ("PUT", ["documents", doc, "settings"]) => {
                let document = id(doc)?;
                let settings = runtime
                    .library
                    .save_score_settings(document, decode(data)?)?;
                runtime.emit(
                    "score-settings-changed",
                    Some(document),
                    None,
                    json!({"revision":settings.revision}),
                );
                value(settings)?
            }
            ("GET", ["documents", doc, "memory", key]) => {
                runtime.read_score_memory(id(doc)?, &key.to_string().try_into()?, &query)?
            }
            ("PUT" | "POST", ["documents", doc, "memory", key]) => runtime.update_score_memory(
                id(doc)?,
                &key.to_string().try_into()?,
                data,
                method == "POST",
                &query,
            )?,
            ("GET" | "PUT", ["documents", doc, "drawing", render]) => {
                let document = id(doc)?;
                let key = render.to_string().try_into()?;
                runtime.verify_memory_render(document, &key)?;
                let change = if method == "PUT" {
                    Some(decode(data)?)
                } else {
                    None
                };
                let drawing = if query.is_empty() {
                    runtime.library.drawing_for_render(document, &key, change)?
                } else {
                    let version = id(query
                        .strip_prefix("version=")
                        .ok_or_else(|| invalid("invalid drawing version"))?)?;
                    runtime
                        .library
                        .drawing_for_version(document, &key, version, change)?
                };
                if method == "PUT" {
                    runtime.emit(
                        "drawing-changed",
                        Some(document),
                        None,
                        json!({"renderKey":key,"revision":drawing.revision}),
                    );
                }
                value(drawing)?
            }
            ("GET", ["documents", doc, "drawing"]) => value(runtime.library.drawing(id(doc)?)?)?,
            ("PUT", ["documents", doc, "drawing"]) => {
                let document = id(doc)?;
                let drawing = runtime.save_drawing(document, decode(data)?)?;
                value(drawing)?
            }
            ("POST", ["documents", doc, "locate"]) => {
                value(runtime.locate(id(doc)?, decode(data)?)?)?
            }
            ("PUT", ["documents", doc, "selection"]) => {
                let document_id = id(doc)?;
                let previous = data
                    .get("previousAnnotations")
                    .cloned()
                    .map(decode)
                    .transpose()?;
                let args: Selection = decode(data)?;
                if args.document_id != document_id {
                    return Err(AppError::new(
                        ErrorCode::Forbidden,
                        "path document does not match request",
                    ));
                }
                value(runtime.selection_with_client(args, client_id, previous)?)?
            }
            ("POST", ["documents", doc, "edits"]) => {
                bind_document(&data, id(doc)?)?;
                let args: EditArgs = decode(data)?;
                runtime.edit(args)?
            }
            ("POST", ["documents", doc, "check"]) => {
                let document_id = id(doc)?;
                let mut args: CheckArgs = decode(data)?;
                if args
                    .document_id
                    .is_some_and(|document| document != document_id)
                {
                    return Err(AppError::new(
                        ErrorCode::Forbidden,
                        "path document does not match request",
                    ));
                }
                args.document_id = Some(document_id);
                queued = true;
                value(runtime.check(args, false)?)?
            }
            ("POST", ["documents", doc, "commit"]) => {
                let document_id = id(doc)?;
                let args: CommitArgs = decode(data)?;
                if runtime.library.get_edit(args.edit_id)?.document_id != document_id {
                    return Err(AppError::new(
                        ErrorCode::Forbidden,
                        "path document does not match request",
                    ));
                }
                value(runtime.commit(args)?)?
            }
            ("GET", ["documents", doc, "versions"]) => {
                value(runtime.agent_history(HistoryArgs {
                    document_id: id(doc)?,
                    limit: pagination.limit,
                    offset: pagination.offset,
                })?)?
            }
            ("POST", ["documents", doc, "versions", "delete"]) => {
                let document_id = id(doc)?;
                let args: DeleteVersionsArgs = decode(data)?;
                runtime.delete_versions(document_id, &args.version_ids)?;
                value(())?
            }
            ("POST", ["documents", doc, "restore"]) => {
                let document_id = id(doc)?;
                let args: RestoreArgs = decode(data)?;
                if runtime
                    .library
                    .version_snapshot(args.version_id)?
                    .document_id()
                    != document_id
                {
                    return Err(AppError::new(
                        ErrorCode::Forbidden,
                        "path document does not match request",
                    ));
                }
                queued = true;
                value(runtime.restore(args)?)?
            }
            ("POST", ["outputs"]) => {
                queued = true;
                let args: OutputArgs = decode(data)?;
                if remote.is_some()
                    && (args.output_directory.is_some()
                        || args.output_path.is_some()
                        || matches!(args.source, OutputSource::Job { .. }))
                {
                    return Err(AppError::new(
                        ErrorCode::Forbidden,
                        "job sources and local export destinations require local access",
                    ));
                }
                let job = runtime.output(args)?;
                if let Some(device) = remote {
                    runtime
                        .lan
                        .get()
                        .unwrap()
                        .remember_job(device.0, job.job_id);
                }
                value(job)?
            }
            ("GET", ["jobs", job]) => {
                value(runtime.job_outcome(job_args(&query, id(job)?, JobAction::Get)?)?)?
            }
            ("POST", ["jobs", job, "cancel"]) => {
                value(runtime.job_outcome(job_args(&query, id(job)?, JobAction::Cancel)?)?)?
            }
            _ => return Err(AppError::new(ErrorCode::NotFound, "route not found")),
        };
        Ok((result, queued))
    };
    let result =
        tokio::task::spawn_blocking(move || crate::diagnostics::with_request(request_id, work))
            .await
            .map_err(storage)??;
    let (mut result, queued) = result;
    normalize_outbound_paths(&mut result);
    Ok((
        if queued {
            StatusCode::ACCEPTED
        } else {
            StatusCode::OK
        },
        axum::Json(result),
    )
        .into_response())
}

fn output_filename(query: &str) -> Result<Option<String>> {
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key != "filename" {
            continue;
        }
        let value = value.replace('+', "%20");
        let filename = percent_decode_str(&value)
            .decode_utf8()
            .map_err(|_| invalid("output filename must be UTF-8"))?;
        if filename.is_empty()
            || filename.chars().count() > 240
            || filename
                .chars()
                .any(|character| character.is_control() || matches!(character, '/' | '\\' | '"'))
        {
            return Err(invalid("invalid output filename"));
        }
        return Ok(Some(filename.into_owned()));
    }
    Ok(None)
}

fn attachment_header(filename: Option<&str>) -> Result<HeaderValue> {
    let Some(filename) = filename else {
        return Ok(HeaderValue::from_static("attachment"));
    };
    let fallback: String = filename
        .chars()
        .map(|character| {
            if character.is_ascii_graphic() && !matches!(character, '"' | '\\') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let encoded = utf8_percent_encode(filename, NON_ALPHANUMERIC);
    HeaderValue::from_str(&format!(
        "attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}"
    ))
    .map_err(|_| invalid("invalid output filename"))
}

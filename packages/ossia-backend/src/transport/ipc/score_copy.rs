use super::*;

// Derive only this read-only socket name from the instance UUID. Never accept
// a filesystem path, IPC command or discovery record from the drag payload.
fn copy_endpoint(instance: uuid::Uuid) -> Result<PathBuf> {
    endpoint(Path::new(&format!("score-copy-v1-{instance}")))
}

pub(crate) fn score_copy_listener(runtime: &Runtime) -> Result<Listener> {
    listen(&copy_endpoint(
        runtime.local_info.instance_id.parse().map_err(storage)?,
    )?)
}

pub(crate) async fn read_score_copy(request: &ScoreClaim) -> Result<Option<ScoreChunk>> {
    let path = copy_endpoint(request.offer.source)?;
    decode(call(&path.to_string_lossy(), "read-score-copy", value(request)?).await?)
}

async fn read_request(stream: &mut Stream, runtime: Arc<Runtime>) -> Result<Value> {
    let bytes = tokio::time::timeout(Duration::from_secs(10), read_frame(stream))
        .await
        .map_err(|_| invalid("score copy timed out"))??;
    let request: RpcRequest = serde_json::from_slice(&bytes).map_err(storage)?;
    if request.method != "read-score-copy" {
        return Err(invalid("invalid transfer request"));
    }
    tokio::task::spawn_blocking(move || value(runtime.read_copy(decode(request.params)?, false)?))
        .await
        .map_err(storage)?
}

pub(crate) async fn serve_score_copies(runtime: Arc<Runtime>, listener: Listener) -> Result<()> {
    let mut cleanup = tokio::time::interval(Duration::from_secs(1));
    while !runtime.stopping.load(std::sync::atomic::Ordering::Acquire) {
        tokio::select! {
            _ = cleanup.tick() => runtime.reap_copies(),
            result = listener.accept() => {
                let mut stream = result.map_err(storage)?;
                let runtime = runtime.clone();
                tokio::spawn(async move {
                    let result = read_request(&mut stream, runtime).await;
                    let _ = write_frame(&mut stream, &rpc_response(result)).await;
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../tests/transport/ipc/score_copy.rs"]
mod tests;

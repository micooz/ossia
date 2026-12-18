//! Backend diagnostic context.
pub use ossia_log::{
    ensure_directory, event, flush, init, prepare_relaunch_log, recent_records, request_id,
    with_job, with_request,
};

pub(crate) fn rpc_source() -> crate::RpcSource {
    match ossia_log::role() {
        Some("mcp") => crate::RpcSource::Mcp,
        Some("desktop") => crate::RpcSource::Desktop,
        Some("backend") => crate::RpcSource::Backend,
        _ => crate::RpcSource::Cli,
    }
}

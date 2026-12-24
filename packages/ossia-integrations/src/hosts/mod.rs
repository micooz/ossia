pub(crate) mod antigravity;
pub(crate) mod claude;
pub(crate) mod codex;
pub(crate) mod dsh;
pub(crate) mod kimi_code;
mod marketplace;
mod mcp;
pub(crate) mod opencode;
pub(crate) mod pi;
pub(crate) mod qoder;
mod registration;
pub(crate) mod workbuddy;
pub(crate) mod zcode;

fn plugin_version(marketplace: &str, resources: &[&[u8]], server: &serde_json::Value) -> String {
    let mut identity = marketplace.as_bytes().to_vec();
    identity.push(0);
    identity.extend_from_slice(&crate::TEMPLATE_VERSION.to_be_bytes());
    for bytes in resources {
        identity.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
        identity.extend_from_slice(bytes);
    }
    identity.extend_from_slice(server.to_string().as_bytes());
    let hash = ossia_types::ContentHash::of(&identity).to_string();
    format!("{}+ossia.{}", env!("CARGO_PKG_VERSION"), &hash[..12])
}

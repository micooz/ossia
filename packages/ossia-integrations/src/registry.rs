use crate::agent::AgentAdapter;
use crate::hosts::{
    antigravity, claude, codex, dsh, kimi_code, opencode, pi, qoder, workbuddy, zcode,
};
use crate::HostPaths;

/// A single switch controlling independently installed and recorded profiles.
pub(crate) struct ProfileGroup {
    pub id: &'static str,
    pub profiles: fn() -> Vec<Box<dyn AgentAdapter>>,
    pub client_name: fn(&str) -> &'static str,
}

pub(crate) const GROUPS: &[ProfileGroup] = &[claude::GROUP];

pub(crate) fn is_group(id: &str) -> bool {
    GROUPS.iter().any(|group| group.id == id)
}

pub(crate) fn adapters(paths: &HostPaths) -> Vec<Box<dyn AgentAdapter>> {
    let mut adapters: Vec<Box<dyn AgentAdapter>> = vec![
        Box::new(codex::Codex),
        Box::new(dsh::Dsh),
        Box::new(opencode::OpenCode::default()),
        Box::new(kimi_code::KimiCode::default()),
        Box::new(pi::Pi),
        Box::new(zcode::ZCode),
        Box::new(qoder::Qoder::default()),
        Box::new(antigravity::Antigravity::default()),
    ];
    for group in GROUPS {
        adapters.extend((group.profiles)());
    }
    adapters.extend(
        workbuddy::instances(paths)
            .into_iter()
            .map(|instance| Box::new(instance) as Box<dyn AgentAdapter>),
    );
    adapters
}

pub(crate) fn find_profile<'a>(
    adapters: &'a [Box<dyn AgentAdapter>],
    id: &str,
    profile: &str,
) -> Option<&'a dyn AgentAdapter> {
    adapters
        .iter()
        .map(Box::as_ref)
        .find(|adapter| adapter.id() == id && adapter.profile() == profile)
}

pub(crate) fn matching<'a>(
    adapters: &'a [Box<dyn AgentAdapter>],
    id: &str,
) -> Vec<&'a dyn AgentAdapter> {
    adapters
        .iter()
        .map(Box::as_ref)
        .filter(|a| a.id() == id)
        .collect()
}

pub(crate) fn legacy_targets<'a>(
    adapters: &'a [Box<dyn AgentAdapter>],
    legacy: &'a [crate::LegacyRecord],
) -> impl Iterator<Item = (&'a dyn AgentAdapter, &'a crate::LegacyRecord)> {
    legacy.iter().filter_map(move |item| {
        find_profile(adapters, &item.agent_id, &item.profile).map(|adapter| (adapter, item))
    })
}

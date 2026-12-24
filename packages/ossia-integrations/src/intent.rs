//! Resolve connection intent from the existing store, independently of host
//! availability, plugin enablement and inspection errors.
use crate::{record::ManagedStore, AgentAdapter, ClientPolicy, ManagedRecord};

#[cfg(test)]
#[path = "../tests/intent.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DesiredState {
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SyncAction {
    Skip,
    Refresh,
    Connect,
}

impl DesiredState {
    pub fn group(id: &str, enabled_groups: &[String]) -> Self {
        if enabled_groups.iter().any(|group| group == id) {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }

    /// Pending removals take precedence over ownership during refresh.
    pub fn resolve(
        policy: &ClientPolicy<'_>,
        id: &str,
        enabled_groups: &[String],
        pending_removals: &[String],
        owned: bool,
    ) -> Self {
        if pending_removals.iter().any(|pending| pending == id) {
            Self::Disabled
        } else if policy.independent() {
            Self::group(id, enabled_groups)
        } else if owned {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }

    /// A refresh is permission to ask the adapter to sync. Its normal checks
    /// still protect externally disabled plugins and user-modified files.
    fn sync_action(self, owned: bool) -> SyncAction {
        match (self, owned) {
            (Self::Disabled, _) => SyncAction::Skip,
            (Self::Enabled, true) => SyncAction::Refresh,
            (Self::Enabled, false) => SyncAction::Connect,
        }
    }
}

impl SyncAction {
    pub fn for_profile(
        adapter: &dyn AgentAdapter,
        groups: &[String],
        pending_removals: &[String],
        record: Option<&ManagedRecord>,
    ) -> Self {
        let owned = record.is_some();
        DesiredState::resolve(
            &adapter.client_policy(),
            adapter.id(),
            groups,
            pending_removals,
            owned,
        )
        .sync_action(owned)
    }
}

impl ManagedStore {
    pub(crate) fn clear_removal(&mut self, id: &str) {
        self.pending_removals.retain(|pending| pending != id);
    }

    pub(crate) fn set_group_intent(&mut self, id: &str, enabled: bool) {
        self.enabled_groups.retain(|group| group != id);
        if enabled {
            self.enabled_groups.push(id.into());
        }
    }
}

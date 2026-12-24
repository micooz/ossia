use crate::*;

impl Integrator {
    pub fn agents(&self) -> Result<AgentsSnapshot, AppError> {
        self.agents_with_env(&command::AgentEnvironment::new())
    }

    pub(crate) fn agents_with_env(
        &self,
        environment: &command::AgentEnvironment,
    ) -> Result<AgentsSnapshot, AppError> {
        let loaded = record::load(&self.home)?;
        let adapters = registry::adapters(&self.paths);
        let all = adapters.iter().map(Box::as_ref).collect::<Vec<_>>();
        Ok(AgentsSnapshot {
            agents: self.inspect_agents(environment, &loaded, &all, false),
            connection_order: loaded.store.connection_order,
            syncing: SYNCING.load(Ordering::Relaxed),
            error: None,
        })
    }

    pub(crate) fn inspect_agents(
        &self,
        environment: &command::AgentEnvironment,
        loaded: &record::LoadedStore,
        adapters: &[&dyn AgentAdapter],
        installing: bool,
    ) -> Vec<AgentIntegration> {
        let mut agents = std::thread::scope(|scope| {
            let handles: Vec<_> = adapters
                .iter()
                .map(|adapter| {
                    scope.spawn(move || {
                        command::scanning(|| {
                            self.inspect_profile(environment, loaded, *adapter, installing)
                        })
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().expect("Agent scan panicked"))
                .collect::<Vec<_>>()
        });
        for group in registry::GROUPS {
            let profiles = agents
                .extract_if(.., |a| a.id == group.id)
                .collect::<Vec<_>>();
            agents.extend(group.aggregate(&profiles, &loaded.store));
        }
        agents
    }

    fn inspect_profile(
        &self,
        environment: &command::AgentEnvironment,
        loaded: &record::LoadedStore,
        adapter: &dyn AgentAdapter,
        installing: bool,
    ) -> Option<AgentIntegration> {
        let management_id = record::management_id(adapter.id(), adapter.profile());
        let record = loaded.store.records.get(&management_id);
        let legacy = loaded
            .legacy
            .iter()
            .find(|value| value.agent_id == adapter.id() && value.profile == adapter.profile());
        let result = adapter.detect_with_env(&self.paths, environment);
        let (detected, detection_error) = match result {
            Ok(detected) => (detected, None),
            Err(error) => (None, Some(error)),
        };
        if detected.is_none() && detection_error.is_none() && record.is_none() && legacy.is_none() {
            return None;
        }
        let mut inspection_error = detection_error.as_ref().map(|error| error.message.clone());
        let inspection = if detection_error.is_some() {
            Ok(AgentInspection {
                state: AgentState::Unavailable,
                installed: false,
                enabled: false,
                path: None,
                message: None,
                conflicts: Vec::new(),
            })
        } else {
            match (&detected, record, legacy) {
                (Some(_), None, Some(_)) => Ok(AgentInspection {
                    state: AgentState::UpdateRequired,
                    installed: false,
                    enabled: true,
                    path: None,
                    message: Some(AgentNotice::LegacyReinstall),
                    conflicts: Vec::new(),
                }),
                (Some(detected), record, _) => {
                    let ctx = AgentContext::new(self, detected);
                    if installing {
                        preview::inspect(adapter, &ctx, record)
                    } else {
                        adapter.status(&ctx, record)
                    }
                }
                (None, Some(record), _) => Ok(AgentInspection {
                    state: AgentState::Unavailable,
                    installed: false,
                    enabled: false,
                    path: Some(record.shared_root.clone()),
                    message: Some(AgentNotice::HostUnavailable),
                    conflicts: Vec::new(),
                }),
                (None, None, Some(_)) => Ok(AgentInspection {
                    state: AgentState::UpdateRequired,
                    installed: false,
                    enabled: false,
                    path: None,
                    message: Some(AgentNotice::LegacyHostUnavailable),
                    conflicts: Vec::new(),
                }),
                (None, None, None) => unreachable!(),
            }
        }
        .unwrap_or_else(|error| {
            let detected = detected
                .as_ref()
                .expect("inspection requires a detected host");
            let ctx = AgentContext::new(self, detected);
            inspection_error = Some(format!(
                "{}: {}",
                path_text(adapter.config_path(&ctx)),
                error.message
            ));
            AgentInspection {
                state: AgentState::Unavailable,
                installed: false,
                enabled: false,
                path: None,
                message: None,
                conflicts: Vec::new(),
            }
        });
        let config_root = detected
            .as_ref()
            .map(|value| path_text(&value.config_root))
            .unwrap_or_else(|| adapter.default_config_root(&self.paths));
        let config_path = detected
            .as_ref()
            .map(|value| {
                let ctx = AgentContext::new(self, value);
                path_text(adapter.config_path(&ctx))
            })
            .or_else(|| {
                record
                    .and_then(|record| record.entries.first())
                    .map(|entry| normalize_path(&entry.path))
            })
            .unwrap_or_default();
        let mut agent = AgentIntegration {
            id: adapter.id().into(),
            name: adapter.name().into(),
            icon: adapter.icon().into(),
            instance_group: adapter.instance_group().map(Into::into),
            method: adapter.method(),
            state: inspection.state,
            error: inspection_error,
            installed: inspection.installed,
            enabled: inspection.enabled,
            // Legacy entries are shown as managed on the migration path only.
            managed: record.is_some() || (legacy.is_some() && detection_error.is_none()),
            pending_removal: record.is_some()
                && intent::DesiredState::resolve(
                    &adapter.client_policy(),
                    adapter.id(),
                    &loaded.store.enabled_groups,
                    &loaded.store.pending_removals,
                    record.is_some(),
                ) == intent::DesiredState::Disabled,
            sync_error: None,
            version: detected
                .as_ref()
                .and_then(|value| (!value.version.is_empty()).then(|| value.version.clone())),
            executable: detected.as_ref().map(|value| path_text(&value.executable)),
            config_root,
            config_path,
            profile: adapter.visible_profile().map(Into::into),
            path: inspection.path.map(|value| normalize_path(&value)),
            reload_hint: Some(adapter.reload_hint()),
            message: inspection.message,
            hosts: Vec::new(),
            conflicts: inspection
                .conflicts
                .into_iter()
                .map(|mut conflict| {
                    conflict.target = normalize_path(&conflict.target);
                    conflict
                })
                .collect(),
        };
        // A recoverable sync failure must not expose the forget-ownership action.
        if !agent.pending_removal
            && agent.error.is_none()
            && agent.conflicts.is_empty()
            && matches!(agent.state, AgentState::Installed | AgentState::Broken)
        {
            agent.sync_error = loaded.store.group_problems.get(&management_id).cloned();
            if agent.sync_error.is_some() {
                agent.state = AgentState::Broken;
                agent.enabled = false;
            }
        }
        adapter.client_policy().present(&mut agent);
        Some(agent)
    }
}

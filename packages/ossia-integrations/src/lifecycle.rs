use crate::*;

enum Change {
    Install { overwrite: bool },
    Remove,
    ConnectNewProfile,
}

impl AgentContext<'_> {
    /// Manual changes commit per profile. Automatic additions join the sync
    /// transaction, using the same record keys and connection ordering.
    fn change(
        &self,
        store: &mut record::ManagedStore,
        adapter: &dyn AgentAdapter,
        key: &str,
        change: Change,
    ) -> Result<(), AppError> {
        let id = adapter.id();
        let previous = store.records.get(key);
        if matches!(change, Change::Remove) {
            if let Some(previous) = previous {
                adapter.remove(self, previous)?;
                store.records.remove(key);
                if !store.records.values().any(|r| r.agent_id == id) {
                    store.connection_order.retain(|agent| agent != id);
                }
            }
            return Ok(());
        }
        let overwrite = matches!(change, Change::Install { overwrite: true });
        let entries = adapter.install(self, previous, overwrite)?;
        // Keep the original Windows path encoding for each record creation route.
        let encode = |path: &Path| match change {
            Change::ConnectNewProfile => path_text(path),
            _ => path.to_string_lossy().into_owned(),
        };
        if !store.connection_order.iter().any(|agent| agent == id) {
            store.connection_order.push(id.into());
        }
        store.records.insert(
            key.into(),
            ManagedRecord {
                management_id: key.into(),
                agent_id: id.into(),
                method: adapter.method(),
                profile: adapter.profile().into(),
                template_version: TEMPLATE_VERSION,
                home: encode(&self.integrator.home),
                executable: encode(self.executable()),
                shared_root: encode(self.shared_root()),
                updated_at: record::now(),
                entries,
            },
        );
        Ok(())
    }
}

impl Integrator {
    /// Forget a managed Agent whose status cannot be inspected, without changing its host files.
    pub fn forget_agent(&self, id: &str) -> Result<AgentsSnapshot, AppError> {
        let shared = record::shared_lock(&self.shared_root)?;
        let lock = record::lock(&self.home)?;
        let snapshot = self.agents()?;
        if !snapshot
            .agents
            .iter()
            .any(|agent| agent.id == id && agent.managed && agent.error.is_some())
        {
            return Err(AppError::invalid(
                "Agent has no managed integration with an inspection error",
            ));
        }
        let mut store = record::load(&self.home)?.store;
        store.records.retain(|_, record| record.agent_id != id);
        store.connection_order.retain(|agent_id| agent_id != id);
        store.enabled_groups.retain(|agent_id| agent_id != id);
        for adapter in registry::adapters(&self.paths)
            .iter()
            .filter(|adapter| adapter.id() == id)
        {
            store
                .group_problems
                .remove(&record::management_id(id, adapter.profile()));
        }
        record::write(&self.home, &store)?;
        drop(lock);
        drop(shared);
        self.agents()
    }

    pub fn set_agents(&self, change: AgentsChange) -> Result<AgentsMutation, AppError> {
        let environment = command::AgentEnvironment::new();
        let _shared = record::shared_lock(&self.shared_root)?;
        let _record = record::lock(&self.home)?;
        let loaded = record::load(&self.home)?;
        let mut store = loaded.store;
        let adapters = registry::adapters(&self.paths);
        self.cleanup_legacy(&adapters, &loaded.legacy, &environment)?;
        let mut problems = Vec::new();
        let mut persisted = false;
        for id in &change.agent_ids {
            let matching = registry::matching(&adapters, id);
            let Some(first) = matching.first() else {
                problems.push(AgentProblem {
                    agent_id: id.clone(),
                    message: "unknown Agent".into(),
                });
                continue;
            };
            let policy = first.client_policy();
            if policy.independent() {
                store.enabled_groups.retain(|group| group != id);
                if change.enabled {
                    store.enabled_groups.push(id.clone());
                }
                record::write(&self.home, &store)?;
            }
            for adapter in matching {
                let management_id = record::management_id(adapter.id(), adapter.profile());
                let detection = adapter.detect_with_env(&self.paths, &environment);
                if let Err(error) = &detection {
                    problems.push(AgentProblem {
                        agent_id: id.clone(),
                        message: format!("{}: {}", adapter.profile(), error.message),
                    });
                    continue;
                }
                let Some(detected) = detection? else {
                    if policy.independent()
                        && (change.enabled || !store.records.contains_key(&management_id))
                    {
                        continue;
                    }
                    problems.push(AgentProblem {
                        agent_id: id.clone(),
                        message: format!("{} is unavailable", adapter.name()),
                    });
                    continue;
                };
                let ctx = AgentContext::new(self, &detected);
                let action = if change.enabled {
                    Change::Install {
                        overwrite: change.overwrite,
                    }
                } else {
                    Change::Remove
                };
                let result = ctx.change(&mut store, adapter, &management_id, action);
                if policy.independent() || (policy.auto_connect() && result.is_ok()) {
                    match &result {
                        Ok(()) => {
                            store.group_problems.remove(&management_id);
                        }
                        Err(error) => {
                            store
                                .group_problems
                                .insert(management_id.clone(), normalize_path(&error.message));
                        }
                    }
                }
                if let Err(error) = result {
                    problems.push(AgentProblem {
                        agent_id: id.clone(),
                        message: format!(
                            "{}: {}",
                            adapter.profile(),
                            normalize_path(&error.message)
                        ),
                    });
                }
                ctx.files.finish(record::write(&self.home, &store))?;
                persisted = true;
            }
        }
        if !persisted {
            record::write(&self.home, &store)?;
        }
        drop(_record);
        drop(_shared);
        Ok(AgentsMutation {
            snapshot: self.agents_with_env(&environment)?,
            problems,
        })
    }

    pub fn sync_managed(&self) -> Result<AgentsSnapshot, AppError> {
        let environment = command::AgentEnvironment::new();
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                SYNCING.store(false, Ordering::Relaxed);
            }
        }
        SYNCING.store(true, Ordering::Relaxed);
        let _guard = Guard;
        let result = (|| {
            let _shared = record::shared_lock(&self.shared_root)?;
            let _record = record::lock(&self.home)?;
            let loaded = record::load(&self.home)?;
            let mut store = loaded.store;
            let adapters = registry::adapters(&self.paths);
            let mut pending = transaction::FileTransaction::default();
            for current in store.records.values_mut() {
                let Some(adapter) =
                    registry::find_profile(&adapters, &current.agent_id, &current.profile)
                else {
                    continue;
                };
                if adapter.client_policy().independent()
                    && !store.enabled_groups.contains(&current.agent_id)
                {
                    continue;
                }
                let Ok(Some(detected)) = adapter.detect_with_env(&self.paths, &environment) else {
                    continue;
                };
                let ctx = AgentContext::new(self, &detected);
                match adapter.sync(&ctx, current) {
                    Ok(Some(entries)) => {
                        pending.append(ctx.files);
                        store.group_problems.remove(&current.management_id);
                        current.entries = entries;
                        current.updated_at = record::now();
                        current.template_version = TEMPLATE_VERSION;
                        current.executable = self.executable.to_string_lossy().into_owned();
                        current.shared_root = self.shared_root.to_string_lossy().into_owned();
                    }
                    Err(error) if adapter.client_policy().auto_connect() => {
                        store.group_problems.insert(
                            current.management_id.clone(),
                            normalize_path(&error.message),
                        );
                    }
                    _ => {}
                }
            }
            // Each enabled group owns independent profiles. A failed profile must not
            // undo other clients or disable retries on subsequent syncs.
            for group in registry::GROUPS {
                if !store.enabled_groups.iter().any(|id| id == group.id) {
                    continue;
                }
                for adapter in registry::matching(&adapters, group.id) {
                    let management_id = record::management_id(adapter.id(), adapter.profile());
                    if store.records.contains_key(&management_id) {
                        continue;
                    }
                    let Ok(Some(detected)) = adapter.detect_with_env(&self.paths, &environment)
                    else {
                        continue;
                    };
                    let ctx = AgentContext::new(self, &detected);
                    match ctx.change(
                        &mut store,
                        adapter,
                        &management_id,
                        Change::ConnectNewProfile,
                    ) {
                        Ok(()) => {
                            pending.append(ctx.files);
                            store.group_problems.remove(&management_id);
                        }
                        Err(error) => {
                            store
                                .group_problems
                                .insert(management_id, normalize_path(&error.message));
                        }
                    }
                }
            }
            pending.finish(record::write(&self.home, &store))
        })();
        drop(_guard);
        result?;
        self.agents_with_env(&environment)
    }

    fn cleanup_legacy(
        &self,
        adapters: &[Box<dyn AgentAdapter>],
        legacy: &[record::LegacyRecord],
        environment: &command::AgentEnvironment,
    ) -> Result<(), AppError> {
        for (adapter, item) in registry::legacy_targets(adapters, legacy) {
            let Some(detected) = adapter.detect_with_env(&self.paths, environment)? else {
                return Err(AppError::new(
                    ErrorCode::Conflict,
                    format!(
                        "cannot clean legacy {} integration while the host is unavailable",
                        adapter.name()
                    ),
                ));
            };
            let ctx = AgentContext::new(self, &detected);
            adapter.remove_legacy(&ctx, item)?;
        }
        Ok(())
    }
}

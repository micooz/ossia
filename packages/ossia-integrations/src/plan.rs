//! A prepared change to host files and the ownership entries it will produce.
use crate::{
    transaction::{File, FileTransaction},
    *,
};

#[cfg(test)]
#[path = "../tests/plan.rs"]
mod tests;

pub(crate) struct IntegrationPlan {
    changes: Vec<File>,
    entries: Vec<ManagedEntry>,
}

impl IntegrationPlan {
    pub fn new(changes: impl IntoIterator<Item = File>, entries: Vec<ManagedEntry>) -> Self {
        Self {
            changes: changes.into_iter().collect(),
            entries,
        }
    }

    /// Direct configuration changes remain reversible until record persistence.
    pub fn execute(self, ctx: &AgentContext) -> Result<Vec<ManagedEntry>, AppError> {
        ctx.files.apply(self.changes)?;
        Ok(self.entries)
    }

    /// External installers own their registration once activation succeeds.
    /// Keep the rollback boundary at activation, including for plugin updates.
    pub fn activate(
        self,
        activate: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<Vec<ManagedEntry>, AppError> {
        let files = FileTransaction::default();
        files.publish(self.changes)?;
        files.finish(activate())?;
        Ok(self.entries)
    }
}

/// Plugin previews and installs check the same file destinations before any
/// host-specific registration changes. Refresh eligibility is host-specific.
pub(crate) struct PluginPlan {
    files: Vec<FilePlan>,
    pub conflicts: Vec<AgentConflict>,
}

impl PluginPlan {
    pub fn inspect(
        files: Vec<FilePlan>,
        previous: Option<&ManagedRecord>,
        overwrite: bool,
    ) -> Self {
        let conflicts = if overwrite {
            Vec::new()
        } else {
            file_conflicts(&files, previous)
        };
        Self { files, conflicts }
    }

    pub fn checked(self) -> Result<Vec<FilePlan>, AppError> {
        if !self.conflicts.is_empty() {
            return Err(conflict_error(&self.conflicts));
        }
        Ok(self.files)
    }

    pub fn prepare(files: Vec<FilePlan>) -> Result<IntegrationPlan, AppError> {
        let mut changes = Vec::with_capacity(files.len());
        let mut entries = Vec::with_capacity(files.len());
        for file in files {
            let mut change = File::read(file.path)?;
            entries.push(file_entry(&change.path, &file.bytes, file.kind));
            change.after = Some(file.bytes);
            changes.push(change);
        }
        Ok(IntegrationPlan::new(changes, entries))
    }
}

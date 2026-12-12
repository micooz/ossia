use super::*;

impl MetadataValue {
    pub(crate) fn role(&self) -> Option<&str> {
        self.role.as_deref()
    }
}

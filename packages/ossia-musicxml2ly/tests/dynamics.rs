use super::*;

impl Dynamic {
    pub(crate) fn placement(&self) -> Option<Placement> {
        self.placement.0
    }
}

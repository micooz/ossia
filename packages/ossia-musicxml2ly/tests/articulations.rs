use super::*;

impl Articulation {
    pub(crate) fn point_direction(&self) -> Option<&str> {
        self.point_direction.as_deref()
    }
    pub(crate) fn placement(&self) -> Option<&str> {
        self.placement.as_deref()
    }
    pub(crate) fn substitution(&self) -> bool {
        self.substitution
    }
    pub(crate) fn alternate(&self) -> bool {
        self.alternate
    }
    pub(crate) fn finger(&self) -> Option<&Finger> {
        self.finger.as_ref()
    }
    pub(crate) fn bend_alter(&self) -> Option<&ChromaticInterval> {
        self.bend_alter.as_ref()
    }
    pub(crate) fn pre_bend(&self) -> bool {
        self.pre_bend
    }
    pub(crate) fn release(&self) -> Option<FloatType> {
        self.release
    }
}

use super::*;

impl Note {
    pub(crate) fn with_duration(mut self, duration: Duration) -> Self {
        self.set_duration(duration);
        self
    }
}

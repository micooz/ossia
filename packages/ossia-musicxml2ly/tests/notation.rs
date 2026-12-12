use super::*;

impl Tie {
    pub(crate) fn placement(&self) -> Option<Placement> {
        self.placement
    }
    pub(crate) fn style(&self) -> TieStyle {
        self.style
    }
}

impl Lyric {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        let mut lyric = Self::unsung();
        lyric.text = Some(text.into());
        lyric.said_syllabic = true;
        lyric
    }
    pub(crate) fn components(&self) -> &[Lyric] {
        &self.components
    }
    pub(crate) fn identifier(&self) -> String {
        self.identifier
            .clone()
            .unwrap_or_else(|| self.number.to_string())
    }
    pub(crate) fn is_hidden(&self) -> bool {
        self.hidden.0
    }
}

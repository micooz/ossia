use super::*;

impl RepeatExpression {
    pub(crate) fn kind(&self) -> RepeatExpressionKind {
        self.kind
    }
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

use super::*;

impl Stream {
    pub(crate) fn parts(&self) -> Vec<&Stream> {
        self.events
            .iter()
            .filter_map(|event| match &event.element {
                StreamElement::Stream(stream) => Some(stream.as_ref()),
                _ => None,
            })
            .filter(|stream| matches!(stream.kind, StreamKind::Part | StreamKind::PartStaff))
            .collect()
    }
    pub(crate) fn measures(&self) -> Vec<&Stream> {
        self.streams_of_kind(StreamKind::Measure)
    }
    pub(crate) fn voices(&self) -> Vec<&Stream> {
        self.streams_of_kind(StreamKind::Voice)
    }
    pub(crate) fn streams_of_kind(&self, kind: StreamKind) -> Vec<&Stream> {
        self.events
            .iter()
            .filter_map(|event| match &event.element {
                StreamElement::Stream(stream) => Some(stream.as_ref()),
                _ => None,
            })
            .filter(|stream| stream.kind == kind)
            .collect()
    }
    pub(crate) fn stream_style(&self) -> Option<&crate::style::StreamStyle> {
        self.labels.style.as_deref()
    }
}

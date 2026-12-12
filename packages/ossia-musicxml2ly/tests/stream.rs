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

#[test]
fn simultaneous_marks_sort_before_the_attack_and_preserve_slur_endpoints() {
    use crate::spanner::SpannerKind;
    let mut stream = Stream::with_kind(StreamKind::Measure);
    for (offset, pitch) in [(0.0, "C4"), (1.0, "D4")] {
        stream.insert(
            offset,
            Note::from_name(pitch)
                .unwrap()
                .with_duration(Duration::quarter()),
        );
    }
    stream.add_spanner(Spanner::new(SpannerKind::Slur, vec![0, 1]));
    stream.insert(0.0, ChordSymbol::no_chord(None));
    stream.insert(0.0, MetronomeMark::default());
    stream.insert(0.0, Barline::default());
    stream.insert(0.0, RehearsalMark::new("A"));
    let leaves = stream.leaves();
    assert!(matches!(
        leaves.as_slice(),
        [
            (_, StreamElement::RehearsalMark(_)),
            (_, StreamElement::Barline(_)),
            (_, StreamElement::MetronomeMark(_)),
            (_, StreamElement::ChordSymbol(_)),
            (_, StreamElement::Note(_)),
            (_, StreamElement::Note(_)),
        ]
    ));
    assert_eq!(leaves[3].1.duration().unwrap().quarter_length(), 0.0);
    assert_eq!(stream.end_offset(), 2.0);
    assert_eq!(stream.spanners()[0].spanned(), [Some(4), Some(5)]);
}

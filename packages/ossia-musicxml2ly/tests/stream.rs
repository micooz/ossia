use super::*;

impl Stream {
    pub(crate) fn with_kind(kind: StreamKind) -> Self {
        Self::from_events(kind, Vec::new())
    }

    /// Build fixture events before assigning leaf indices to spanners.
    pub(crate) fn insert(&mut self, offset: FloatType, element: impl Into<StreamElement>) {
        assert!(self.spanners().is_empty());
        self.events.push(StreamEvent::new(offset, element));
        self.events.sort_by(|left, right| {
            let grace =
                |event: &StreamEvent| event.element.duration().is_some_and(Duration::is_grace);
            left.offset
                .total_cmp(&right.offset)
                .then(
                    left.element
                        .class_sort_order()
                        .cmp(&right.element.class_sort_order()),
                )
                .then(grace(right).cmp(&grace(left)))
        });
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
fn sorting_by_offset_preserves_the_callers_order_for_simultaneous_events() {
    let stream = Stream::from_events(
        StreamKind::Measure,
        vec![
            StreamEvent::new(1.0, Rest::new(Duration::quarter())),
            StreamEvent::new(0.0, ChordSymbol::no_chord(None)),
            StreamEvent::new(0.0, MetronomeMark::default()),
        ],
    );
    let leaves = stream.leaves();
    assert!(matches!(
        leaves.as_slice(),
        [
            (0.0, StreamElement::ChordSymbol(_)),
            (0.0, StreamElement::MetronomeMark(_)),
            (1.0, StreamElement::Rest(_)),
        ]
    ));
    assert_eq!(leaves[0].1.duration().unwrap().quarter_length(), 0.0);
    assert_eq!(stream.end_offset(), 2.0);
}

#[test]
fn staff_group_rejects_invalid_symbols_without_losing_the_previous_one() {
    let mut group = StaffGroup::new(vec![0, 1]);
    group.set_symbol(Some("BRACKET")).unwrap();
    assert!(group.set_symbol(Some("curve")).is_err());
    assert_eq!(group.symbol(), Some("bracket"));
    group.set_symbol(None).unwrap();
    assert_eq!(group.symbol(), None);
}

#[test]
fn nested_streams_keep_absolute_offsets_and_depth_first_leaf_order() {
    let mut voice = Stream::with_kind(StreamKind::Voice);
    voice.insert(
        1.0 / 3.0,
        Note::from_name("D4")
            .unwrap()
            .with_duration(Duration::quarter()),
    );
    let mut measure = Stream::with_kind(StreamKind::Measure);
    measure.insert(1.0 / 3.0, voice);
    let mut part = Stream::with_kind(StreamKind::Part);
    part.insert(1.0 / 3.0, measure);
    part.insert(0.5, Rest::new(Duration::quarter()));
    let leaves = part.leaves();
    assert!(matches!(
        leaves.as_slice(),
        [(1.0, StreamElement::Note(_)), (0.5, StreamElement::Rest(_))]
    ));
    assert_eq!(part.end_offset(), 2.0);
}

#[test]
fn advancing_a_split_staff_counts_its_shared_silence_only_once() {
    let mut short = Stream::with_kind(StreamKind::Measure);
    short.insert(0.0, crate::rest::Rest::new(Duration::quarter()));
    short.staff_duration = 3.0;
    short.set_padding_left(2.0);
    let mut part = Stream::with_kind(StreamKind::PartStaff);
    part.insert(0.0, short);
    part.insert(3.0, Stream::with_kind(StreamKind::Measure));
    let mut score = Stream::with_kind(StreamKind::Score);
    score.insert(0.0, part);
    score.advance_measures(|bar| if bar.staff_duration > 0.0 { 3.0 } else { 0.0 });
    let part = score.parts()[0];
    assert_eq!(part.events()[1].offset(), 4.0);
    assert_eq!(part.measures()[0].padding_left(), 0.0);
}

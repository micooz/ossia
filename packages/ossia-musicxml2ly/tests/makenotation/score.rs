use super::*;

#[test]
fn explicit_beams_on_unpitched_strokes_disable_automatic_beaming() {
    use crate::notation::{Beam, Beams};
    use crate::percussion::Unpitched;
    let mut stream = Stream::with_kind(crate::stream::StreamKind::Measure);
    stream.insert(0.0, StreamElement::Unpitched(Unpitched::new()));
    assert!(!beams_made(&stream));
    let mut stroke = Unpitched::new();
    let mut beams = Beams::new();
    beams.beams_mut().push(Beam::Start);
    stroke.written_mut().set_beams(beams);
    stream.insert(1.0, StreamElement::Unpitched(stroke));
    assert!(beams_made(&stream));
}

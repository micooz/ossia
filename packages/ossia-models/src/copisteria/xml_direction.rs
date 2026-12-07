//! Write clefs and directions to MusicXML.
use super::Direction;
use anyhow::{bail, Result};
use std::fmt::Write;

pub(super) fn clef(name: &str) -> (&str, Option<u8>, i8) {
    match name {
        "G1" => ("G", Some(1), 0),
        "F4" => ("F", Some(4), 0),
        "F3" => ("F", Some(3), 0),
        "F5" => ("F", Some(5), 0),
        "C1" => ("C", Some(1), 0),
        "C2" => ("C", Some(2), 0),
        "C3" => ("C", Some(3), 0),
        "C4" => ("C", Some(4), 0),
        "C5" => ("C", Some(5), 0),
        "G2_8b" => ("G", Some(2), -1),
        "G2_8a" => ("G", Some(2), 1),
        "G2_15b" => ("G", Some(2), -2),
        "G2_15a" => ("G", Some(2), 2),
        "F4_8b" => ("F", Some(4), -1),
        "F4_8a" => ("F", Some(4), 1),
        "F4_15b" => ("F", Some(4), -2),
        "F4_15a" => ("F", Some(4), 2),
        "perc" => ("percussion", None, 0),
        _ => ("G", Some(2), 0),
    }
}
pub(super) fn direction(xml: &mut String, item: &Direction, staff: usize) -> Result<()> {
    if item.kind == "clef" {
        let (sign, line, octave) = clef(&item.value);
        write!(
            xml,
            "<attributes><clef number=\"{staff}\"><sign>{sign}</sign>"
        )
        .unwrap();
        if let Some(line) = line {
            write!(xml, "<line>{line}</line>").unwrap();
        }
        if octave != 0 {
            write!(xml, "<clef-octave-change>{octave}</clef-octave-change>").unwrap();
        }
        xml.push_str("</clef></attributes>");
        return Ok(());
    }
    let placement = if item.below == Some(true) {
        "below"
    } else {
        "above"
    };
    write!(xml, "<direction placement=\"{placement}\"><direction-type>").unwrap();
    match item.kind {
        "dyn"
            if [
                "p", "pp", "ppp", "pppp", "ppppp", "mp", "mf", "f", "ff", "fff", "ffff", "fffff",
                "fp", "fz", "sf", "sfz", "sffz", "sfp", "sfpp", "rf", "rfz", "pf",
            ]
            .contains(&item.value.as_str()) =>
        {
            write!(xml, "<dynamics><{}/></dynamics>", item.value).unwrap();
        }
        "wedge" if ["crescendo", "diminuendo", "stop"].contains(&item.value.as_str()) => {
            write!(xml, "<wedge type=\"{}\"/>", item.value).unwrap();
        }
        "pedal" if ["start", "stop"].contains(&item.value.as_str()) => {
            write!(xml, "<pedal type=\"{}\" line=\"yes\"/>", item.value).unwrap();
        }
        "segno" | "coda" => {
            write!(xml, "<{} />", item.kind).unwrap();
        }
        "octave" => {
            let (kind, size) = item
                .value
                .split_once('/')
                .ok_or_else(|| anyhow::anyhow!("invalid octave shift"))?;
            if !["up", "down", "stop"].contains(&kind) || !["8", "15"].contains(&size) {
                bail!("invalid octave shift");
            }
            write!(xml, "<octave-shift type=\"{kind}\" size=\"{size}\"/>").unwrap();
        }
        _ => bail!("invalid MusicXML direction"),
    }
    write!(xml, "</direction-type><staff>{staff}</staff></direction>").unwrap();
    Ok(())
}

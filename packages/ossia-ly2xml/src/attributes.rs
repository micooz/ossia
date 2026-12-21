use crate::events::Tick;
use crate::score::{key_signature, Part};
use crate::tablature::write_tuning;
use crate::write::Xml;
use crate::{invalid_events, Result};
use ossia_types::AppError;

pub(super) fn write_attributes(
    xml: &mut Xml,
    part: &Part,
    time: Tick,
    divisions: Option<Tick>,
    meter: Option<&super::events::TimeSignature>,
    multi_rest: usize,
) -> Result<()> {
    let keys = part
        .staves
        .iter()
        .enumerate()
        .filter_map(|(i, staff)| staff.keys.get(&time).map(|k| (i, k)))
        .collect::<Vec<_>>();
    let clefs = part
        .staves
        .iter()
        .enumerate()
        .filter_map(|(i, staff)| staff.clefs.get(&time).map(|c| (i, c)))
        .collect::<Vec<_>>();
    let transpositions = part
        .staves
        .iter()
        .enumerate()
        .filter_map(|(i, staff)| staff.transpositions.get(&time).map(|value| (i, value)))
        .collect::<Vec<_>>();
    let tunings = part
        .staves
        .iter()
        .enumerate()
        .filter_map(|(i, staff)| staff.tablature.get(&time).map(|tuning| (i, tuning)))
        .collect::<Vec<_>>();
    if divisions.is_none()
        && meter.is_none()
        && keys.is_empty()
        && clefs.is_empty()
        && transpositions.is_empty()
        && tunings.is_empty()
        && multi_rest == 0
    {
        return Ok(());
    }
    xml.start("attributes", &[])?;
    if let Some(value) = divisions {
        xml.value("divisions", value)?;
    }
    let all_keys_equal = keys.len() == part.staves.len()
        && keys
            .windows(2)
            .all(|pair| key_signature(pair[0].1) == key_signature(pair[1].1));
    for (i, key) in keys {
        let (fifths, mode) = key_signature(key).ok_or_else(invalid_events)?;
        xml.numbered(
            "key",
            (part.staves.len() > 1 && !all_keys_equal).then_some(i + 1),
        )?;
        xml.value("fifths", fifths)?;
        xml.value("mode", mode)?;
        xml.end("key")?;
        if all_keys_equal {
            break;
        }
    }
    if let Some(signature) = meter {
        let hidden = !part.staves.is_empty()
            && part
                .staves
                .iter()
                .any(|staff| staff.time_signature_visibility.contains_key(&time))
            && part
                .staves
                .iter()
                .all(|staff| staff.time_signature_visibility.get(&time) != Some(&true));
        let symbol = part
            .staves
            .iter()
            .find_map(|staff| staff.time_signature_symbols.get(&time))
            .map(String::as_str)
            .filter(|&sym| {
                (sym == "common" && signature == &[([4].to_vec(), 4)])
                    || (sym == "cut" && signature == &[([2].to_vec(), 2)])
            });
        let mut attrs = Vec::new();
        if let Some(sym) = symbol {
            attrs.push(("symbol", sym));
        }
        if hidden {
            attrs.push(("print-object", "no"));
        }
        xml.start("time", &attrs)?;
        for (beats, unit) in signature {
            xml.value(
                "beats",
                beats
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join("+"),
            )?;
            xml.value("beat-type", unit)?;
        }
        xml.end("time")?;
    }
    if divisions.is_some() && part.staves.len() > 1 {
        xml.value("staves", part.staves.len())?;
    }
    for (i, (glyph, position, transpose)) in clefs {
        let sign = match glyph.as_str() {
            "clefs.G" | "clefs.G_change" => "G",
            "clefs.F" | "clefs.F_change" => "F",
            "clefs.C" | "clefs.C_change" => "C",
            "clefs.percussion" => "percussion",
            "clefs.tab" | "clefs.tab_change" | "clefs.moderntab" | "clefs.moderntab_change" => {
                "TAB"
            }
            _ => {
                return Err(AppError::unsupported(format!(
                    "MusicXML export does not support clef {glyph}"
                )))
            }
        };
        let line = if let Some(lines) = part.staves[i].drum_lines {
            i32::from(lines.div_ceil(2))
        } else if sign == "TAB" {
            5
        } else {
            3 + i32::from(*position) / 2
        };
        if !(1..=5).contains(&line) || *transpose % 7 != 0 {
            return Err(AppError::unsupported(
                "MusicXML export does not support this clef position",
            ));
        }
        xml.numbered("clef", (part.staves.len() > 1).then_some(i + 1))?;
        xml.value("sign", sign)?;
        if sign != "TAB"
            || part.staves[i]
                .tablature
                .range(..=time)
                .next_back()
                .is_some_and(|(_, tuning)| tuning.len() >= 5)
        {
            xml.value("line", line)?;
        }
        if *transpose != 0 {
            xml.value("clef-octave-change", transpose / 7)?;
        }
        xml.end("clef")?;
    }
    if divisions.is_some() {
        for (i, staff) in part.staves.iter().enumerate() {
            if let Some(lines) = staff.drum_lines.filter(|&lines| lines != 5) {
                xml.numbered("staff-details", (part.staves.len() > 1).then_some(i + 1))?;
                xml.value("staff-lines", lines)?;
                xml.end("staff-details")?;
            }
        }
    }
    for (i, tuning) in tunings {
        write_tuning(xml, tuning, (part.staves.len() > 1).then_some(i + 1))?;
    }
    for (i, (diatonic, chromatic)) in transpositions {
        xml.numbered("transpose", (part.staves.len() > 1).then_some(i + 1))?;
        xml.value("diatonic", diatonic)?;
        xml.value("chromatic", chromatic)?;
        xml.end("transpose")?;
    }
    if multi_rest > 1 {
        xml.start("measure-style", &[])?;
        xml.value("multiple-rest", multi_rest)?;
        xml.end("measure-style")?;
    }
    xml.end("attributes")
}

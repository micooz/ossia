// Adapted from LilyPond convertrules.py. See NOTICE.
use super::{rewrite, Result, Step};
use std::collections::BTreeSet;

fn normal_factor(value: &str) -> bool {
    matches!(
        value.split_whitespace().collect::<Vec<_>>().as_slice(),
        ["(/", "staff-height", "pt", "20)"] | ["(/", "staff-height", "20", "pt)"]
    )
}

pub(super) fn convert(m: &mut Step) -> Result {
    let Step {
        source, warnings, ..
    } = m;
    for (name, define, assign) in [
        (
            "set-global-fonts",
            rx!(r"(?m)^([^\S\n]*)#\(define\s+fonts\s+@global_fonts@\s*\)"),
            rx!(r"(?m)^([^\S\n]*)fonts\s*=\s*#@global_fonts@"),
        ),
        (
            "make-pango-font-tree",
            rx!(r"(?m)^([^\S\n]*)#\(define\s+fonts\s+@pango@\s*\)"),
            rx!(r"(?m)^([^\S\n]*)fonts\s*=\s*#@pango@"),
        ),
    ] {
        if !source.contains(name) {
            continue;
        }
        for pattern in [define, assign] {
            *source = rewrite(source, pattern, |c| {
                let mut params: Vec<(&str, &str)> = Vec::new();
                if name == "set-global-fonts" {
                    for kv in rx!(r"#:(\w+)\s+(@font_value@)").captures_iter(&c[2]) {
                        let kv = kv?;
                        let key = kv.get(1).unwrap().as_str();
                        let val = kv.get(2).unwrap().as_str();
                        if let Some(entry) = params.iter_mut().find(|(k, _)| *k == key) {
                            entry.1 = val;
                        } else {
                            params.push((key, val));
                        }
                    }
                    let get = |key| params.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
                    if get("factor").is_some_and(|v| !normal_factor(v)) {
                        warnings.push(
                            "Check #:factor in set-global-fonts and set the staff size manually."
                                .into(),
                        );
                    }
                    if get("music") != get("brace") {
                        warnings.push(
                            "Check different music and brace fonts in set-global-fonts.".into(),
                        );
                    }
                } else {
                    params.extend([("roman", &c[2]), ("sans", &c[3]), ("typewriter", &c[4])]);
                    if c[5].trim() != "1" && !normal_factor(&c[5]) {
                        warnings
                            .push("Check the staff size factor in make-pango-font-tree.".into());
                    }
                }
                let mut lines = Vec::new();
                for (key, val) in params {
                    if matches!(key, "factor" | "brace") {
                        continue;
                    }
                    let prefix = if val.starts_with('"') { "" } else { "#" };
                    lines.push(format!("{}fonts.{key} = {prefix}{val}", &c[1]));
                }
                Ok(lines.join("\n"))
            })?
            .into_owned()
            .into();
        }
        if source.contains(name) {
            warnings.push(format!("Convert advanced use of {name} manually."));
        }
    }
    Ok(())
}

pub(super) fn gregorian(m: &mut Step) -> Result {
    let mut names = BTreeSet::new();
    let chant = rx!(concat!(
        r"\\(IJ|IIJ|ij|iij|versus|responsum|virga|stropha|inclinatum|auctum|descendens|",
        r"ascendens|pes|flexa|oriscus|quilisma|deminutum|linea|cavum|virgula|divisioMinima|",
        r"divisioMaior|divisioMaxima|finalis|accentus|ictus|semicirculus|circulus|",
        r"augmentum|ligature)@end@"
    ));
    for cap in chant.captures_iter(m.source.as_ref()) {
        names.insert(cap?.get(1).unwrap().as_str());
    }
    if !names.is_empty() {
        m.warnings.push(format!(
            "Check for identifiers now defined by gregorian.ly: {}",
            names.into_iter().collect::<Vec<_>>().join(" ")
        ));
    }
    Ok(())
}

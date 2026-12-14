// Adapted from LilyPond convertrules.py. See NOTICE.
use super::{rewrite, Captures, Result, Step};

pub(super) fn tempo(c: &Captures) -> Result<String> {
    let n = c[1].parse::<u64>()?;
    let d = c[2].parse::<u64>()?;
    if !d.is_power_of_two() {
        return Ok(c[0].to_owned());
    }
    Ok(if d >= 16 && n >= 210 && n.is_multiple_of(7) {
        format!(r"\tempo {}.. = {}", d / 4, n / 7)
    } else if d >= 8 && n >= 90 && n.is_multiple_of(3) {
        format!(r"\tempo {}. = {}", d / 2, n / 3)
    } else {
        format!(r"\tempo {d} = {n}")
    })
}

pub(super) fn tuplet_span(c: &Captures) -> Result<String> {
    let n = c[1].parse::<u64>()?;
    let d = c[2].parse::<u64>()?;
    let span = match n {
        7 if d >= 4 && d.is_power_of_two() => format!("{}..", d / 4),
        3 if d >= 2 && d.is_power_of_two() => format!("{}.", d / 2),
        1 if d.is_power_of_two() => d.to_string(),
        _ => format!("1*{n}/{d}"),
    };
    Ok(format!(r"\tupletSpan {span}"))
}

pub(super) fn length(c: &Captures) -> Result<String> {
    let n = c["numerator"].parse::<u64>()?;
    let d = c["denominator"].parse::<u64>()?;
    let length = match n {
        _ if d == 0 => return Err("zero moment denominator".into()),
        _ if !d.is_power_of_two() => format!("1*{n}/{d}"),
        1 => d.to_string(),
        3 if d >= 2 => format!("{}.", d / 2),
        _ => format!("{d}*{n}"),
    };
    Ok(format!(r"\musicLength {length}"))
}

fn fraction(c: &Captures) -> Result<String> {
    if let Some(value) = c.name("special") {
        return Ok(if value.as_str() == "INF-MOMENT" {
            "#+inf.0"
        } else {
            "0"
        }
        .into());
    }
    let head = c["head"].parse::<u128>()?;
    let dots = c["dots"].len();
    let factor = |key| c.name(key).map_or(Ok(1), |v| v.as_str().parse::<u128>());
    let n = factor("num")?;
    let d = factor("den")?;
    if head == 0 || d == 0 {
        return Err("zero duration denominator".into());
    }
    // Preserve the notated unit when it carries information, e.g. 8*4 -> #4/8.
    if dots == 0 && d == 1 {
        return Ok(if head == 1 {
            n.to_string()
        } else {
            format!("#{n}/{head}")
        });
    }
    let overflow = "duration exceeds supported precision";
    let scale = 1u128.checked_shl(dots.try_into()?).ok_or(overflow)?;
    let n = n.checked_mul(scale + (scale - 1)).ok_or(overflow)?;
    let d = d
        .checked_mul(head)
        .and_then(|v| v.checked_mul(scale))
        .ok_or(overflow)?;
    let (mut a, mut b) = (n, d);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Ok(if a == d {
        (n / d).to_string()
    } else {
        format!("#{}/{}", n / a, d / a)
    })
}

pub(super) fn assignment(m: &mut Step, old: &str, new: &str) -> Result {
    if !m.source.contains(old) {
        return Ok(());
    }
    let re = rx!(
        r"\b(?P<property>[a-zA-Z]+)(?P<eq>\s*=\s*)(?:\\musicLength\s+(?P<head>\d+)(?P<dots>\.*)(?:\*(?P<num>\d+)(?:/(?P<den>\d+))?)?|#(?P<special>INF-MOMENT|ZERO-MOMENT))"
    );
    m.map(re, |c| {
        if &c["property"] != old {
            return Ok(c[0].into());
        }
        Ok(format!("{new}{}{}", &c["eq"], fraction(c)?))
    })
}

fn note(c: &Captures, scheme: bool) -> Result<String> {
    let duration = &c["dur"];
    let dots = &c["dots"];
    let prefix = &c[0][..c.name("quote").unwrap().start() - c.get(0).unwrap().start()];
    let log = match duration {
        "breve" => -1,
        "longa" => -2,
        "maxima" => -4,
        value => value.parse::<u32>()?.ilog2() as i32,
    };
    if scheme {
        Ok(format!("{prefix}(ly:make-duration {log} {})", dots.len()))
    } else {
        let slash = if log < 0 { "\\" } else { "" };
        Ok(format!("{prefix}{{{slash}{duration}{dots}}}"))
    }
}

pub(super) fn markup(m: &mut Step, command: &str) -> Result {
    let (ly, scheme) = match command {
        "note" => (rx!(r"\\note\s*@duration@"), rx!(r"#:note\s+@duration@")),
        "rest" => (rx!(r"\\rest\s*@duration@"), rx!(r"#:rest\s+@duration@")),
        _ => unreachable!(),
    };
    m.map(ly, |c| note(c, false))?;
    m.map(scheme, |c| note(c, true))
}

pub(super) fn tuplet_notes(m: &mut Step) -> Result {
    let pattern = rx!(concat!(
        r"\(tuplet-number::(?:fraction-with-notes|non-default-fraction-with-notes|",
        r"append-note-wrapper)\s@paren20@\)"
    ));
    m.map(pattern, |c| {
        Ok(rewrite(&c[0], rx!("@duration@"), |c| note(c, true))?.into_owned())
    })
}

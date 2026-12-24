// Adapted from LilyPond 2.27.6 convertrules.py. See NOTICE.
use super::{Result, Rule, Step};
use std::borrow::Cow;

pub(super) const RULES: &[Rule] = &[
    ([2, 27, 0], |m| {
        m.sub(rx!(r"\\set\s+stanza\s+=\s*"), r"\stanza ")
    }),
    ([2, 27, 3], |m| {
        m.literal("ly:book?", "ly:book-or-bookpart?");
        Ok(())
    }),
    ([2, 27, 4], |m| {
        m.literal(
            "ly:chord-name::after-line-breaking",
            "item::enforce-musical-break-visibility",
        );
        Ok(())
    }),
    ([2, 27, 5], |m| {
        m.sub(rx!(r#"(ledger-positions-function\s*=\s*#)'([a-zA-Z_][-a-zA-Z_0-9]*|@string@|[-+]?[0-9.]+|\(@paren10@\))"#), "$1(ly:make-no-callback $2)")
    }),
    ([2, 27, 6], upgrade),
];

fn upgrade(m: &mut Step) -> Result {
    if m.source.contains("pure-") {
        let input = m.source.as_ref();
        if let Cow::Owned(s) = super::rewrite(
            input,
            rx!(
                r"\(\s*(ly:arpeggio::pure-height|ly:axis-group-interface::calc-pure-staff-staff-spacing|ly:axis-group-interface::pure-height|ly:balloon-interface::pure-height|ly:beam::pure-rest-collision-callback|ly:flag::pure-calc-y-offset|ly:grob::pure-horizontal-skylines-from-element-stencils|ly:grob::pure-simple-horizontal-skylines-from-extents|ly:grob::pure-simple-vertical-skylines-from-extents|ly:grob::pure-stencil-height|ly:grob::pure-vertical-skylines-from-element-stencils|ly:hairpin::pure-height|ly:hara-kiri-group-spanner::pure-height|ly:rest::pure-height|ly:self-alignment-interface::pure-y-aligned-on-self|ly:side-position-interface::pure-y-aligned-side|ly:slur::pure-height|ly:slur::pure-outside-slur-callback|ly:stem-tremolo::pure-calc-y-offset|ly:stem-tremolo::pure-height|ly:stem::pure-calc-length|ly:stem::pure-calc-stem-begin-position|ly:stem::pure-calc-stem-end-position|ly:stem::pure-height|ly:system::calc-pure-height|staff-ellipsis::pure-height|stem-stub::pure-height|pure-from-neighbor-interface::pure-height|pure-chain-offset-callback|volta-bracket-interface::pure-height|trill-pitch-group::pure-height)(?=[\s)])"
            ),
            |c| {
                let end = c.get(0).unwrap().start();
                let before = &input[..end];
                let start = before.char_indices().rev().nth(39).map_or(0, |(i, _)| i);
                if rx!(r"\(define[-a-z*]*\s+$").is_match(&before[start..])? {
                    Ok(c[0].into())
                } else {
                    Ok(format!("(ly:pure-apply {}", &c[1]))
                }
            },
        )? {
            m.source = Cow::Owned(s);
        }
    }
    if m.source.contains("breakAlignInsert") {
        // Merge adjacent triples only when every argument is a plain symbol.
        // Explicit visibility arguments and standalone commands stay separate.
        let run = rx!(
            r"(?<!\\)((?:\\(?:temporary|once)\s+)?)\\breakAlignInsert\s+(?!#)([\w-]+)\s+([\w-]+)\s+([\w-]+)(?![\w,-])((?:\s+(?:\\temporary\s+)?\\breakAlignInsert\s+(?!#)[\w-]+\s+[\w-]+\s+[\w-]+(?![\w,-]))+)"
        );
        m.map(run, |c| {
            if c[1].contains("once") {
                return Ok(c[0].into());
            }
            let mut args = [vec![&c[2]], vec![&c[3]], vec![&c[4]]];
            for triple in
                rx!(r"\\breakAlignInsert\s+([\w-]+)\s+([\w-]+)\s+([\w-]+)").captures_iter(&c[5])
            {
                let triple = triple?;
                for (i, items) in args.iter_mut().enumerate() {
                    items.push(triple.get(i + 1).unwrap().as_str());
                }
            }
            if args[1].iter().all(|s| s == &args[1][0]) {
                args[1].truncate(1);
            }
            Ok(format!(
                r"{}\breakAlignInsert {} {} {}",
                &c[1],
                args[0].join(","),
                args[1].join(","),
                args[2].join(",")
            ))
        })?;
        let ly = rx!(r"(?<!\\)((?:\\temporary\s+)?)(\\breakAlignInsert)\b");
        let scm = rx!(r"(?<!\(temporary )(\(breakAlignInsert@paren15@\))");
        if ly
            .find_iter(m.source.as_ref())
            .chain(scm.find_iter(m.source.as_ref()))
            .take(2)
            .collect::<std::result::Result<Vec<_>, _>>()?
            .len()
            > 1
        {
            m.map(ly, |c| {
                Ok(if c[1].is_empty() {
                    format!(r"\temporary {}", &c[2])
                } else {
                    c[0].into()
                })
            })?;
            m.sub(scm, "(temporary $1)")?;
        }
    }
    m.sub(rx!(r#"\(ly:make-no-callback\s+([a-zA-Z_][-a-zA-Z_0-9]*|@string@|[-+]?[0-9.]+|\(@paren10@\))\)"#),"$1")
}

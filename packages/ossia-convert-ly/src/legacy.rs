// Adapted from LilyPond convertrules.py. See NOTICE.
use super::{rewrite, Captures, Result, Step};
use std::collections::HashSet;

fn strip_export(s: &str) -> Result<String> {
    Ok(rx!(r"\(ly:export\s+(@paren25@)\)")
        .try_replacen(s, 0, "$1")?
        .into_owned())
}

pub(super) fn exports(m: &mut Step) -> Result {
    m.map(rx!(r"(?s)(#@?\{)(.*?)(#@?\})"), |c| {
        let body = c[2].replace("#$", "#");
        let body = rx!(r"#`?\(@paren25@\)")
            .try_replacen(&body, 0, |cap: &Captures| cap[0].replace('$', ""))?;
        Ok(format!("{}{}{}", &c[1], body, &c[3]))
    })?;
    // User-defined exporters are local to this input.
    let mut names: HashSet<String> = [
        "set-time-signature",
        "empty-music",
        "add-grace-property",
        "remove-grace-property",
        "set-accidental-style",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for cap in rx!(r"#\(define(?:-public)?\s+\(([-a-zA-Z]+)\b[^()]*?\)(@paren25@)\)")
        .captures_iter(m.source.as_ref())
    {
        let c = cap?;
        if rx!(r"ly:export\s+").is_match(&c[2])? {
            names.insert(c[1].into());
        }
    }
    m.map(
        rx!(r"(\(define(?:-public)?\s+\(([-a-zA-Z]+)\b[^()]*\))(@paren25@)\)"),
        |c| {
            if names.contains(&c[2]) {
                Ok(format!("{}{})", &c[1], strip_export(&c[3])?))
            } else {
                Ok(c[0].into())
            }
        },
    )?;
    m.map(rx!(r"#\(([-a-zA-Z]+)"), |c| {
        if names.contains(&c[1]) {
            Ok(format!("$({}", &c[1]))
        } else {
            Ok(c[0].into())
        }
    })?;
    m.sub(rx!(r"#\(markup\*(?=\s)"), "$$(markup")?;
    m.map(rx!(r"#\(@paren25@\)"), |c| {
        if rx!(r"ly:export\s+").is_match(&c[0])? {
            Ok("$".to_string() + &strip_export(&c[0][1..])?)
        } else {
            Ok(c[0].into())
        }
    })?;
    if rx!(r"\(ly:export\s+").is_match(m.source.as_ref())? {
        m.warn("Review the remaining ly:export calls manually.");
    }
    Ok(())
}

pub(super) fn default_footnote(m: &mut Step) -> Result {
    if !m.source.contains(r"\footnote") {
        return Ok(());
    }
    m.map(
        rx!(r"(@full_markup@)|(\\footnote(?:\s*@markup@)?@arg@(?:@arg@)?\s+@markup@)"),
        |c| {
            if c.get(1).is_some() {
                Ok(c[0].into())
            } else {
                Ok(format!(r"{} \default", &c[2]))
            }
        },
    )
}

pub(super) fn footnotes(m: &mut Step) -> Result {
    if !m.source.contains(r"\footnote") {
        return Ok(());
    }
    m.map(
        rx!(
            r"(@full_markup@)|(\\footnote(?:\s*@markup@)?@arg@)(@arg@)?(\s+@markup@)(\s+\\default)?"
        ),
        |c| {
            if c.get(1).is_some() {
                return Ok(c[0].into());
            }
            let mut result = format!("{}{}", &c[2], &c[4]);
            if let Some(arg) = c.get(3) {
                let grob = rewrite(arg.as_str(), rx!(r"(\s*)(@symbol@)"), |sym| {
                    let name = dotted(&sym[2])?;
                    let prefix = match name.as_str() {
                        "TimeSignature" | "KeySignature" | "BarLine" | "Clef" | "StaffSymbol"
                        | "OttavaBracket" | "LedgerLineSpanner" => "Staff.",
                        _ => "",
                    };
                    Ok(format!("{}{prefix}{name}", &sym[1]))
                })?;
                result.push_str(&grob);
                if c.get(5).is_none() {
                    result.insert_str(0, r"\single");
                }
            }
            Ok(result)
        },
    )
}

fn dotted(value: &str) -> Result<String> {
    let words = rx!("@word@")
        .find_iter(value)
        .map(|x| x.map(|s| s.as_str()))
        .collect::<fancy_regex::Result<Vec<_>>>()?;
    Ok(words.join("."))
}
pub(super) fn path(c: &Captures) -> Result<String> {
    Ok(format!("{}{}", &c[1], dotted(&c[2])?))
}

pub(super) fn accepts(c: &Captures) -> Result<String> {
    if rx!(r"^\s*\\[A-Z]|\\defaultchild[^-_a-zA-Z]").is_match(&c[1])? {
        return Ok(c[0].into());
    }
    Ok(
        rx!(r#"(\r?\n[ \t]*|[ \t]+)\\accepts(\s+(?:#?".*?"|[-_a-zA-Z]+))"#)
            .try_replacen(&c[0], 1, r"$0$1\defaultchild$2")?
            .into_owned(),
    )
}

pub(super) fn relative(m: &mut Step) -> Result {
    if rx!(r"[#$]\(ly:set-option\s+'old-relative").is_match(m.source.as_ref())? {
        return Err("Manual conversion required for #(ly:set-option 'old-relative)".into());
    }
    let lang = rx!(r#"\\language\s(?!\s*#?"(?:nederlands|deutsch|english|norsk|suomi|svenska))""#)
        .find(m.source.as_ref())?;
    let root = if let Some(lang) = lang {
        let ambiguous = rx!(
            r#"\\language\s(?!\s*#?"(?:catalan|espanol|español|italiano|français|portugues|vlaams))""#
        );
        if rx!(r"(?m)^[^%\n]*\{").is_match(&m.source[..lang.start()])?
            || ambiguous.is_match(m.source.as_ref())?
        {
            "$(ly:make-pitch 0 0)"
        } else {
            "do'"
        }
    } else {
        "c'"
    };
    m.map(rx!(r"(\\relative)(\s+(?:\{|[\\<]))"), |c| {
        Ok(format!("{} {root}{}", &c[1], &c[2]))
    })
}

pub(super) fn vspace(c: &Captures) -> Result<String> {
    Ok(rx!(r"(\\\\?)vspace(\s)")
        .try_replacen(&c[0], 0, r"${1}combine ${1}null ${1}vspace$2")?
        .into_owned())
}

fn symbol(name: &str) -> String {
    let text = match name {
        "pipeSymbol" => "|",
        "bracketOpenSymbol" => "[",
        "bracketCloseSymbol" => "]",
        "tildeSymbol" => "~",
        "parenthesisOpenSymbol" => "(",
        "parenthesisCloseSymbol" => ")",
        "escapedExclamationSymbol" => r"\\!",
        "escapedParenthesisOpenSymbol" => r"\\(",
        "escapedParenthesisCloseSymbol" => r"\\)",
        "escapedBiggerSymbol" => r"\\>",
        "escapedSmallerSymbol" => r"\\<",
        _ => return name.into(),
    };
    format!("\"{text}\"")
}

pub(super) fn symbols(m: &mut Step) -> Result {
    m.sub(rx!(r"(=\s*[0-9]+\s*)~(\s*[0-9]+\s)"), "$1-$2")?;
    m.map(rx!(r"([-^_])\||@string@|[-^_][-^_]"), |c| {
        Ok(if c.get(1).is_some() {
            format!("{}!", &c[1])
        } else {
            c[0].into()
        })
    })?;
    m.sub(rx!(r"\bdashBar\b"), "dashBang")?;
    if !m.source.contains("Symbol") {
        return Ok(());
    }
    m.map(rx!(r"\b[a-zA-Z]+Symbol\b|@string@"), |c| {
        if !c[0].starts_with('"') {
            return Ok(symbol(&c[0]));
        }
        let text = rewrite(&c[0], rx!(r"\b[a-zA-Z]+Symbol\b"), |name| {
            Ok(symbol(&name[0]).replace('\\', r"\\").replace('"', r#"\""#))
        })?;
        Ok(text.into_owned())
    })
}

pub(super) fn beats(m: &mut Step) -> Result {
    m.map(
        rx!(r"(beatStructure\s*=\s*|\\time\s*)#'\(([0-9]+(?:\s+[0-9]+)+)\)"),
        |c| {
            Ok(format!(
                "{}{}",
                &c[1],
                c[2].split_whitespace().collect::<Vec<_>>().join(",")
            ))
        },
    )?;
    m.map(
        rx!(r"#'\(([0-9]+(?:\s+[0-9]+)+)\)(\s+%\s*beatStructure)"),
        |c| {
            let beats = c[1].split_whitespace().collect::<Vec<_>>().join(",");
            Ok(format!(
                "{beats:width$}{}",
                &c[2],
                width = 4 + c[1].chars().count()
            ))
        },
    )
}

pub(super) fn modifications(m: &mut Step) -> Result {
    let mut names = HashSet::from([
        "RemoveEmptyStaves".to_string(),
        "RemoveAllEmptyStaves".to_string(),
    ]);
    for cap in rx!(r"\n(@word@)\s*=\s*\\with(?:\s|\\|\{)").captures_iter(m.source.as_ref()) {
        names.insert(cap?[1].into());
    }
    // Look ahead so a nested \new or \context can start the next match.
    let context = rx!(
        r#"(\\(?:drums|figures|chords|lyrics|addlyrics|(?:new|context)\s*(?:#?"[^"]*"|\b@word@\b)(?:\s*=\s*(?:#?"[^"]*"|\b@word@\b))?)\s*)(?=\\(@word@))"#
    );
    m.map(context, |c| {
        if names.contains(&c[2]) {
            Ok(format!(r"{}\with ", &c[1]))
        } else {
            Ok(c[0].into())
        }
    })
}

pub(super) fn german(m: &mut Step) -> Result {
    let mut german = false;
    for cap in rx!(r#"\\language\s*#?"([a-zçñ]+)""#).captures_iter(m.source.as_ref()) {
        if &cap?[1] != "deutsch" {
            return Ok(());
        }
        german = true;
    }
    if german {
        m.sub(rx!(r"\bbeh\b"), "heh")?;
    }
    Ok(())
}

fn parameters(s: &str) -> Result<String> {
    let defs = rx!(r#"\(define-(?:music|event|scheme|void)-function(?=\s|["(])@paren20@\)"#);
    Ok(rewrite(s, defs, |c| {
        let Some(args) = rx!(r"(?s)(\([-a-z]+\s*\(+)parser\s+([-a-z]+)\s*(.*)$").captures(&c[0])?
        else {
            return Ok(c[0].into());
        };
        let body = parameters(&args[3])?;
        let body = rewrite(
            &body,
            rx!(r#"(?<=\s|["\\()])[-a-z]+(?=\s|["\\()])"#),
            |id| {
                Ok(if &id[0] == "parser" {
                    "(*parser*)"
                } else if id[0] == args[2] {
                    "(*location*)"
                } else {
                    &id[0]
                }
                .into())
            },
        )?;
        Ok(format!(
            "{}{}{}",
            &c[0][..args.get(0).unwrap().start()],
            &args[1],
            body
        ))
    })?
    .into_owned())
}

fn remove_parser(s: &str) -> Result<String> {
    let calls = rx!(concat!(
        r"(\((?:ly:parser-lexer|ly:parser-clone|ly:parser-output-name|ly:parser-error|",
        r"ly:parser-define!|ly:parser-lookup|ly:parser-has-error\?|ly:parser-clear-error|",
        r"ly:parser-set-note-names|ly:parser-include-string|note-names-language|",
        r"display-lily-music|music->lily-string|note-name->lily-string|value->lily-string|",
        r"check-grob-path|event-chord-wrap!|collect-bookpart-for-book|",
        r"collect-scores-for-book|collect-music-aux|collect-book-music-for-book|",
        r"scorify-music|collect-music-for-book|toplevel-book-handler|",
        r"default-toplevel-book-handler|print-book-with-defaults|toplevel-music-handler|",
        r"toplevel-score-handler|toplevel-text-handler|toplevel-bookpart-handler|",
        r"book-music-handler|context-mod-music-handler|bookpart-music-handler|",
        r"output-def-music-handler|print-book-with-defaults-as-systems|add-score|add-text|",
        r"add-music|make-part-combine-music|make-directed-part-combine-music|add-quotable|",
        r"paper-variable|make-autochange-music|context-mod-from-music|",
        r"context-defs-from-music",
        r")(?=\s|[()]))(@paren20@)(?:\s+parser(?=\s|[()])|\s*\(\*parser\*\))"
    ));
    Ok(rewrite(s, calls, |c| {
        Ok(format!("{}{}", &c[1], remove_parser(&c[2])?))
    })?
    .into_owned())
}

pub(super) fn parser_arguments(m: &mut Step) -> Result {
    if !m.source.contains("parser") {
        return Ok(());
    }
    m.source = remove_parser(&parameters(m.source.as_ref())?)?.into();
    Ok(())
}

// Shared fragments in LilyPond's historical input grammar. The order matters:
// a markup contains arguments, which in turn may contain embedded expressions.
use fancy_regex::Regex;

const FRAGMENTS: &[(&str, &str)] = &[
    (
        "@duration@",
        r##"(?P<quote>#?")(?P<dur>1|2|4|8|16|32|64|128|256|breve|longa|maxima)\s*(?P<dots>[.]*)""##,
    ),
    (
        "@global_fonts@",
        r"\(set-global-fonts\s+((?:#:\w+\s+@font_value@\s*)*)\)",
    ),
    (
        "@pango@",
        r"\(make-pango-font-tree\s+(@font_value@)\s+(@font_value@)\s+(@font_value@)\s+(@font_value@)\s*\)",
    ),
    ("@font_value@", r#"(?:\(@paren10@\)|"[^"]+"|[\w/-]+)"#),
    ("@markup@", r"(?:@string@|@full_markup@)"),
    (
        "@full_markup@",
        r"\\markup\s*(?:@?\{@brace20@\}|@string@|(?:\\[a-z_A-Z][a-z_A-Z-]*(?:@arg@)*?\s*)*(?:@string@|@?\{@brace20@\}))",
    ),
    (
        "@arg@",
        r"\s+(?:[$#]['`]?\s*(?:[a-zA-Z][^ \t\n()\\]*|@string@|#?\(@paren20@\)|-?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)|#(?:[tf]|\\.|@?\{@brace10@#@?\}))|@string@|\\[a-z_A-Z]+|[0-9]+(?:/[0-9]+)?|-[0-9]+)",
    ),
    ("@string@", r#""(?:[^"\\]|\\.)*""#),
    ("@path@", r"@symbol@(?:\s+@symbol@)*"),
    ("@grob@", r"@word@(?:\s*\.\s*@word@)?"),
    ("@symbol@", r"#'(?:@word@|\(\s*@word@(?:\s+@word@)*\s*\))"),
    (
        "@id_path@",
        r"(?:[a-zA-Z\x80-\xFF](?:[-_]?[a-zA-Z\x80-\xFF])*(?:\s*\.\s*))*",
    ),
    ("@word@", r"[a-zA-Z\x80-\xFF]+(?:[-_][a-zA-Z\x80-\xFF]+)*"),
    (
        "@before_id@",
        r"(?:^|(?<!\\)(?:\\\\)+|(?<=[^-_\\a-zA-Z])|(?<=[^a-zA-Z][-_]))",
    ),
    ("@after_id@", r"(?![a-zA-Z]|[-_][a-zA-Z])"),
    ("@end@", r"(?=\d|[^\w\-]|[\-_][\W\d])"),
    (
        "@bar@",
        r"(\\bar|whichBar|defaultBarType|segnoType|doubleRepeatType|startRepeatType|endRepeatType|doubleRepeatSegnoType|startRepeatSegnoType|endRepeatSegnoType|BarLine\s*[#]'glyph|BarLine\s*[#]'glyph-name|SpanBar\s*[#]'glyph-name)(\s*[=]?\s*[#]?)",
    ),
];

pub(super) fn compile(template: &str) -> Regex {
    let mut pattern = template.to_string();
    for (key, fragment) in FRAGMENTS {
        if pattern.contains(key) {
            pattern = pattern.replace(key, fragment);
        }
    }
    // Keep the same finite nesting depths as convert-ly. All templates are
    // static, and no source text is ever compiled into a regular expression.
    for (name, left, right) in [("paren", '(', ')'), ("brace", '{', '}')] {
        for depth in [5, 10, 15, 20, 25] {
            let key = format!("@{name}{depth}@");
            if !pattern.contains(&key) {
                continue;
            }
            let atom = format!("[^{left}{right}]*?");
            let nested = format!(r"{atom}(?:\{left}").repeat(depth)
                + &atom
                + &format!(r"\{right}{atom})*?").repeat(depth);
            pattern = pattern.replace(&key, &nested);
        }
    }
    Regex::new(&pattern).unwrap_or_else(|e| panic!("invalid migration pattern {template}: {e}"))
}

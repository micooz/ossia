//! music21's `common.formats`: the formats music21 reads and writes, by
//! name and by file extension, as its converters register them.

/// The formats `show` takes: music21's `VALID_SHOW_FORMATS`.
pub const VALID_SHOW_FORMATS: [&str; 17] = [
    "musicxml",
    "lilypond",
    "text",
    "textline",
    "midi",
    "png",
    "pdf",
    "svg",
    "lily.pdf",
    "lily.png",
    "lily.svg",
    "braille",
    "ipython",
    "ipython.png",
    "ipython.midi",
    "musicxml.png",
    "musicxml.pdf",
];

/// The formats `write` takes: music21's `VALID_WRITE_FORMATS`, which are
/// the show formats and RomanText.
pub const VALID_WRITE_FORMATS: [&str; 18] = [
    "musicxml",
    "lilypond",
    "text",
    "textline",
    "midi",
    "png",
    "pdf",
    "svg",
    "lily.pdf",
    "lily.png",
    "lily.svg",
    "braille",
    "ipython",
    "ipython.png",
    "ipython.midi",
    "musicxml.png",
    "musicxml.pdf",
    "rntxt",
];

/// The answers the `autoDownload` setting takes: music21's
/// `VALID_AUTO_DOWNLOAD`.
pub const VALID_AUTO_DOWNLOAD: [&str; 3] = ["ask", "deny", "allow"];

/// What one of music21's converters registers itself for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubConverter {
    /// The class's name in `music21.converter.subConverters`.
    pub class_name: &'static str,
    /// Its format names, the first being the format's own.
    pub formats: &'static [&'static str],
    /// The extensions it reads, without their dots.
    pub input_extensions: &'static [&'static str],
    /// The extensions it writes, without their dots.
    pub output_extensions: &'static [&'static str],
}

const fn converter(
    class_name: &'static str,
    formats: &'static [&'static str],
    input_extensions: &'static [&'static str],
    output_extensions: &'static [&'static str],
) -> SubConverter {
    SubConverter {
        class_name,
        formats,
        input_extensions,
        output_extensions,
    }
}

/// music21's converters, in the order its `Converter.subConvertersList`
/// gives them where none has been registered: by class name, with the
/// plain `SubConverter` last.
pub const SUB_CONVERTERS: [SubConverter; 20] = [
    converter("ConverterABC", &["abc"], &["abc"], &[]),
    converter("ConverterBraille", &["braille"], &[], &["txt"]),
    converter("ConverterCapella", &["capella"], &["capx"], &[]),
    converter(
        "ConverterClercqTemperley",
        &["cttxt", "har", "clercqTemperley"],
        &["cttxt", "har", "clercqTemperley"],
        &[],
    ),
    converter("ConverterHumdrum", &["humdrum"], &["krn"], &[]),
    converter("ConverterIPython", &["ipython", "jupyter"], &[], &[]),
    converter(
        "ConverterLilypond",
        &["lilypond", "lily"],
        &[],
        &["ly", "png", "pdf", "svg"],
    ),
    converter("ConverterMEI", &["mei"], &["mei"], &[]),
    converter("ConverterMidi", &["midi"], &["mid", "midi"], &["mid"]),
    converter(
        "ConverterMuseData",
        &["musedata"],
        &["md", "musedata", "zip"],
        &[],
    ),
    converter(
        "ConverterMusicXML",
        &["musicxml", "xml"],
        &["xml", "mxl", "musicxml"],
        &["musicxml", "xml", "mxl"],
    ),
    converter("ConverterNoteworthy", &["noteworthytext"], &["nwctxt"], &[]),
    converter("ConverterNoteworthyBinary", &["noteworthy"], &["nwc"], &[]),
    converter(
        "ConverterRomanText",
        &["romantext", "rntext"],
        &["rntxt", "rntext", "romantext", "rtxt"],
        &["rntxt"],
    ),
    converter("ConverterScala", &["scala"], &["scl"], &["scl"]),
    converter("ConverterText", &["text", "txt", "t"], &[], &["txt"]),
    converter("ConverterTextLine", &["textline"], &[], &["txt"]),
    converter(
        "ConverterTinyNotation",
        &["tinynotation"],
        &["tntxt", "tinynotation"],
        &[],
    ),
    converter(
        "ConverterVolpiano",
        &["volpiano"],
        &["volpiano", "vp"],
        &["txt", "vp"],
    ),
    converter("SubConverter", &[], &[], &[]),
];

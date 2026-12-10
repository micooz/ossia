//! music21's `common.stringTools`: names recased and split, text compared
//! and cleaned, and brackets matched.

/// The characters of a string that are among `numbers`, and the rest,
/// each in order: music21's `getNumFromStr`, whose `numbers` are the ten
/// digits.
///
/// ```
/// use music21::common::stringtools::get_num_from_str;
///
/// let (numbers, rest) = get_num_from_str("23a954Hello", "0123456789");
/// assert_eq!((numbers.as_str(), rest.as_str()), ("23954", "aHello"));
/// ```
pub fn get_num_from_str(usr_str: &str, numbers: &str) -> (String, String) {
    let mut found = String::new();
    let mut remain = String::new();
    for ch in usr_str.chars() {
        if numbers.contains(ch) {
            found.push(ch);
        } else {
            remain.push(ch);
        }
    }
    (found, remain)
}

/// music21's `common.camelCaseToHyphen`: a camel-cased name as words joined
/// by `replacement`, lower case. A capital that starts a run of lower-case
/// letters is set apart first, then any capital following a lower-case
/// letter or a digit, which is the pair of substitutions music21 makes.
///
/// ```
/// use music21::common::stringtools::camel_case_to_hyphen;
///
/// assert_eq!(camel_case_to_hyphen("MovementName", '-'), "movement-name");
/// assert_eq!(camel_case_to_hyphen("fileName", '_'), "file_name");
/// ```
pub fn camel_case_to_hyphen(text: &str, replacement: char) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut first = String::new();
    let mut index = 0;
    while index < characters.len() {
        // The pattern's `.` is any character but a line break.
        let starts_word = characters[index] != '\n'
            && characters
                .get(index + 1)
                .is_some_and(char::is_ascii_uppercase)
            && characters
                .get(index + 2)
                .is_some_and(char::is_ascii_lowercase);
        if starts_word {
            first.push(characters[index]);
            first.push(replacement);
            first.push(characters[index + 1]);
            index += 2;
            while let Some(letter) = characters
                .get(index)
                .filter(|letter| letter.is_ascii_lowercase())
            {
                first.push(*letter);
                index += 1;
            }
        } else {
            first.push(characters[index]);
            index += 1;
        }
    }
    let characters: Vec<char> = first.chars().collect();
    let mut second = String::new();
    let mut index = 0;
    while index < characters.len() {
        let joins = (characters[index].is_ascii_lowercase() || characters[index].is_ascii_digit())
            && characters
                .get(index + 1)
                .is_some_and(char::is_ascii_uppercase);
        second.push(characters[index]);
        if joins {
            second.push(replacement);
            second.push(characters[index + 1]);
            index += 2;
        } else {
            index += 1;
        }
    }
    second.to_lowercase()
}

/// A bracketed stretch of text that [`parentheses_match`] found: music21's
/// `ParenthesesMatch`. Positions count characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParenthesesMatch {
    /// Where the text inside starts, after the opening bracket.
    pub start: usize,
    /// Where the closing bracket starts.
    pub end: usize,
    /// The text between the brackets.
    pub text: String,
    /// The matches inside this one, in order.
    pub nested: Vec<ParenthesesMatch>,
}

/// A text as Python's `repr` writes it, in single quotes unless it holds
/// one.
pub(crate) fn python_str_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

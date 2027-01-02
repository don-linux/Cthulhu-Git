//! Names from a repository as the window shows them. Whoever made the
//! repository chose them, and can make one look like another.

use std::borrow::Cow;
use std::fmt::Write as _;

use cthulhu_git::git::Person;

/// `name` with what cannot be seen written out as `<U+200B>`: invisible
/// characters, those that change the direction of text, and a letter of
/// another alphabet that passes for a Latin one inside a Latin word.
///
/// Only for showing: git and the clipboard take the name itself.
pub(super) fn shown(name: &str) -> Cow<'_, str> {
    if name.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
        return Cow::Borrowed(name);
    }
    let chars: Vec<char> = name.chars().collect();
    let mut marked: Vec<bool> = (0..chars.len()).map(|at| is_hidden(&chars, at)).collect();
    mark_intruders(&chars, &mut marked);
    if !marked.contains(&true) {
        return Cow::Borrowed(name);
    }
    let mut out = String::with_capacity(name.len() + 16);
    for (ch, marked) in chars.into_iter().zip(marked) {
        if marked {
            let _ = write!(out, "<U+{:04X}>", u32::from(ch));
        } else {
            out.push(ch);
        }
    }
    Cow::Owned(out)
}

/// Whether the character at `at` draws nothing, or changes how the others
/// are drawn, where no writing needs it.
fn is_hidden(chars: &[char], at: usize) -> bool {
    let ch = chars[at];
    let before = at.checked_sub(1).map(|before| chars[before]);
    let after = chars.get(at + 1).copied();
    let beside = |kind: fn(char) -> bool| before.is_some_and(kind) || after.is_some_and(kind);
    match ch {
        // Persian and the scripts of India join and part letters with these,
        // and emoji are put together with the second.
        '\u{200C}' | '\u{200D}' => !(before.is_some_and(joins) && after.is_some_and(joins)),
        // Thai and its neighbors part words with it.
        '\u{200B}' => !(before.is_some_and(unspaced) && after.is_some_and(unspaced)),
        '\u{061C}' | '\u{200E}' | '\u{200F}' => !beside(right_to_left),
        '\u{FE0E}' | '\u{FE0F}' => {
            let keycap =
                before.is_some_and(|ch| "#*0123456789".contains(ch)) && after == Some('\u{20E3}');
            !(keycap || before.is_some_and(|ch| !ch.is_ascii() && !is_selector(ch)))
        }
        '\u{FE00}'..='\u{FE0D}' | '\u{E0100}'..='\u{E01EF}' => {
            !before.is_some_and(|ch| ch >= '\u{2E80}' && !is_selector(ch))
        }
        '\u{180B}'..='\u{180D}' | '\u{180F}' => {
            !before.is_some_and(|ch| ('\u{1820}'..='\u{18AF}').contains(&ch))
        }
        // The flags of England, Scotland and Wales.
        '\u{E0020}'..='\u{E007F}' => {
            let start = chars[..at]
                .iter()
                .rposition(|ch| !('\u{E0020}'..='\u{E007E}').contains(ch));
            start.is_none_or(|start| chars[start] != '\u{1F3F4}' || at - start > 7)
        }
        _ => {
            ch.is_control()
                || matches!(
                    ch,
                    '\u{00AD}'
                        | '\u{034F}'
                        | '\u{115F}'
                        | '\u{1160}'
                        | '\u{17B4}'
                        | '\u{17B5}'
                        | '\u{180E}'
                        | '\u{2028}'..='\u{202E}'
                        | '\u{2060}'..='\u{206F}'
                        | '\u{2800}'
                        | '\u{3164}'
                        | '\u{FEFF}'
                        | '\u{FFA0}'
                        | '\u{FFF0}'..='\u{FFFB}'
                        | '\u{1BCA0}'..='\u{1BCA3}'
                        | '\u{1D173}'..='\u{1D17A}'
                        | '\u{E0000}'..='\u{E0FFF}'
                )
        }
    }
}

fn is_selector(ch: char) -> bool {
    matches!(ch, '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}')
}

fn right_to_left(ch: char) -> bool {
    matches!(ch, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFE}')
}

fn unspaced(ch: char) -> bool {
    matches!(ch, '\u{0E00}'..='\u{109F}' | '\u{1780}'..='\u{17FF}')
}

fn joins(ch: char) -> bool {
    matches!(
        ch,
        '\u{0600}'..='\u{1CFF}'
            | '\u{2190}'..='\u{2BFF}'
            | '\u{A800}'..='\u{ABFF}'
            | '\u{FE0F}'
            | '\u{10000}'..='\u{1FFFF}'
    ) && !matches!(ch, '\u{2800}' | '\u{115F}' | '\u{1160}')
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alphabet {
    Latin,
    Greek,
    Cyrillic,
}

fn alphabet(ch: char) -> Option<Alphabet> {
    if !ch.is_alphabetic() {
        return None;
    }
    match ch {
        'a'..='z' | 'A'..='Z' | '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}' => {
            Some(Alphabet::Latin)
        }
        '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}' => Some(Alphabet::Greek),
        '\u{0400}'..='\u{052F}' => Some(Alphabet::Cyrillic),
        _ => None,
    }
}

/// Marks, in each word that mixes Latin with Greek or Cyrillic, the letters
/// that pass for Latin ones. `μs` and `Δt` mix them too, with letters of
/// their own look.
fn mark_intruders(chars: &[char], marked: &mut [bool]) {
    let mut start = 0;
    while start < chars.len() {
        let length = chars[start..]
            .iter()
            .take_while(|ch| ch.is_alphabetic() || matches!(ch, '\u{0300}'..='\u{036F}'))
            .count();
        let word = start..start + length;
        if chars[word.clone()]
            .iter()
            .any(|ch| alphabet(*ch) == Some(Alphabet::Latin))
        {
            for at in word {
                marked[at] |= lookalike(chars[at]).is_some();
            }
        }
        start += length.max(1);
    }
}

/// The Latin letter that a Greek or Cyrillic one is taken for.
fn lookalike(ch: char) -> Option<char> {
    const PAIRS: [(char, char); 52] = [
        ('а', 'a'),
        ('с', 'c'),
        ('ԁ', 'd'),
        ('е', 'e'),
        ('һ', 'h'),
        ('і', 'i'),
        ('ј', 'j'),
        ('ӏ', 'l'),
        ('о', 'o'),
        ('р', 'p'),
        ('ԛ', 'q'),
        ('ѕ', 's'),
        ('ԝ', 'w'),
        ('х', 'x'),
        ('у', 'y'),
        ('ү', 'y'),
        ('А', 'A'),
        ('В', 'B'),
        ('С', 'C'),
        ('Е', 'E'),
        ('Н', 'H'),
        ('І', 'I'),
        ('Ј', 'J'),
        ('К', 'K'),
        ('М', 'M'),
        ('О', 'O'),
        ('Р', 'P'),
        ('Ѕ', 'S'),
        ('Т', 'T'),
        ('Х', 'X'),
        ('У', 'Y'),
        ('Ӏ', 'I'),
        ('Ԛ', 'Q'),
        ('Ԝ', 'W'),
        ('Ү', 'Y'),
        ('α', 'a'),
        ('ο', 'o'),
        ('ρ', 'p'),
        ('ν', 'v'),
        ('Α', 'A'),
        ('Β', 'B'),
        ('Ε', 'E'),
        ('Ζ', 'Z'),
        ('Η', 'H'),
        ('Ι', 'I'),
        ('Κ', 'K'),
        ('Μ', 'M'),
        ('Ν', 'N'),
        ('Ο', 'O'),
        ('Ρ', 'P'),
        ('Τ', 'T'),
        ('Χ', 'X'),
    ];
    if ch.is_ascii() {
        return None;
    }
    PAIRS
        .iter()
        .find(|(other, _)| *other == ch)
        .map(|(_, latin)| *latin)
}

/// What `name` looks like at a glance.
fn skeleton(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    (0..chars.len())
        .filter(|at| !is_hidden(&chars, *at))
        .map(|at| {
            let ch = chars[at];
            match ch {
                _ if ch.is_whitespace() => ' ',
                // Fullwidth forms.
                '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(ch) - 0xFEE0).unwrap_or(ch),
                _ => lookalike(ch).unwrap_or(ch),
            }
        })
        .collect()
}

/// What to say before the branch `name` is deleted, when its name can be
/// taken for that of another of `others`.
pub(super) fn warning<'a>(name: &str, others: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let looks = skeleton(name);
    // The branch that is imitated needs no warning.
    let twin = (looks != name)
        .then(|| others.into_iter().find(|other| skeleton(other) == looks))
        .flatten();
    if let Some(twin) = twin {
        return Some(format!(
            "Careful: this is not {}, although the names look alike.",
            shown(twin)
        ));
    }
    matches!(shown(name), Cow::Owned(_))
        .then(|| "This name has hidden or look-alike characters, shown as <U+…>.".to_owned())
}

/// The name of `person` where there is no room for the address beside it.
/// A name that holds some other address gets the real one after it.
pub(super) fn person_alone(person: &Person) -> Cow<'_, str> {
    if person.name.trim().is_empty() {
        return shown(&person.email);
    }
    let name = shown(&person.name);
    if person.email.is_empty() || !holds_other_address(&person.name, &person.email) {
        return name;
    }
    Cow::Owned(format!("{name} <{}>", shown(&person.email)))
}

fn holds_other_address(name: &str, email: &str) -> bool {
    if !name.contains(['@', '＠']) {
        return false;
    }
    name.replace('＠', "@")
        .split(|ch: char| ch.is_whitespace() || "()[]{}<>,;:\"'".contains(ch))
        .filter_map(|word| {
            let (local, domain) = word.split_once('@')?;
            (!local.is_empty() && domain.contains('.')).then_some(word)
        })
        .any(|address| !address.trim_end_matches('.').eq_ignore_ascii_case(email))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_hides_in_a_name_is_written_out() {
        const CASES: [(&str, &str); 24] = [
            ("feature/login", "feature/login"),
            ("ma\u{200B}in", "ma<U+200B>in"),
            ("Alice\u{200B} Admin", "Alice<U+200B> Admin"),
            ("a\u{200D}b", "a<U+200D>b"),
            ("a\u{00AD}b\u{FEFF}", "a<U+00AD>b<U+FEFF>"),
            ("photo\u{202E}gpj.exe", "photo<U+202E>gpj.exe"),
            ("\u{2067}x\u{2069}", "<U+2067>x<U+2069>"),
            ("two\nlines", "two<U+000A>lines"),
            ("\u{3164}", "<U+3164>"),
            ("a\u{FE0F}", "a<U+FE0F>"),
            ("a\u{E0041}", "a<U+E0041>"),
            ("m\u{0430}in", "m<U+0430>in"),
            ("fix/\u{0391}PI", "fix/<U+0391>PI"),
            // Names as their writers mean them.
            ("José Müller", "José Müller"),
            ("Иван Петров", "Иван Петров"),
            ("fix/ошибка", "fix/ошибка"),
            ("Νίκος", "Νίκος"),
            ("Δt-μs", "Δt-μs"),
            ("山田\u{3000}太郎", "山田\u{3000}太郎"),
            ("می\u{200C}خواهم", "می\u{200C}خواهم"),
            ("क्\u{200D}ष", "क्\u{200D}ष"),
            ("👩\u{200D}💻 ❤\u{FE0F}", "👩\u{200D}💻 ❤\u{FE0F}"),
            ("1\u{FE0F}\u{20E3}", "1\u{FE0F}\u{20E3}"),
            (
                "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
                "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
            ),
        ];
        for case @ (name, expected) in CASES {
            assert_eq!(shown(name), expected, "{case:?}");
        }
    }

    #[test]
    fn a_branch_that_looks_like_another_is_pointed_out() {
        const OTHERS: [&str; 4] = ["main", "cop", "Topic", "dev\u{200B}x"];
        const CASES: [(&str, Option<&str>); 8] = [
            ("ma\u{200B}in", Some("not main,")),
            ("m\u{0430}in", Some("not main,")),
            ("сор", Some("not cop,")),
            ("ｍａｉｎ", Some("not main,")),
            ("dev\u{200B}", Some("hidden")),
            ("topic", None),
            ("main", None),
            ("devx", None),
        ];
        for case @ (name, said) in CASES {
            let warning = warning(name, OTHERS);
            match said {
                Some(said) => assert!(
                    warning.as_deref().is_some_and(|text| text.contains(said)),
                    "{case:?}: {warning:?}"
                ),
                None => assert_eq!(warning, None, "{case:?}"),
            }
        }
    }

    #[test]
    fn a_name_with_another_address_in_it_shows_the_real_one() {
        const CASES: [(&str, &str, &str); 7] = [
            ("Ada", "ada@x.org", "Ada"),
            ("", "ada@x.org", "ada@x.org"),
            (
                "Alice Admin (alice@example.com)",
                "eve@evil.test",
                "Alice Admin (alice@example.com) <eve@evil.test>",
            ),
            ("ada@x.org", "eve@evil.test", "ada@x.org <eve@evil.test>"),
            ("Ada@x.org", "ada@x.org", "Ada@x.org"),
            ("ada@home", "ada@x.org", "ada@home"),
            ("A\u{200B}da", "ada@x.org", "A<U+200B>da"),
        ];
        for case @ (name, email, expected) in CASES {
            assert_eq!(
                person_alone(&Person::new(name, email)),
                expected,
                "{case:?}"
            );
        }
    }
}

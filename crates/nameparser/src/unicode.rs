// SPDX-License-Identifier: Apache-2.0
//! Java `org.gbif.nameparser.util.UnicodeUtils` — ported subset: `normalizeQuotes`, plus
//! the homoglyph-replacement table (`HOMOGLYHPS`/`containsHomoglyphs`/`replaceHomoglyphs`)
//! used by `pipeline::stripandstash`'s step 13. `decompose`/`foldToAscii`/
//! `replaceSpecialCases`/`removeNonAscii`/`replaceNonAscii`/`unescapeUnicodeChars`/
//! `decodeUtf8Garbage`/`containsDiacritics`/`findDiacritics` are NOT ported: no call site
//! anywhere in this crate's (now complete) pipeline reaches them, and the full-corpus
//! Rust-vs-Java parity cross-validation (see `BENCHMARKS.md`/`cross-validation.md`, 0
//! mismatches) confirms their absence isn't a gap.

/// Unicode apostrophe / single-quote variants that normalise to the ASCII apostrophe `'`.
/// Verbatim transcription of Java `UnicodeUtils.SINGLE_QUOTES`
/// (`"`´ʹʻʼʽˊˋ‘’‚‛′‵❛❜＇"`).
/// Every codepoint is a 4-hex-digit Java `\u` escape, i.e. a single UTF-16 code unit in
/// the Basic Multilingual Plane outside the surrogate range — so iterating Rust `char`s
/// (Unicode scalar values) reproduces Java's `char`-at-a-time (UTF-16 code unit) loop
/// exactly for this fixed table.
const SINGLE_QUOTES: &[char] = &[
    '\u{0060}', '\u{00B4}', '\u{02B9}', '\u{02BB}', '\u{02BC}', '\u{02BD}', '\u{02CA}', '\u{02CB}',
    '\u{0091}', '\u{0092}', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}', '\u{2032}', '\u{2035}',
    '\u{275B}', '\u{275C}', '\u{FF07}',
];

/// Unicode double-quote / double-prime variants that normalise to the ASCII double quote
/// `"`. Verbatim transcription of Java `UnicodeUtils.DOUBLE_QUOTES`
/// (`"“”„‟″‶❝❞〝〞〟＂"`).
const DOUBLE_QUOTES: &[char] = &[
    '\u{0093}', '\u{0094}', '\u{201C}', '\u{201D}', '\u{201E}', '\u{201F}', '\u{2033}', '\u{2036}',
    '\u{275D}', '\u{275E}', '\u{301D}', '\u{301E}', '\u{301F}', '\u{FF02}',
];

// ---------------------------------------------------------------------------------------
// Homoglyph table: Java `UnicodeUtils.HOMOGLYHPS`/`containsHomoglyphs`/`replaceHomoglyphs`
// (`UnicodeUtils.java:58-139` for the static-init loader, `:194-215` and `:239-276` for the
// public methods). Used by `pipeline::stripandstash`'s step 13 (`replaceHomoglyphs`) to
// fold Latin look-alike characters from other scripts (e.g. Cyrillic 'а' U+0430) — and a
// handful of archaic Latin typography, notably U+017F LATIN SMALL LETTER LONG S "ſ" — down
// to their canonical ASCII/Latin letter.
// ---------------------------------------------------------------------------------------

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// The homoglyph table, embedded at compile time (copied verbatim from
/// `name-parser-api/src/main/resources/unicode/homoglyphs.txt`, itself sourced from
/// <https://raw.githubusercontent.com/codebox/homoglyph/master/raw_data/chars.txt> per the
/// resource file's own header comment — `diff`-verified byte-for-byte identical to the
/// Java classpath resource, but for 18 distinct letters removed in #65: the caron and the comma
/// below of Czech `ě`, pinyin `ǎ`/`ǐ`/`ǒ`/`ǔ`, `ǧ`, `ǵ`, Romanian `ț`, Hungarian `Ő` and `ȧ`
/// rewrote real letters to their breve, cedilla or diaeresis twins, "homoglyphs replaced"). Each line lists a "canonical" character (the line's first
/// char) followed by every codepoint the codebox project considers a visual look-alike of
/// it. 1861 lines total (`\n`-delimited; the file's own last line has no trailing
/// terminator, the same off-by-one `wc -l` undercounts documented on
/// `pipeline::blacklisted_epithets`'s `BLACKLIST_TXT`) — but see [`HOMOGLYPHS`]'s own doc
/// comment: Java's loader, and this port, only ever read a small prefix of it.
const HOMOGLYPHS_TXT: &str = include_str!("../resources/homoglyphs.txt");

/// U+00D7 MULTIPLICATION SIGN, the botanical hybrid marker ("Abies × Picea"). Java
/// `NameFormatter.HYBRID_MARKER` (`NameFormatter.java:14`: `public static final char
/// HYBRID_MARKER = '×';`). Excluded from the table [`HOMOGLYPHS`] builds below — even
/// though it appears, unremoved, as one of the look-alikes on `homoglyphs.txt`'s `x` row
/// (line 88) — so a genuine hybrid marker is never folded into a plain "x", which would
/// silently destroy hybrid-name semantics. Java's own `UnicodeUtilsTest.containsHomoglyphs`
/// asserts exactly this: `"Abies × Picea"` is NOT flagged as containing a homoglyph.
const HYBRID_MARKER: char = '\u{00D7}';

/// Java `ignoredCanonicals` (`UnicodeUtils.java:67`): `new CharArraySet(new char[]{' ',
/// '\'', '-', '﹘'})`. A `homoglyphs.txt` row whose canonical (first) character is one of
/// these four is skipped ENTIRELY — no homoglyph entries at all are taken from that row.
/// U+0020 SPACE, U+0027 APOSTROPHE, U+002D HYPHEN-MINUS, U+FE58 SMALL EM DASH.
const IGNORED_CANONICALS: [char; 4] = [' ', '\'', '-', '\u{FE58}'];

/// Java's local `ignore` set (`UnicodeUtils.java:93-103`, rebuilt from the literal
/// `"‘’“”"` on every loop iteration but with identical fixed content
/// each time — a code-style quirk, not per-row-varying data). Curly single/double-quote
/// variants are never captured as a homoglyph VALUE on ANY row — quote normalisation is
/// [`normalize_quotes`]'s job, not this table's.
const QUOTE_IGNORE: [char; 4] = ['\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'];

/// Java `DIACRITICS` (`UnicodeUtils.java:33-56`, static-init block): standalone
/// combining/spacing diacritic marks, excluded from ever being captured as a homoglyph
/// VALUE (a bare combining accent isn't meaningfully "the same as" some base letter, even
/// where the auto-generated codebox table lists it as a look-alike on some canonical's
/// row). Verbatim transcription of the Java string literal
/// `"´˝\` ̏ˆˇ˘ ̑¸¨· ̡ ̢ ̉ ̛ˉ˛ ˚˳῾᾿"` with its 7 embedded literal spaces filtered out
/// (`.filter(cp -> cp != 32)`, exactly like the Java) — 21 codepoints, extracted
/// programmatically from the Java source (not hand-transcribed from the hard-to-read
/// rendered glyphs, several of which are zero-width combining marks that visually vanish
/// or merge with a neighbour when displayed).
const DIACRITICS: [char; 21] = [
    '\u{00B4}', '\u{02DD}', '\u{0060}', '\u{030F}', '\u{02C6}', '\u{02C7}', '\u{02D8}', '\u{0311}',
    '\u{00B8}', '\u{00A8}', '\u{00B7}', '\u{0321}', '\u{0322}', '\u{0309}', '\u{031B}', '\u{02C9}',
    '\u{02DB}', '\u{02DA}', '\u{02F3}', '\u{1FFE}', '\u{1FBF}',
];

/// Java `UnicodeUtils.HOMOGLYHPS` (`UnicodeUtils.java:59-139`, static-init block): a
/// codepoint -> canonical-char map, built once from [`HOMOGLYPHS_TXT`]. Faithful port of
/// the loader's exact algorithm, verified against a compiled run of the real Java
/// `LineReader` over the real resource file (see the loop body comments below for the
/// specific findings that verification surfaced):
///
/// 1. `'ſ'` (U+017F LATIN SMALL LETTER LONG S) -> `'s'` is inserted FIRST, before any table
///    row loads, so it wins over row `f`'s own listing of `'ſ'` as one of ITS look-alikes
///    (`homoglyphs.txt` line 72, canonical `f`) — the loop below never overwrites an
///    existing key. Java `UnicodeUtils.java:71`: `homoglyphs.put(toCodePoint('ſ'), 's');`.
/// 2. Each remaining `homoglyphs.txt` line is a candidate row, in file order. Java's
///    `LineReader` (`skipBlank=true, skipComments=true`, the defaults its 1-arg
///    `InputStream` constructor chains to) skips blank and `#`-comment lines before they
///    ever reach this loop. A plain `line.is_empty()` check stands in for `LineReader`'s
///    fuller `StringUtils.isBlank` (which additionally treats any all-whitespace line as
///    blank): the ONE line in this file that's all-whitespace-but-not-empty (line 9, a run
///    of Unicode space variants: U+0020 U+0020 U+1680 U+2000-U+200A U+2028 U+2029 U+202F
///    U+205F) is NOT actually blank under Java's exact `Character.isWhitespace` (which
///    excludes U+2007 FIGURE SPACE and U+202F NARROW NO-BREAK SPACE, both present on that
///    line) — so Java's `LineReader` does NOT skip it either, and it reaches
///    `UnicodeUtils`'s own loop body same as any other row. It's discarded there instead,
///    by step 3's `IGNORED_CANONICALS` check (its canonical, the first char, is U+0020
///    SPACE) — so the outcome is identical either way; `line.is_empty()` here is not a
///    faithfulness gap.
/// 3. The row's canonical is its first char (`.chars().next()` on a non-empty `str` is
///    exactly Java's `line.charAt(0)` here — the canonical is never a surrogate pair, and a
///    Rust `char` is already a full Unicode scalar value). If the canonical is one of
///    [`IGNORED_CANONICALS`], the entire row is skipped.
/// 4. Otherwise, every remaining char on the row becomes a candidate homoglyph VALUE,
///    filtered exactly as `UnicodeUtils.java:104-111` filters it: codepoint > 128 (skip
///    ASCII/Latin-1-control), not [`HYBRID_MARKER`], not in [`DIACRITICS`], not already a
///    map key (first row wins — relevant beyond just the `'ſ'` pre-seed whenever the same
///    look-alike appears on more than one row), not in [`QUOTE_IGNORE`].
/// 5. After a (non-ignored-canonical) row is fully processed, Java breaks the loop
///    (`UnicodeUtils.java:128`: `if (lr.getRow() > 175 || 'ɸ' == canonical) break;`,
///    comment "skip all rare chars"). `lr.getRow()` is the row's own 1-indexed PHYSICAL
///    line number in the source file (confirmed by compiling and running the real
///    `LineReader` against the real resource file) — i.e. exactly this loop's `row`
///    variable below, a straight `enumerate()` index, not a count of rows actually
///    accepted. The `> 175` numeric fallback is dead code against the actual resource file
///    — canonical `'ɸ'` (U+0278, physical line 135) always fires first — but ported
///    verbatim anyway, matching this port's established precedent of preserving
///    apparently-dead Java guards faithfully (see e.g. `stash_trailing_strain_code`'s
///    `DIGITS_ONLY` guard in `pipeline::stripandstash`). Net effect: only `homoglyphs.txt`
///    lines 1-135 are ever consulted — lines 1-8 are the file's own comment header (all
///    `#`-prefixed), line 9 is the ignored space-canonical row, 2 more rows in range (14,
///    canonical `'`; 20, canonical `-`) are also [`IGNORED_CANONICALS`], and the remaining
///    124 rows (lines 10-135, minus those 2) each contribute at least one map entry — lines
///    136-1845 (the file's long CJK "duplicate codepoint" tail, e.g. `"𦰶𦰶"`) are never
///    read into the map at all — by Java's own design, not a deferral this port introduces.
static HOMOGLYPHS: LazyLock<HashMap<char, char>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    map.insert('\u{017F}', 's'); // 'ſ' -> 's', pre-seeded (see step 1 above)

    for (idx, line) in HOMOGLYPHS_TXT.lines().enumerate() {
        let row = idx + 1; // 1-indexed physical line number == Java `lr.getRow()`
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let canonical = line.chars().next().expect("checked non-empty above");
        if IGNORED_CANONICALS.contains(&canonical) {
            continue;
        }
        // Rust-only: a digit row listing ASCII letters too ("0Oo…", "1Il…") folds a look-alike
        // letter to the ASCII letter of its case, not to the digit — a Cyrillic "о" in
        // "оleiformis" is an "o", and Java made it "0leiformis".
        let letter = |upper: bool| {
            line.chars()
                .skip(1)
                .find(|c| c.is_ascii_alphabetic() && c.is_ascii_uppercase() == upper)
        };
        let (upper_letter, lower_letter) = if canonical.is_ascii_digit() {
            (letter(true), letter(false))
        } else {
            (None, None)
        };
        // the dotless ı is a letter of its own, Java's `ignoredLetters`
        for cp in line.chars().skip(1) {
            if (cp as u32) > 128
                && cp != HYBRID_MARKER
                && !DIACRITICS.contains(&cp)
                && !map.contains_key(&cp)
                && !QUOTE_IGNORE.contains(&cp)
                && cp != DOTLESS_I
                && cp != SCHWA
            {
                let folded = match (cp.is_uppercase(), cp.is_lowercase()) {
                    (true, _) => upper_letter,
                    (_, true) => lower_letter,
                    _ => None,
                };
                map.insert(cp, folded.unwrap_or(canonical));
            }
        }
        if row > 175 || canonical == 'ɸ' {
            break;
        }
    }
    map
});

/// Java `UnicodeUtils.containsHomoglyphs(CharSequence)`: whether [`replace_homoglyphs`] changes
/// `s`, i.e. whether it has a look-alike of a Latin letter outside a word written in another
/// script.
pub fn contains_homoglyphs(s: &str) -> bool {
    s.chars().any(|c| homoglyph(c).is_some()) && replace_homoglyphs(s) != s
}

/// Java `UnicodeUtils.replaceHomoglyphs(CharSequence, false)`: replaces every look-alike of a Latin
/// letter in [`HOMOGLYPHS`] with that letter, except in a word written in another script, which is
/// left alone (#257): a word without Latin letters that
/// - has a letter with no Latin look-alike, the Cyrillic `й` of `буйвол` or the `д` and `ж` of
///   `Азербайджанский`, which became `6yйBoл` and `Aɜep6aйджaHcĸий`, or
/// - has three letters or more, one of them lower-case, all look-alikes (`Москва`, not `MocĸBa`).
///
/// Once `s` has such a word, the other words without Latin letters are taken for that script too
/// (`ВВС Москва`). Otherwise they are look-alikes slipped into Latin text, as the Cyrillic `СЗ` of
/// `'LINE СЗ – 80 B'` (`C3`) or a Greek variety marker `α`; and so is every look-alike in a word
/// that has Latin letters (`Aus аbus`). A word is a run of letters, digits and marks.
///
/// The behaviour is shared with Java, case by case: `resources/homoglyph-cases.txt` is copied to
/// name-parser-api, and both test against it. Java's `inclHyphens` and `keep` options are not
/// ported: the one call site, `pipeline::stripandstash`'s step 13, normalises hyphens itself.
pub fn replace_homoglyphs(s: &str) -> String {
    replace(s, false)
}

/// [`replace_homoglyphs`], and a Turkish dotless ı (U+0131) is a look-alike of `i` in the genus or
/// an epithet, though not in a capitalised word other than the first: the surnames `Altıner`,
/// `Yıldırım`. Java's table leaves it out, as a letter of its own. Rust-only.
pub fn replace_homoglyphs_in_name(s: &str) -> String {
    replace(s, true)
}

const DOTLESS_I: char = '\u{0131}';

/// The Azerbaijani letter ə, in the table a look-alike of the turned ǝ: `Məmmədov` was written with
/// the wrong letter.
const SCHWA: char = '\u{0259}';

/// The letter `c` looks like. The table has no ASCII keys, so most characters need no lookup.
fn homoglyph(c: char) -> Option<char> {
    if c.is_ascii() {
        return None;
    }
    HOMOGLYPHS.get(&c).copied()
}

fn replace(s: &str, in_name: bool) -> String {
    if !s
        .chars()
        .any(|c| homoglyph(c).is_some() || (in_name && c == DOTLESS_I))
    {
        return s.to_string();
    }
    let kept = foreign_words(s);
    let mut kept = kept.iter().peekable();
    let mut out = String::with_capacity(s.len());
    let mut at_word_start = true;
    let mut surname = false;
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            at_word_start = true;
            surname = false;
        } else if at_word_start && !matches!(c, '(' | '[' | '"' | '\'') {
            surname = i > 0 && c.is_uppercase();
            at_word_start = false;
        }
        while kept.next_if(|&&(_, b)| b <= i).is_some() {}
        out.push(match c {
            _ if kept.peek().is_some_and(|&&(a, _)| a <= i) => c,
            DOTLESS_I if in_name && !surname => 'i',
            _ => homoglyph(c).unwrap_or(c),
        });
    }
    out
}

/// The byte ranges of the words of `s` written in another script, see [`replace_homoglyphs`].
fn foreign_words(s: &str) -> Vec<(usize, usize)> {
    let non_latin: Vec<(usize, usize)> = words(s)
        .into_iter()
        .filter(|&(a, b)| {
            let w = &s[a..b];
            !w.chars().any(is_latin) && w.chars().any(char::is_alphabetic)
        })
        .collect();
    let foreign = non_latin.iter().any(|&(a, b)| {
        let w = &s[a..b];
        w.chars()
            .any(|c| c.is_alphabetic() && homoglyph(c).is_none())
            || (w.chars().filter(|c| c.is_alphabetic()).count() >= 3
                && w.chars().any(char::is_lowercase))
    });
    if foreign {
        non_latin
    } else {
        Vec::new()
    }
}

/// The byte ranges of the runs of letters, digits and marks in `s` (Unicode `Alphabetic`, and the
/// general categories `N` and `M`).
fn words(s: &str) -> Vec<(usize, usize)> {
    let mut words = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices() {
        let word_char = c.is_alphanumeric() || unicode_normalization::char::is_combining_mark(c);
        match (word_char, start) {
            (true, None) => start = Some(i),
            (false, Some(a)) => {
                words.push((a, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(a) = start {
        words.push((a, s.len()));
    }
    words
}

/// Whether `c` is a letter of the Latin script: Basic Latin, Latin-1, Latin Extended-A to -E, the
/// IPA and phonetic extensions, Latin Extended Additional and the Latin ligatures.
fn is_latin(c: char) -> bool {
    c.is_alphabetic()
        && matches!(c as u32,
            0x41..=0x5A | 0x61..=0x7A | 0xAA | 0xBA | 0xC0..=0x2AF | 0x1D00..=0x1DBF
            | 0x1E00..=0x1EFF | 0x2C60..=0x2C7F | 0xA720..=0xA7FF | 0xAB30..=0xAB6F
            | 0xFB00..=0xFB06)
}

/// Faithful port of Java `String.trim()`: strips only leading/trailing chars whose
/// codepoint is <= U+0020 (NOT the full Unicode White_Space set that Rust's str::trim uses).
/// Use this everywhere the Java source calls `.trim()`.
///
/// Java's `String.trim()` only removes characters with codepoint values 0–32 (space through
/// control chars), while Rust's `str::trim()` removes the entire Unicode `White_Space` category.
/// This means non-breaking space (U+00A0) and other Unicode spaces are trimmed by Rust but NOT
/// by Java, causing empty/length guard logic to diverge.
pub fn java_trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c as u32) <= 0x20)
}

/// Folds every Unicode space separator (category `Zs`: NBSP U+00A0, U+1680, U+2000–U+200A, the
/// narrow NBSP U+202F, U+205F, U+3000) to an ASCII space. The parser's own whitespace handling is
/// ASCII-only (Java parity: `String.trim()`, `Character.isWhitespace`, and the `(?-u:\s)` regexes
/// all skip NBSP), so an NBSP left in place glues words together and hides keywords from every
/// stage — `Assimineidae\u{a0}incertae\u{a0}sedis` read as a monomial with the author
/// `incertae sedis`. Runs once on the raw input, before [`java_trim`], so the guards and every
/// later stage see plain spaces. Borrows when there is nothing to fold (the common case).
pub fn normalize_spaces(x: &str) -> Cow<'_, str> {
    if x.chars().any(is_unicode_space) {
        Cow::Owned(
            x.chars()
                .map(|c| if is_unicode_space(c) { ' ' } else { c })
                .collect(),
        )
    } else {
        Cow::Borrowed(x)
    }
}

/// The input clean-up every parse starts with: [`normalize_spaces`], invisible format characters
/// removed — zero-width space and joiners U+200B–U+200D, the word joiner U+2060, the variation
/// selectors U+FE0E and U+FE0F and the byte order mark U+FEFF (the first cell of a UTF-8 file with a
/// BOM) — typographic ligatures (`ﬁ`) and dingbat crosses replaced by what they stand for, and the fullwidth ASCII forms
/// U+FF01–U+FF5E folded to ASCII, as East Asian keyboards type them (`（Tubangui，1928）`). The
/// homoglyph table cannot do the latter: it maps fullwidth `ｌ` and `Ｉ` to the digit `1`. The soft
/// hyphen U+00AD only marks where a word may break: it is dropped (`novae\u{ad}zelandiae`,
/// `Ramí\u{ad}rez`), except between a lower-case and a capital letter, where it stands for a real
/// hyphen (`Miranda\u{ad}Ribeiro`). Mojibake is repaired first ([`repair_mojibake`]): its
/// continuation bytes include the soft hyphen and the no-break space (`Ã\u{ad}` is `í`, `Ã\u{a0}`
/// is `à`). Decomposed letters are composed (NFC): a combining accent after its letter
/// (`Za\u{301}gors\u{30c}ek`) otherwise splits the word, and Java read `Za gors ek`. Borrows when
/// there is nothing to change.
pub fn normalize_input(x: &str) -> Cow<'_, str> {
    let x = repair_mojibake(x);
    let x: Cow<'_, str> = if x
        .chars()
        .any(unicode_normalization::char::is_combining_mark)
    {
        Cow::Owned(x.nfc().collect())
    } else {
        x
    };
    if !x.chars().any(|c| {
        is_unicode_space(c)
            || is_invisible(c)
            || is_fullwidth(c)
            || c == SOFT_HYPHEN
            || is_cross(c)
            || latin_ligature(c).is_some()
    }) {
        return x;
    }
    let chars: Vec<char> = x.chars().collect();
    let mut out = String::with_capacity(x.len());
    for (i, &c) in chars.iter().enumerate() {
        if is_invisible(c) {
            continue;
        }
        if c == SOFT_HYPHEN {
            let prev = i.checked_sub(1).map(|k| chars[k]);
            let next = chars.get(i + 1).copied();
            if prev.is_some_and(char::is_lowercase) && next.is_some_and(char::is_uppercase) {
                out.push('-');
            }
            continue;
        }
        if let Some(letters) = latin_ligature(c) {
            out.push_str(letters);
            continue;
        }
        out.push(if is_unicode_space(c) {
            ' '
        } else if is_cross(c) {
            '×'
        } else if is_fullwidth(c) {
            char::from_u32(c as u32 - 0xFEE0).unwrap_or(c)
        } else {
            c
        });
    }
    Cow::Owned(out)
}

/// UTF-8 text decoded as Windows-1252 (or Latin-1), the commonest mojibake in author names:
/// `GÃ¼rke` for `Gürke`, `AndrÃ©` for `André`, `KomÃ¡rek` for `Komárek`, `Å¡` for `š` (#188). A
/// UTF-8 lead byte (`Â`–`ô`) followed by the continuation bytes its sequence needs is encoded back
/// to those bytes and decoded as UTF-8, where that gives a Latin letter. Broken beyond that — a byte lost
/// or turned into a space (`Å korniÄ k.`) — it is left alone. Borrows when there is nothing to
/// repair.
pub fn repair_mojibake(x: &str) -> Cow<'_, str> {
    if !x.chars().any(|c| ('\u{C2}'..='\u{F4}').contains(&c)) {
        return Cow::Borrowed(x);
    }
    let chars: Vec<char> = x.chars().collect();
    let mut out = String::with_capacity(x.len());
    let mut changed = false;
    let mut i = 0;
    while i < chars.len() {
        if let Some((c, len)) = mojibake_at(&chars[i..]) {
            out.push(c);
            i += len;
            changed = true;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    if changed {
        Cow::Owned(out)
    } else {
        Cow::Borrowed(x)
    }
}

/// True if [`repair_mojibake`] would change `x`.
pub fn has_mojibake(x: &str) -> bool {
    matches!(repair_mojibake(x), Cow::Owned(_))
}

/// The letter a mojibake sequence at the start of `chars` stands for, and how many chars it takes.
fn mojibake_at(chars: &[char]) -> Option<(char, usize)> {
    let lead = cp1252_byte(*chars.first()?)?;
    let n = match lead {
        0xC2..=0xDF => 1,
        0xE0..=0xEF => 2,
        0xF0..=0xF4 => 3,
        _ => return None,
    };
    let mut bytes = vec![lead];
    for &c in chars.get(1..=n)? {
        let b = cp1252_byte(c).filter(|b| (0x80..=0xBF).contains(b))?;
        bytes.push(b);
    }
    let c = std::str::from_utf8(&bytes).ok()?.chars().next()?;
    // a Latin letter; anything else is a chance match, `ß’` in `‘Gartenspaß’` decodes to N'Ko `ߒ`
    let latin = matches!(c, '\u{C0}'..='\u{24F}' | '\u{1E00}'..='\u{1EFF}') && c.is_alphabetic();
    latin.then_some((c, n + 1))
}

/// The Windows-1252 byte of `c`: Latin-1 for U+0000–U+00FF (the C1 controls included, as
/// Latin-1 decoders leave them), the Windows-1252 punctuation and letters for 0x80–0x9F.
fn cp1252_byte(c: char) -> Option<u8> {
    let cp = c as u32;
    if cp <= 0xFF {
        return Some(cp as u8);
    }
    Some(match c {
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8A,
        '‹' => 0x8B,
        'Œ' => 0x8C,
        'Ž' => 0x8E,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9A,
        '›' => 0x9B,
        'œ' => 0x9C,
        'ž' => 0x9E,
        'Ÿ' => 0x9F,
        _ => return None,
    })
}

/// U+00AD, see [`normalize_input`].
const SOFT_HYPHEN: char = '\u{AD}';

/// A fullwidth ASCII form, U+FF01–U+FF5E: `！` … `～`.
pub fn is_fullwidth(c: char) -> bool {
    matches!(c, '\u{FF01}'..='\u{FF5E}')
}

fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200D}' | '\u{2060}' | '\u{FE0E}' | '\u{FE0F}' | '\u{FEFF}'
    )
}

/// The dingbats ✕ and ✖, typed for the hybrid sign.
fn is_cross(c: char) -> bool {
    matches!(c, '\u{2715}' | '\u{2716}')
}

/// The letters of a typographic ligature, as text copied from a PDF has it: `Centaurea ﬁssa`.
/// Not æ and œ, which are letters of their own.
fn latin_ligature(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{FB00}' => "ff",
        '\u{FB01}' => "fi",
        '\u{FB02}' => "fl",
        '\u{FB03}' => "ffi",
        '\u{FB04}' => "ffl",
        '\u{FB05}' | '\u{FB06}' => "st",
        _ => return None,
    })
}

fn is_unicode_space(c: char) -> bool {
    matches!(
        c,
        '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
    )
}

/// Normalises the many unicode apostrophe / single-quote variants to the ASCII apostrophe
/// (') and the unicode double-quote variants to the ASCII double quote ("). Author names
/// and quoted/provisional names routinely arrive with curly, prime, modifier-letter,
/// low-9, fullwidth or Windows-1252 quotes; collapsing them to ASCII keeps tokenisation
/// and the parsed output consistent regardless of the input's quote style.
///
/// Faithful port of Java `UnicodeUtils.normalizeQuotes(String)`. Java's `null`-in/`null`-out
/// case is not ported: this takes and returns non-nullable Rust types, so callers threading
/// an optional authorship string (e.g. `Option<&str>`) map over it instead
/// (`authorship.map(normalize_quotes)`), which reproduces the same null-forwarding at the
/// `Option` level.
pub fn normalize_quotes(x: &str) -> String {
    x.chars()
        .map(|c| {
            if SINGLE_QUOTES.contains(&c) {
                '\''
            } else if DOUBLE_QUOTES.contains(&c) {
                '"'
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Homoglyph table ----

    /// `homoglyphs.txt` lines 10-135 (126 physical lines) are the candidate data rows once
    /// the 8-line `#`-comment header and line 9's ignored space-canonical row are behind us
    /// (see [`HOMOGLYPHS`]'s own doc comment); 2 more of those 126 (line 14, canonical `'`;
    /// line 20, canonical `-`) are also [`IGNORED_CANONICALS`], leaving 124 rows that each
    /// contribute at least one homoglyph codepoint (independently verified against the
    /// source file — no row contributes zero) — plus the `'ſ'` pre-seed, for an exact total
    /// of 1731 map entries (1751 before the 18 distinct letters of #65 were removed, 1733 before the
    /// dotless ı was, as in Java, and 1732 before the schwa ə). Asserted
    /// exactly (not just "a lot"), as a direct regression guard against a bad resource copy or
    /// a loader loop that silently stops early/never reaches `'ɸ'`/double-counts/under-filters.
    #[test]
    fn distinct_letters_are_no_homoglyphs() {
        // #65: Czech, Hungarian, Romanian and pinyin letters are no look-alikes
        for c in [
            'ě', 'Ě', 'ǎ', 'ǐ', 'ǒ', 'ǔ', 'ǧ', 'ǵ', 'ț', 'Ț', 'Ő', 'ȧ', 'Ȧ', 'ə',
        ] {
            assert!(!HOMOGLYPHS.contains_key(&c), "{c} must not be replaced");
        }
        // a Cyrillic look-alike of Ö still is
        assert_eq!(HOMOGLYPHS.get(&'Ӧ'), Some(&'Ö'));
    }

    #[test]
    fn resource_loads_exactly_1731_entries() {
        assert_eq!(
            HOMOGLYPHS.len(),
            1731,
            "loaded homoglyph count drifted — see this test's own doc comment"
        );
    }

    /// Java `UnicodeUtilsTest.replaceHomoglyphs` (`UnicodeUtilsTest.java:117`): long-s
    /// folds to plain "s" (NOT "f", even though `ſ` sits on `homoglyphs.txt`'s `f`-canonical
    /// row too — the manual pre-seed wins), while `æ` — a genuine Latin ligature, not a
    /// look-alike — is untouched; this table is not `foldToAscii`. Same shape as the
    /// corpus's `specificEpithet`-affecting rows ("Musca domeſtica", "Amphisbæna
    /// fuliginoſa") — see the sibling test below and `pipeline::stripandstash`'s golden
    /// harness `ALLOWLIST` (now empty, see that file's own history).
    #[test]
    fn long_s_folds_to_s_but_ae_ligature_is_untouched() {
        assert_eq!(
            replace_homoglyphs("Coccinella 2-puſtulata Linnæus, 1758"),
            "Coccinella 2-pustulata Linnæus, 1758"
        );
    }

    /// The two golden-corpus names this port's `replace_homoglyphs` stub used to leave
    /// untouched (`crates/nameparser/tests/parse_golden.rs`, `specificEpithet`/`warnings`
    /// mismatches, now 0). `genus="Amphisbæna"` keeps its `æ` — only the specific epithet's
    /// `ſ` is a homoglyph here.
    #[test]
    fn corpus_long_s_names_fold_to_s() {
        assert_eq!(replace_homoglyphs("Musca domeſtica"), "Musca domestica");
        assert_eq!(
            replace_homoglyphs("Amphisbæna fuliginoſa"),
            "Amphisbæna fuliginosa"
        );
    }

    /// Java `UnicodeUtilsTest.containsHomoglyphs` (`UnicodeUtilsTest.java:77`, comment
    /// "hybrid marker is fine in out domain!"): U+00D7 '×' is excluded from the table even
    /// though it sits on the `x`-canonical row, so a genuine hybrid-formula name survives
    /// `replace_homoglyphs` untouched.
    #[test]
    fn hybrid_marker_is_not_a_homoglyph() {
        assert!(!contains_homoglyphs("Abies × Picea"));
        assert_eq!(replace_homoglyphs("Abies × Picea"), "Abies × Picea");
    }

    /// Java `UnicodeUtilsTest.replaceHomoglyphs` (`UnicodeUtilsTest.java:119-120`, the
    /// `composed` string): digraphs/ligatures round-trip unchanged — this table only
    /// touches genuine cross-script look-alikes, never legitimate distinct Latin letters.
    #[test]
    fn ligatures_and_composed_letters_are_untouched() {
        let composed = "æÆœŒĲĳǈǉȸȹßﬆﬅﬀﬁﬂﬃﬄ";
        assert!(!contains_homoglyphs(composed));
        assert_eq!(replace_homoglyphs(composed), composed);
    }

    /// A Cyrillic 'а' (U+0430, `homoglyphs.txt` line 67's `a`-canonical row) look-alike
    /// mid-word folds to plain "a", flagging as a homoglyph.
    /// The cases shared with name-parser-api's `UnicodeUtils.replaceHomoglyphs`, which tests the
    /// same file: both implementations must agree.
    #[test]
    fn homoglyph_cases_shared_with_java() {
        let cases = include_str!("../resources/homoglyph-cases.txt");
        let mut n = 0;
        for line in cases
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (input, expected) = line.split_once('\t').expect("input<TAB>expected");
            assert_eq!(replace_homoglyphs(input), expected, "{input}");
            assert_eq!(contains_homoglyphs(input), input != expected, "{input}");
            n += 1;
        }
        assert!(n >= 20, "only {n} cases read");
    }

    /// The dotless ı is a look-alike of `i` in a genus or an epithet only, not in Java's table.
    #[test]
    fn dotless_i_folds_in_a_name_but_not_in_a_surname() {
        assert_eq!(replace_homoglyphs("Abies alıba"), "Abies alıba");
        assert!(!contains_homoglyphs("Abies alıba"));
        assert_eq!(
            replace_homoglyphs_in_name("Abies alıba Yıldırım"),
            "Abies aliba Yıldırım"
        );
    }

    #[test]
    fn cyrillic_a_lookalike_folds_to_latin_a() {
        assert!(contains_homoglyphs("Aus \u{0430}bus"));
        assert_eq!(replace_homoglyphs("Aus \u{0430}bus"), "Aus abus");
    }

    /// A plain-ASCII scientific name contains no homoglyphs and round-trips byte-identical.
    #[test]
    fn plain_ascii_name_has_no_homoglyphs() {
        assert!(!contains_homoglyphs("Abies alba Mill."));
        assert_eq!(replace_homoglyphs("Abies alba Mill."), "Abies alba Mill.");
    }

    /// `¡` (U+00A1) is a Win-1252 transcription artefact handled by the SEPARATE
    /// `repairWin1252Artefacts` step (`pipeline::stripandstash`'s `repair_win1252_artefacts`
    /// step 14) — it is not in the homoglyph table itself. Java
    /// `UnicodeUtilsTest.replaceHomoglyphs` (`UnicodeUtilsTest.java:115`, comment "should
    /// this be a homoglyph?") asserts the same non-membership.
    #[test]
    fn win1252_artefacts_are_not_homoglyphs() {
        assert!(!contains_homoglyphs("¡i"));
        assert_eq!(replace_homoglyphs("¡i"), "¡i");
    }

    #[test]
    fn folds_curly_single_quotes_to_ascii_apostrophe() {
        assert_eq!(normalize_quotes("d\u{2019}Urville"), "d'Urville");
        assert_eq!(normalize_quotes("\u{2018}Aus\u{2019}"), "'Aus'");
    }

    #[test]
    fn repair_mojibake_decodes_utf8_read_as_windows_1252() {
        assert_eq!(repair_mojibake("GÃ¼rke"), "Gürke");
        assert_eq!(repair_mojibake("(FÃ©e) Alston"), "(Fée) Alston");
        assert_eq!(repair_mojibake("Å¡korniÄ\u{8d}ka"), "škornička");
        assert_eq!(repair_mojibake("RamÃ\u{ad}rez"), "Ramírez");
        assert_eq!(repair_mojibake("Ã\u{a0} la"), "à la");
        // nothing to repair, or broken beyond it: borrowed as is
        for s in [
            "Schätti",
            "Ålesund",
            "Å korniÄ k.",
            "Va^Zut",
            "Müller–Schmidt",
            "‘Gartenspaß’",
        ] {
            assert!(matches!(repair_mojibake(s), Cow::Borrowed(_)), "{s}");
        }
    }

    #[test]
    fn normalize_input_drops_invisibles_and_folds_spaces_and_fullwidth_forms() {
        assert_eq!(
            normalize_input("\u{feff}Abies\u{a0}alba Mi\u{200d}ll.\u{200b}"),
            "Abies alba Mill."
        );
        assert_eq!(normalize_input("（Tubangui，1928）"), "(Tubangui,1928)");
        assert_eq!(normalize_input("Ｍｉｌｌ．"), "Mill.");
        assert_eq!(normalize_input("Za\u{301}gors\u{30c}ek"), "Zágoršek");
        assert!(matches!(normalize_input("Abies alba L."), Cow::Borrowed(_)));
        // the soft hyphen in the mojibake for `í` is repaired with it, stands for a hyphen before a
        // capital and is dropped elsewhere
        assert_eq!(normalize_input("Ort\u{c3}\u{ad}z"), "Ortíz");
        assert_eq!(normalize_input("Miranda\u{ad}Ribeiro"), "Miranda-Ribeiro");
        assert_eq!(normalize_input("novae\u{ad}zelandiae"), "novaezelandiae");
        assert_eq!(normalize_input("D.\u{ad}Hawksw."), "D.Hawksw.");
    }

    #[test]
    fn normalize_spaces_folds_unicode_space_separators_only() {
        assert_eq!(
            normalize_spaces("Abies\u{a0}alba\u{202f}L.\u{3000}x"),
            "Abies alba L. x"
        );
        assert!(matches!(
            normalize_spaces("Abies alba\tL."),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn folds_curly_double_quotes_to_ascii_double_quote() {
        assert_eq!(normalize_quotes("\u{201C}Aus bus\u{201D}"), "\"Aus bus\"");
    }

    #[test]
    fn folds_backtick_acute_and_fullwidth_apostrophe_variants() {
        assert_eq!(normalize_quotes("\u{0060}"), "'");
        assert_eq!(normalize_quotes("\u{00B4}"), "'");
        assert_eq!(normalize_quotes("\u{FF07}"), "'");
    }

    #[test]
    fn folds_low9_and_prime_double_quote_variants() {
        assert_eq!(normalize_quotes("\u{201E}Aus\u{201F}"), "\"Aus\"");
        assert_eq!(normalize_quotes("\u{2033}"), "\"");
    }

    #[test]
    fn leaves_plain_ascii_and_already_normalised_quotes_untouched() {
        assert_eq!(normalize_quotes("O'Brien"), "O'Brien");
        assert_eq!(normalize_quotes("\"Aus bus\" Smith"), "\"Aus bus\" Smith");
        assert_eq!(normalize_quotes("Abies alba Mill."), "Abies alba Mill.");
    }

    #[test]
    fn java_trim_strips_only_up_to_u0020() {
        assert_eq!(java_trim("  x\t"), "x"); // ASCII space + tab (<=0x20) stripped
        assert_eq!(java_trim("\n x \r"), "x"); // newline/CR stripped
        assert_eq!(java_trim("\u{00A0}x\u{00A0}"), "\u{00A0}x\u{00A0}"); // NBSP (>0x20) NOT stripped
        assert_eq!(java_trim("\u{00A0}"), "\u{00A0}"); // NBSP-only stays non-empty, matching Java
    }
}

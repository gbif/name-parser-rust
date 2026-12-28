// SPDX-License-Identifier: Apache-2.0

//! Java `org.gbif.nameparser.pipeline.AuthorshipParser` (817 lines) — parses the
//! authorship section of a tokenised name into a basionym [`Authorship`] + a combination
//! [`Authorship`], plus a sanctioning author and a couple of parse-quality flags. Entirely
//! regex-free: pure `TokenKind` dispatch, `&str`/`char` tests, and two small fixed-string
//! membership sets ([`AUTHOR_SUFFIXES`], [`GENERATIONAL_SUFFIXES`]).
//!
//! [`parse_name`] runs in three phases over `tokens[from..]` (`from` is the authorship-section
//! boundary found by `AuthorshipSplit`, Phase 1 Slice 3):
//!   - **Phase A** — a leading `(...)` is a basionym candidate. [`find_close`] finds the
//!     matching close paren (a plain depth counter). Inside the parens, a top-level colon
//!     ([`find_last_colon`], paren/bracket-depth-aware) separates a basionym sanctioning
//!     author, kept on the basionym authorship when it is Fries or Persoon (`"(Wulfen : Fr.)
//!     Schum."`; Java dropped it).
//!     [`has_upper_word`] then gates whether this is really a
//!     basionym at all: a `(...)` containing no upper-case WORD (e.g. a malformed
//!     `"(ilic)"`) is NOT a basionym — it is parked as `unparsed_from`/`unparsed_text` and
//!     skipped over.
//!   - **Phase B** — the remaining span is the combination. A top-level trailing colon
//!     splits off a sanctioning author (`"Boletus versicolor L. : Fr."` →
//!     `sanctioning_author = Some("Fr.")`, also on the combination authorship; combination span
//!     truncated before the colon); a year after it is the combination's.
//!     Whatever remains (with or without a sanctioning author extracted) is parsed as the
//!     combination authors; the whole trailing span is consumed (`i` set to `tokens.len()`
//!     unconditionally) — nothing after the combination span is ever unparsed.
//!   - **Phase C** — a final `if i < n` catch-all that would record any remainder as
//!     unparsed. **This is unreachable given Phase B's unconditional `i = n`** (confirmed
//!     by exhaustive case analysis of every path through `parse`, and the Java source's own
//!     comment at that point already says as much: "nothing is unparsed afterwards").
//!     Ported verbatim anyway (branch-for-branch fidelity; it costs nothing and Rust proves
//!     it dead via a coverage-style regression test below rather than by deleting it).
//!
//! [`parse_authors`] is the 14-case token walk that actually builds author strings within
//! one span (basionym or combination), handling years (incl. bracketed/second-plain
//! imprint years and year ranges), `ex`-author splitting, separators, particles, the
//! surname/initials inversion (with its generational-suffix and "forename M.Surname"
//! carve-outs), suffix gluing, apostrophes, mid-initial hyphens and slashes. Its trailing
//! post-processing ([`invert_all`]/[`invert_author`]/[`format_initials`]) re-orders
//! "Surname, Initials"-shaped strings into the canonical "Initials.Surname" form.
//!
//! ## Quirks preserved verbatim (do not "fix" — see the plan's Global Constraints 1–6)
//! 1. `COMMA`'s three lookahead branches (comma+year / comma+capitalised-or-particle-word /
//!    anything else) all currently execute the identical `flush(); i++; continue;` — the
//!    classification is vestigial. Preserved as three branches, not collapsed.
//! 2. [`AUTHOR_SUFFIXES`] membership is checked **case-sensitively** in the post-surname
//!    chaining sub-loop (an uppercase "F" there is an initial, not the filius suffix) but
//!    **case-insensitively** in the standalone-after-separator branch.
//! 3. [`GENERATIONAL_SUFFIXES`] excludes bare `I`/`V`/`X` — those are genuine author
//!    initials, not generation-suffix Roman numerals. Deliberate divergence (#22): an
//!    undotted `I` is kept as the generation after an author with leading initials
//!    (`G. B. Sowerby I`) or in a team that also carries a later generation. Deliberate
//!    divergence too: a generation behind surname-first initials stays behind the surname
//!    (`Sowerby G.B. II` → `G.B.Sowerby II`, where Java gave `I.I.G.B.Sowerby`).
//! 4. A bracketed `[YYYY]` is the *imprint* year next to a plain year (`Storr, 1970 [1969]`);
//!    alone it is the year itself, established from external evidence (the cataloguers'
//!    convention: `Hübner, [1806]`) — Java made it the imprint year with no year at all. A second
//!    *plain* year is the imprint year; quotation marks around it and the `imprint`/`not` of
//!    ICZN Recommendation 22A.2.3 (`(Peters, 1876 (imprint 1877))`) are no authors. A
//!    year range (`NUMBER "-"|"/" NUMBER`) keeps only the first year and sets
//!    [`AuthState::year_range`].
//! 5. The surname-first "**M** Balsamo"-style inversion only fires when a real surname
//!    (not just particles) is already in the buffer — [`ends_with_particle_only`] guards
//!    this, so `"H.da C." + "Monteiro"` stays a single chained author, not an inversion.
//!    **The Java inline comment on this branch is stale relative to the actual code**: it
//!    claims an isolated undotted trailing initial ("Zhang F" at end-of-segment or before a
//!    separator) keeps the CJK surname-first form, but `middle_initial_surname_follows`
//!    requires having consumed at least one `DOT` after the initials token (`j > i + 1`) —
//!    an undotted token never satisfies that, so the flip fires unconditionally whenever a
//!    real surname precedes it, comment notwithstanding. Verified against
//!    `NameParserImplTest` (`"... Zhang F & Pan Z-X in Zhang, F, ..., 2016"` →
//!    `combAuthors(..., "F.Zhang", "Z-X.Pan")` — "F" is immediately followed by "&", a
//!    separator, and still flips) and against the Java repo's `CLAUDE.md` authorship-
//!    conventions note, which documents the flipping behaviour directly. Ported to match
//!    the verified *behaviour*. Deliberate divergence (#24): a dotted initial takes the rest
//!    of its run (`Sars G.O.` → `G.O.Sars`, where Java gave `O.G.Sars`), and the
//!    middle-initial check looks past the whole run (`Roy G.O. Taylor` stays one author).
//!    Further divergences: the run carries on through a particle (`Sowerby J. de C.` →
//!    `J.de C.Sowerby`, #26) and takes a spaced, undotted last initial that ends the author
//!    (`Sars G. O,` → `G.O.Sars`, #27), and a particle surname after the initials counts
//!    as the surname of a forename-first author (`Gosewijn W.J. van Niewenhuizen`, #25).
//! 6. `format_initials` keeps a dot-per-letter and the input case of a hyphenated
//!    lower-case follow-up for dotted input (`"Y.-j."` stays `"Y.-j."`), but upper-cases a
//!    dot-less CJK-style hyphenated pair and adds a single trailing dot (`"Z-X"` →
//!    `"Z-X."`).
//!
//! `invert_author` and `normalise_author_case` are package-private (widened visibility) in
//! Java; neither has any caller outside `AuthorshipParser` in this port, so both stay
//! private here.

use crate::model::Authorship;
use crate::pipeline::cjk_names::{self, GivenName};
use crate::pipeline::double_surnames;
use crate::pipeline::rank_markers;
use crate::token::{is_particle, Token, TokenKind};

/// Java `AuthorshipParser.AUTHOR_SUFFIXES` — tokens that are filius/junior/etc.
/// abbreviations gluing onto the previous author. Checked case-sensitively in the
/// post-surname chaining sub-loop of [`parse_authors`] and case-insensitively in the
/// standalone-after-separator branch (Quirk 2 above) — the same 14-entry set both times.
const AUTHOR_SUFFIXES: &[&str] = &[
    "f", "fil", "filius", "j", "jr", "junior", "jun", "sr", "senior", "sen", "ms", "ined", "Bis",
    "bis",
];

/// Java `AuthorshipParser.GENERATIONAL_SUFFIXES` — Roman-numeral generational suffixes on a
/// surname ("Loeblich III" = Loeblich the third). Kept verbatim (upper-case) behind the
/// surname, never read as the initials "I.I.I.". Single letters (I/V/X) are deliberately
/// excluded — those are author initials, not suffixes — except for the `I` that
/// [`parse_authors`] can tell is a generation (#22).
const GENERATIONAL_SUFFIXES: &[&str] = &["II", "III", "IV", "VI", "VII", "VIII", "IX"];

/// Spellings of the anonymous author, compared case-insensitively and without a trailing dot:
/// "Anon.", "anon.", "Anonymous", "Anonymus", "Anonyme", "Anonym", "Anonymi". Alone in an author
/// slot they are [`Authorship::anonymous`], not an author.
const ANON_WORDS: &[&str] = &[
    "anon",
    "anonymous",
    "anonymus",
    "anonyme",
    "anonym",
    "anonymi",
];

/// Capitalised words that open a note, an annotation or a manuscript marker, never an author,
/// inside square brackets ("[Orth. error]", "[Sensu Smith]", "[M. Sars MS]").
const BRACKET_NOTE_WORDS: &[&str] = &[
    "auct",
    "auctt",
    "auctorum",
    "hort",
    "sensu",
    "non",
    "nec",
    "not",
    "sec",
    "emend",
    "fide",
    "orth",
    "nom",
    "comb",
    "sic",
    "corrig",
    "error",
    "lapsus",
    "misspelling",
    "ms",
    "msc",
    "ined",
];

/// Java `AuthorshipParser.AuthState` (package-private nested class). All fields were
/// package-private in Java; kept `pub` here (the enclosing struct is already capped at
/// `pub(crate)`, so this changes nothing about actual visibility, matching the interface
/// contract this type was specified against).
#[derive(Debug, Clone)]
pub(crate) struct AuthState {
    pub combination: Authorship,
    pub basionym: Authorship,
    pub basionym_present: bool,
    pub year_range: bool,
    /// True when the combination's year follows a comma ("Smith, 1900"), the zoological style.
    pub combination_year_after_comma: bool,
    /// The bacteriologists' revived name, "(ex Choukévitch 1911) Nakamura 1984" (ICNP Rule 28a): a
    /// leading bracket of dated ex-authors, which only the prokaryote code uses.
    pub revived_name: bool,
    /// Java `int unparsedFrom = -1;` — kept as a sentinel `i32`, matching the established
    /// convention for this exact shape of field elsewhere in the port (see
    /// `ParseContext::mid_author_from`/`mid_author_to`).
    pub unparsed_from: i32,
    pub unparsed_text: Option<String>,
}

impl Default for AuthState {
    fn default() -> Self {
        AuthState {
            combination: Authorship::default(),
            basionym: Authorship::default(),
            basionym_present: false,
            year_range: false,
            combination_year_after_comma: false,
            revived_name: false,
            unparsed_from: -1,
            unparsed_text: None,
        }
    }
}

/// Java `AuthorshipParser.parse(List<Token> tokens, int from)` (`AuthorshipParser.java:48-109`).
/// See the module doc comment for the phase A/B/C walkthrough.
pub(crate) fn parse(tokens: &[Token], from: usize) -> AuthState {
    // no hybrid sign stands in an authorship: a lone "X" is an initial ("Zhang Y & Li X")
    let is_x = |t: &Token| t.kind == TokenKind::HybridMark && t.text == "X";
    if tokens[from.min(tokens.len())..].iter().any(is_x) {
        let mut tokens = tokens.to_vec();
        for t in tokens[from..].iter_mut().filter(|t| is_x(t)) {
            t.kind = TokenKind::Word;
        }
        return parse(&tokens, from);
    }
    let mut s = AuthState::default();
    let mut i = from;
    let n = tokens.len();

    // A leading bracket opening with "ex" holds no basionym but the combination's ex-authors: the
    // revived bacterial name "(ex Choukévitch 1911) Nakamura 1984", "(ex Torr.) Shinners". The
    // year of the earlier proposal has no place in the model and is dropped.
    let mut leading_ex: Option<Authorship> = None;
    if let Some((inner_from, inner_end, close)) = bracketed_ex(tokens, i, n) {
        let mut inner = Authorship::default();
        parse_authors(tokens, inner_from, inner_end, &mut inner);
        s.revived_name = inner.year.is_some();
        leading_ex = Some(inner);
        i = close + 1;
    }

    // Phase A: leading "(...)" basionym candidate.
    if i < n && tokens[i].kind == TokenKind::OpenParen {
        if let Some(close) = find_close(tokens, i) {
            // Inside the basionym brackets, a colon also separates the original author
            // from the sanctioning author ("(Wulfen : Fr.)"), kept on the basionym authorship
            // when it is Fries or Persoon — Java dropped it. Anything else after the colon is
            // dropped as before ("(Baba 1949: Burn 1962)" is no sanctioning).
            let bas_from = i + 1;
            let mut bas_end = close;
            let mut bas_sanctioning = None;
            if let Some(bas_colon) = find_last_colon(tokens, bas_from, bas_end) {
                if bas_colon > bas_from {
                    let mut sb = String::new();
                    append_author_words(tokens, bas_colon + 1, close, &mut sb);
                    bas_sanctioning = sanctioning_author(&sb).map(str::to_string);
                    bas_end = bas_colon;
                }
            }
            // Reject a basionym made up of only lowercase tokens (no real surname).
            // "(ilic)" is malformed — capture it as unparsed instead. An anonymous author
            // ("(anon.)", "(anon., 1830)") is a basionym all the same.
            if has_upper_word(tokens, bas_from, bas_end) || has_anon_word(tokens, bas_from, bas_end)
            {
                let yr = parse_authors(tokens, bas_from, bas_end, &mut s.basionym);
                s.year_range |= yr;
                s.basionym_present = true;
                s.basionym.sanctioning_author = bas_sanctioning;
                take_sanctioning_year(&tokens[bas_end..close], &mut s.basionym);
            } else {
                // Park the whole "(...)" span as unparsed and skip past it.
                s.unparsed_from = i as i32;
                s.unparsed_text = Some(unparsed_text(&tokens[i..=close]));
            }
            i = close + 1;
        } else if let Some((bas_from, bas_end)) = unclosed_basionym(tokens, i) {
            let yr = parse_authors(tokens, bas_from, bas_end, &mut s.basionym);
            s.year_range |= yr;
            s.basionym_present = true;
            i = bas_end;
        }
    }

    // Phase B: whatever remains is the combination (+ optional trailing sanctioning author).
    if i < n {
        let comb_from = i;
        let mut comb_end = n;
        let mut comb_sanctioning = None;
        let mut colon_tail = None;
        // pull out a colon + sanctioning author at the end of the combination span. Fries or
        // Persoon only (ICN Art. 15): anything else after the colon, a page and its note ("Günther,
        // 1875: 231 (fide Smith, 1943)") or a strain ("HIV-1 M:CRF02_AG"), is left unparsed.
        if let Some(colon) = find_last_colon(tokens, comb_from, comb_end) {
            if colon > comb_from {
                let mut sb = String::new();
                append_author_words(tokens, colon + 1, comb_end, &mut sb);
                if let Some(sanctioning) = sanctioning_author(&sb) {
                    comb_sanctioning = Some(sanctioning.to_string());
                    comb_end = colon;
                } else if !sb.is_empty() {
                    colon_tail = Some(colon + 1);
                    comb_end = colon;
                }
            }
        }
        // A lower-case word that no author carries ends the authorship: the rest is left unparsed
        // ("Loranthus incanus Schumach. & Thonn. sessilis Sprague", "(L. f.) typica Rosent").
        let mut sanctioning_from = comb_end;
        if s.unparsed_from < 0 {
            if let Some(k) = sentence_after_authorship(tokens, comb_from, comb_end)
                .or_else(|| stray_lower_word(tokens, comb_from, comb_end, s.basionym_present))
            {
                s.unparsed_from = k as i32;
                s.unparsed_text = Some(spaced_text(&tokens[k..n]));
                comb_end = k;
                comb_sanctioning = None;
                sanctioning_from = n;
            } else if let Some(tail) = colon_tail {
                s.unparsed_from = tail as i32;
                s.unparsed_text = Some(spaced_text(&tokens[tail..n]));
            } else if let Some(k) = trailing_short_number(tokens, comb_from, comb_end) {
                s.unparsed_from = k as i32;
                s.unparsed_text = Some(spaced_text(&tokens[k..n]));
                comb_end = k;
                sanctioning_from = n;
            }
        }
        let yr = parse_authors(tokens, comb_from, comb_end, &mut s.combination);
        s.year_range |= yr;
        s.combination_year_after_comma = (comb_from..comb_end)
            .find(|&k| is_year(&tokens[k]))
            .is_some_and(|k| k > comb_from && tokens[k - 1].kind == TokenKind::Comma);
        s.combination.sanctioning_author = comb_sanctioning;
        take_sanctioning_year(&tokens[sanctioning_from..n], &mut s.combination);
        // Whether or not a sanctioning author was extracted, the entire trailing span
        // belongs to combination + sanctioning; nothing is unparsed afterwards.
        i = n;
    }

    // Phase C: catch-all for any remainder. Unreachable in practice — Phase B above
    // unconditionally sets `i = n` whenever it runs at all, and it runs whenever `i < n`
    // going in; so by this point `i == n` on every path. Ported verbatim regardless (see
    // the module doc comment) rather than dropped as "dead code".
    if i < n {
        s.unparsed_from = i as i32;
        s.unparsed_text = Some(unparsed_text(&tokens[i..n]));
    }
    if let Some(mut ex) = leading_ex {
        if s.combination.authors.is_empty() && !s.combination.anonymous {
            // nobody published it after them ("(ex Wang et al. 2025)"): they are the authors
            s.combination.authors = ex.authors;
            s.combination.year = s.combination.year.take().or(ex.year);
        } else {
            ex.authors.append(&mut s.combination.ex_authors);
            s.combination.ex_authors = ex.authors;
        }
    }
    s
}

/// Lower-case words an author citation carries besides the particles and [`AUTHOR_SUFFIXES`]:
/// connectors, particles the table lacks ("ver Steeg"), brothers, manuscript and herbarium marks.
const LOWER_AUTHOR_WORDS: &[&str] = &[
    "ex", "et", "and", "und", "den", "dem", "ver", "fils", "fratr", "frat", "fratt", "mss", "msc",
    "mscr", "hort", "apud", "litt", "herb", "sched",
];

/// A lower-case word an author citation carries: a particle, a filius or other suffix, a connector,
/// a manuscript or herbarium mark, an anonymous author.
pub(crate) fn is_lower_author_word(w: &str) -> bool {
    is_particle(w)
        || AUTHOR_SUFFIXES.contains(&w)
        || LOWER_AUTHOR_WORDS.contains(&w)
        || ANON_WORDS.contains(&w)
}

/// The first lower-case word of the combination span `tokens[from..to)` that no author carries — a
/// misplaced epithet ("Schumach. & Thonn. sessilis Sprague"), an English phrase, a note — once an
/// author has been read (`after_author`: a basionym came before the span). Only a whole word of
/// three or more lower-case letters outside any bracket, after a dot, comma, ampersand, bracket or
/// year, counts: a shorter one is an initial or a particle, and a fragment glued to its neighbour
/// is a broken character (`KÃ¼tzing`).
fn stray_lower_word(tokens: &[Token], from: usize, to: usize, after_author: bool) -> Option<usize> {
    let mut depth = 0i32;
    // A comma straight after the name ends it as an author would (#118): what follows in lower
    // case is a note — a population, a morph, a breed ("Columba livia, domesticated populations",
    // "Buteo buteo, dark morph") — unless it is an author team written all in lower case.
    let comma_led = !after_author
        && tokens.get(from).is_some_and(|t| t.kind == TokenKind::Comma)
        && !lower_author_team(tokens, from + 1, to);
    let mut seen_author = after_author || comma_led;
    let mut seen_upper = false;
    for k in from..to {
        let t = &tokens[k];
        match t.kind {
            TokenKind::OpenParen | TokenKind::OpenBracket => depth += 1,
            TokenKind::CloseParen | TokenKind::CloseBracket => depth -= 1,
            _ => {}
        }
        if depth != 0 || t.kind != TokenKind::Word {
            continue;
        }
        if starts_upper(&t.text) {
            seen_author = true;
            seen_upper = true;
            continue;
        }
        // the whole tail after such a comma, a lone "f." in front of the stray word included
        let stray = |k: usize| {
            Some(if comma_led && !seen_upper {
                from + 1
            } else {
                k
            })
        };
        // Right after another word it is a surname's tail: a lower-cased one ("De man") or one cut
        // by a broken character ("Hal csy" for Halácsy).
        let after_word = k > from && tokens[k - 1].kind == TokenKind::Word;
        let glued_before = k > 0 && tokens[k - 1].end == t.start;
        let glued_after = tokens.get(k + 1).is_some_and(|nx| {
            nx.start == t.end && matches!(nx.kind, TokenKind::Word | TokenKind::Other)
        });
        let w = t.text.as_str();
        // "of" before a lower-case word is English, no author's particle: "Natica of nidus",
        // "Nassellarid genera of uncertain affinities" — "Trustees of the British Museum" stays
        let next_lower = tokens.get(k + 1).filter(|nx| {
            k + 1 < to
                && nx.kind == TokenKind::Word
                && nx.text.chars().count() >= 3
                && nx.text.chars().all(|c| c.is_lowercase())
                && !is_particle(&nx.text)
                && nx.text != "the"
        });
        if w == "of" && next_lower.is_some() {
            return Some(k);
        }
        // a rank marker in the authorship, after an author too: "Reeve var of cornea Linn"
        if seen_author
            && !glued_before
            && w.chars().count() >= 3
            && rank_markers::match_infraspecific(w).is_some()
        {
            return stray(k);
        }
        // the last author of a team, written in lower case: "Kükenthal & gorzawsky, 1908" (#151)
        let last_author = k > from
            && (tokens[k - 1].kind == TokenKind::Ampersand
                || (tokens[k - 1].kind == TokenKind::Word
                    && matches!(tokens[k - 1].text.as_str(), "and" | "et")))
            && match tokens.get(k + 1) {
                Some(nx) if nx.kind == TokenKind::Comma => tokens.get(k + 2).is_some_and(is_year),
                Some(nx) => is_year(nx),
                None => false,
            };
        if seen_author
            && !after_word
            && !glued_before
            && !glued_after
            && !last_author
            && w.chars().count() >= 3
            && w.chars().all(|c| c.is_alphabetic() && c.is_lowercase())
            && !is_lower_author_word(w)
        {
            return stray(k);
        }
    }
    None
}

/// `tokens[from..to)` is an author team written all in lower case, held together by an ampersand
/// or a year: "gu, wang & zheng, 2010", "wang et li, 2022" — not "dark morph" or "scoticus et
/// hibernicus".
fn lower_author_team(tokens: &[Token], from: usize, to: usize) -> bool {
    let span = &tokens[from.min(to)..to];
    span.iter()
        .any(|t| t.kind == TokenKind::Ampersand || is_year(t))
        && span.iter().all(|t| match t.kind {
            TokenKind::Word => !t.text.chars().any(char::is_uppercase),
            TokenKind::Comma | TokenKind::Dot | TokenKind::Ampersand => true,
            _ => is_year(t),
        })
}

/// Where a new sentence or name starts in the combination span `tokens[from..to)`: at a leading "&",
/// after the dot ending a
/// year ("Barnes & McDunnough 1913. Next sentence", "Mello-Leitão 1918. Rev. Soc. Brasil. Sci."),
/// or after the dot ending the epithet when prose follows, a capitalised word and a lower-case one
/// ("Negalasa fumalis. Next sentence", not "Sphagnum contortulum. H. Crum, 1991"). What follows is
/// a reference or prose, no author.
fn sentence_after_authorship(tokens: &[Token], from: usize, to: usize) -> Option<usize> {
    let word_at = |k: usize| k < to && tokens[k].kind == TokenKind::Word;
    // an "&" leading the span before a genus and its epithet joins another name: "Mesalia zinkeni
    // (Dunker 1851) & Promathildia turritella (Dunker 1851)", "Acanthopagrus butcheri & A. australis"
    let lower_word_at = |k: usize| {
        word_at(k)
            && tokens[k].text.chars().all(|c| c.is_lowercase())
            && !is_particle(&tokens[k].text)
    };
    let name_after_ampersand = tokens[from].kind == TokenKind::Ampersand
        && word_at(from + 1)
        && starts_upper(&tokens[from + 1].text)
        && (lower_word_at(from + 2)
            || (from + 2 < to
                && tokens[from + 2].kind == TokenKind::Dot
                && lower_word_at(from + 3)));
    if name_after_ampersand {
        return Some(from);
    }
    let epithet_before = from > 0 && {
        let w = tokens[from - 1].text.as_str();
        tokens[from - 1].kind == TokenKind::Word
            && w.chars().count() >= 5
            && w.chars().all(|c| c.is_lowercase())
            && rank_markers::match_infraspecific_allow_notho(w).is_none()
            && rank_markers::match_infrageneric_allow_notho(w).is_none()
    };
    let prose_after = word_at(from + 1)
        && starts_upper(&tokens[from + 1].text)
        && contains_lower(&tokens[from + 1].text)
        && word_at(from + 2)
        && tokens[from + 2].text.chars().all(|c| c.is_lowercase())
        && !is_particle(&tokens[from + 2].text)
        && !LOWER_AUTHOR_WORDS.contains(&tokens[from + 2].text.as_str());
    if tokens[from].kind == TokenKind::Dot && epithet_before && prose_after {
        return Some(from + 1);
    }
    let mut depth = 0i32;
    for k in from..to {
        match tokens[k].kind {
            TokenKind::OpenParen | TokenKind::OpenBracket => depth += 1,
            TokenKind::CloseParen | TokenKind::CloseBracket => depth -= 1,
            _ => {}
        }
        // a dot or a semicolon after a year: another sentence or another citation ("Baird and
        // Girard, 1852; H.B. Shaffer et al., 2004")
        if depth == 0
            && is_year(&tokens[k])
            && tokens[k].text.chars().count() == 4
            && k + 1 < to
            && matches!(tokens[k + 1].kind, TokenKind::Dot | TokenKind::Semicolon)
            && word_at(k + 2)
        {
            return Some(k + 2);
        }
    }
    None
}

/// The basionym of a bracket opened at `tokens[open]` but never closed, as `(from, end)`, where the
/// string shows where it ends: after its year (`( Dejean, 1831 Mill.`) or after a filius
/// (`( (L. f. Klatt`), with the combination author following straight on. Java read the whole
/// span as one combination authorship (`Dejean, Mill.`, `L.f.Klatt`). Without such an end the
/// bracket is left as it was.
fn unclosed_basionym(tokens: &[Token], open: usize) -> Option<(usize, usize)> {
    let mut from = open + 1;
    while from < tokens.len() && tokens[from].kind == TokenKind::OpenParen {
        from += 1;
    }
    if tokens[from..]
        .iter()
        .any(|t| t.kind == TokenKind::CloseParen)
    {
        return None;
    }
    let surname_at = |k: usize| {
        tokens
            .get(k)
            .is_some_and(|t| t.kind == TokenKind::Word && starts_upper(&t.text))
    };
    (from..tokens.len()).find_map(|k| {
        let t = &tokens[k];
        // or nothing at all, the end of the string lost: "(Malloch, 1920"
        if is_year(t) && k > from && (k + 1 == tokens.len() || surname_at(k + 1)) {
            return Some((from, k + 1));
        }
        let filius = t.kind == TokenKind::Word
            && AUTHOR_SUFFIXES.contains(&t.text.as_str())
            && k > from
            && tokens.get(k + 1).is_some_and(|d| d.kind == TokenKind::Dot)
            && surname_at(k + 2)
            && contains_lower(&tokens[k + 2].text);
        filius.then_some((from, k + 2))
    })
}

/// Java `AuthorshipParser.findLastColon(List<Token>, int, int)`. Depth-aware over both
/// paren and bracket nesting; `None` where Java returns `-1`.
fn find_last_colon(tokens: &[Token], from: usize, to: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut last = None;
    for (j, tok) in tokens.iter().enumerate().take(to).skip(from) {
        match tok.kind {
            TokenKind::OpenParen | TokenKind::OpenBracket => depth += 1,
            TokenKind::CloseParen | TokenKind::CloseBracket => depth -= 1,
            TokenKind::Colon if depth == 0 => last = Some(j),
            _ => {}
        }
    }
    last
}

/// Java `AuthorshipParser.findClose(List<Token>, int)`. Plain paren-depth counter (brackets
/// are not tracked here, unlike [`find_last_colon`]); `None` where Java returns `-1`.
fn find_close(tokens: &[Token], open_idx: usize) -> Option<usize> {
    let mut depth = 1i32;
    for (j, tok) in tokens.iter().enumerate().skip(open_idx + 1) {
        match tok.kind {
            TokenKind::OpenParen => depth += 1,
            TokenKind::CloseParen => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
    }
    None
}

/// A bracket opening with "ex": "(ex Kirby MS)", "(? ex Dej. MS)", "(ex. Sol.)", "(ex Choukévitch
/// 1911)". The authors in it proposed the name and someone else published it — the ex-authors,
/// as in "Kirby ex Stephens": "Stephens (ex Kirby MS) 1828", the bacteriologists' revived name
/// "(ex Choukévitch 1911) Nakamura 1984" (ICNP Rule 28a). Returns `(inner_from, inner_end, close)`:
/// the span of its authors, without a closing manuscript mark ("MS", which "ex" already says), and
/// the closing bracket, which must lie before `to`.
fn bracketed_ex(tokens: &[Token], open: usize, to: usize) -> Option<(usize, usize, usize)> {
    if tokens.get(open)?.kind != TokenKind::OpenParen {
        return None;
    }
    let mut k = open + 1;
    if tokens
        .get(k)
        .is_some_and(|t| t.kind == TokenKind::Other && t.text == "?")
    {
        k += 1;
    }
    if !tokens
        .get(k)
        .is_some_and(|t| t.kind == TokenKind::Word && t.text == "ex")
    {
        return None;
    }
    k += 1;
    if tokens.get(k).is_some_and(|t| t.kind == TokenKind::Dot) {
        k += 1;
    }
    let close = find_close(tokens, open).filter(|&c| c < to)?;
    let is_ms =
        |t: &Token| t.kind == TokenKind::Word && matches!(t.text.as_str(), "MS" | "ms" | "Ms");
    let mut end = close;
    if end > k + 1 && tokens[end - 1].kind == TokenKind::Dot && is_ms(&tokens[end - 2]) {
        end -= 2;
    } else if end > k && is_ms(&tokens[end - 1]) {
        end -= 1;
    }
    if end > k && tokens[end - 1].kind == TokenKind::Comma {
        end -= 1;
    }
    // authors, not a host it was isolated from ("(ex Procavia capensis)") nor a former family
    // ("(ex Chenopodiaceae)")
    let no_author = tokens[k..end].iter().any(|t| {
        t.kind == TokenKind::Word
            && ((t.text.chars().count() > 3
                && t.text.chars().all(char::is_lowercase)
                && !is_lower_author_word(&t.text))
                || t.text.ends_with("aceae")
                || t.text.ends_with("idae"))
    });
    (end > k && !no_author && has_upper_word(tokens, k, end)).then_some((k, end, close))
}

/// Java `AuthorshipParser.parseAuthors(List<Token>, int, int, Authorship, AuthState)`.
/// The `AuthState state` parameter is accepted but never read anywhere in the Java method
/// body (verified against the source) — dropped here rather than carried as an unused Rust
/// parameter; this is a zero-behaviour-change omission, not a port gap.
///
/// Parses the author list within `tokens[from..to)`, populating `into`. Handles `ex`
/// splitting (ex authors come before main authors). A second 4-digit year encountered after
/// the first, or a bracketed year next to a plain one, becomes `into`'s imprint year, sitting next
/// to its publication year on the [`Authorship`]; a bracketed year on its own is the year. Returns `true` if a year range was detected
/// (e.g. "1845-1847", "1987-92").
fn parse_authors(tokens: &[Token], from: usize, to: usize, into: &mut Authorship) -> bool {
    let mut authors: Vec<String> = Vec::new();
    let mut ex_authors: Option<Vec<String>> = None;
    // Indices into `authors` of the authors that follow an `&` / `and` / `et` / `y` / `;`, which
    // [`invert_all`] joins to the author before them only as a comma-lost `Lea & A.M.` (#21).
    let mut after_separator: Vec<usize> = Vec::new();
    let mut ex_after_separator: Vec<usize> = Vec::new();
    let mut cur = String::new();
    // inside the run of all-capital particles that opens an author ("VAN DER WULP")
    let mut particle_run = false;
    let mut year_range = false;
    let mut bracketed_year: Option<String> = None;
    let mut i = from;
    // A later generation in the same team (`Sowerby I & Sowerby II`) tells that a trailing `I`
    // is a generation too (#22).
    let team_has_generation = tokens[from..to].windows(2).any(|w| {
        w[0].kind == TokenKind::Word
            && contains_lower(&w[0].text)
            && w[1].kind == TokenKind::Word
            && starts_upper(&w[1].text)
            && GENERATIONAL_SUFFIXES.contains(&w[1].text.to_uppercase().as_str())
    });
    let brackets = BracketedAuthors::read(tokens, from, to);
    let shouted_team = is_shouted_team(&tokens[from..to]);

    while i < to {
        // "Stephens (ex Kirby MS) 1828": the bracket names the ex-author whose manuscript name the
        // author before it published; that author stays the author
        if let Some((inner_from, inner_end, close)) = bracketed_ex(tokens, i, to) {
            flush(&mut cur, &mut authors);
            let mut inner = Authorship::default();
            parse_authors(tokens, inner_from, inner_end, &mut inner);
            ex_authors
                .get_or_insert_with(Vec::new)
                .extend(inner.authors);
            i = close + 1;
            continue;
        }
        // "Anonymous [Bennett]": the anonymous word gives way to the attributed authors
        if brackets.skip.is_some_and(|(start, _)| i == start) {
            i = brackets.skip.expect("just checked").1;
            continue;
        }
        // "[Tourn.] L.": the pre-starting-point author ends where the bracket closes
        if brackets.ex_at == Some(i) {
            start_ex_authors(
                &mut cur,
                &mut authors,
                &mut ex_authors,
                &mut after_separator,
                &mut ex_after_separator,
            );
            i += 1;
            continue;
        }
        let t = &tokens[i];

        // year
        if t.kind == TokenKind::Number && (3..=4).contains(&t.text.chars().count()) {
            flush(&mut cur, &mut authors);
            let mut year = t.text.clone();
            // Detect a bracketed year: "[YYYY]" / "[YYYY?]": the imprint year next to a plain
            // year, else the year itself (decided once the whole authorship is read).
            let in_brackets_initial = i > from && tokens[i - 1].kind == TokenKind::OpenBracket;
            i += 1;
            // Uncertain year: a trailing "?" is part of the year ("198?" → year="198?").
            if i < to && tokens[i].kind == TokenKind::Other && tokens[i].text == "?" {
                year.push('?');
                i += 1;
            }
            // "[1900a]": the letter that tells apart works of one year stays part of it
            if in_brackets_initial
                && is_glued_year_letter(tokens, i, to)
                && i + 1 < to
                && tokens[i + 1].kind == TokenKind::CloseBracket
            {
                year.push_str(&tokens[i].text);
                i += 1;
            }
            // Confirm we're still inside the brackets (close-bracket follows the year).
            let in_brackets =
                in_brackets_initial && i < to && tokens[i].kind == TokenKind::CloseBracket;
            if in_brackets {
                bracketed_year.get_or_insert(year);
                i += 1; // skip CLOSE_BRACKET
                continue;
            }
            // First year wins — imprint dates ("Linnaeus, 1898, 1897") keep the first
            // (the actual publication year); the second becomes this authorship's imprint year.
            if into.year.is_none() {
                into.year = Some(year);
            } else if into.imprint_year.is_none() {
                into.imprint_year = Some(year);
            }
            // Detect year range: NUMBER + OTHER("-" or "/") + NUMBER → keep first year only
            if i + 1 < to {
                let sep = &tokens[i];
                if sep.kind == TokenKind::Other && (sep.text == "-" || sep.text == "/") {
                    let nx = &tokens[i + 1];
                    if nx.kind == TokenKind::Number && (1..=4).contains(&nx.text.chars().count()) {
                        year_range = true;
                        i += 2;
                        // a bracketed range is established from external evidence too:
                        // "(Hübner, [1819-1822])"
                        if in_brackets_initial
                            && i < to
                            && tokens[i].kind == TokenKind::CloseBracket
                            && into.year.as_deref() == Some(tokens[i - 3].text.as_str())
                        {
                            into.bracketed_year = true;
                            i += 1;
                        }
                    }
                }
            }
            // A single letter glued to the year tells apart works of the same author(s) in the
            // same year ("Browne, 1961a", "Popov, 1926A") and stays part of it; spaced ("1935 h")
            // or followed by digits ("193k7", an OCR artefact) it is dropped.
            if i < to {
                let nx = &tokens[i];
                let glued = is_glued_year_letter(tokens, i, to);
                if glued
                    || (nx.kind == TokenKind::Word
                        && starts_lower(&nx.text)
                        && is_year_disambiguator(&nx.text))
                {
                    if glued {
                        for y in [&mut into.year, &mut into.imprint_year] {
                            if y.as_deref() == Some(tokens[i - 1].text.as_str()) {
                                y.as_mut().expect("just matched").push_str(&nx.text);
                                break;
                            }
                        }
                    }
                    i += 1;
                    // the letters of further works: "1900a, b", "1900a-c"
                    while glued
                        && i + 1 < to
                        && (tokens[i].kind == TokenKind::Comma
                            || (tokens[i].kind == TokenKind::Other && tokens[i].text == "-"))
                        && tokens[i + 1].kind == TokenKind::Word
                        && tokens[i + 1].text.chars().count() == 1
                        && starts_lower(&tokens[i + 1].text)
                        && tokens
                            .get(i + 2)
                            .is_none_or(|d| i + 2 >= to || d.kind != TokenKind::Dot)
                    {
                        i += 2;
                    }
                }
            }
            continue;
        }

        // "Sowerby 2nd": the generation in digits
        if t.kind == TokenKind::Number && contains_lower(&cur) {
            if let Some(generation) = ordinal_generation(tokens, i, to) {
                append_space(&mut cur);
                cur.push_str(generation);
                i += 2;
                continue;
            }
        }

        // "ca. 1900", "c. 1900": the year is an estimate, its qualifier no author
        if t.kind == TokenKind::Word && matches!(t.text.as_str(), "ca" | "c" | "circa") {
            let year_at =
                i + 1 + usize::from(tokens.get(i + 1).is_some_and(|d| d.kind == TokenKind::Dot));
            if year_at < to
                && tokens[year_at].kind == TokenKind::Number
                && tokens[year_at].text.chars().count() == 4
            {
                flush(&mut cur, &mut authors);
                i = year_at;
                continue;
            }
        }

        // "(Peters, 1876 (imprint 1877))", "(not 1877)": the keyword of an imprint year cited
        // after the actual year (ICZN Recommendation 22A.2.3) is no author; the year that follows
        // becomes the imprint year like any second year.
        if t.kind == TokenKind::Word
            && (t.text.eq_ignore_ascii_case("imprint") || t.text.eq_ignore_ascii_case("not"))
            && into.year.is_some()
            && i > from
            && matches!(
                tokens[i - 1].kind,
                TokenKind::OpenParen | TokenKind::OpenBracket
            )
            && i + 1 < to
            && tokens[i + 1].kind == TokenKind::Number
            && tokens[i + 1].text.chars().count() == 4
        {
            i += 1;
            continue;
        }

        // "Carpenter MS, Dall", "Arn. ms., Grunow": the name of a manuscript, published by the
        // author after the comma — an ex citation
        if let Some(len) = manuscript_ex_at(tokens, i, to) {
            start_ex_authors(
                &mut cur,
                &mut authors,
                &mut ex_authors,
                &mut after_separator,
                &mut ex_after_separator,
            );
            i += len;
            continue;
        }

        // ex separator
        if t.kind == TokenKind::Word && t.text == "ex" {
            start_ex_authors(
                &mut cur,
                &mut authors,
                &mut ex_authors,
                &mut after_separator,
                &mut ex_after_separator,
            );
            i += 1;
            continue;
        }

        // a y joining the two surnames of one person: "Bolívar y Pieltain", "Dus. y Alon."
        if t.kind == TokenKind::Word && t.text == "y" && y_joins_surnames(tokens, i, from, to) {
            cur.push_str(" y");
            i += 1;
            continue;
        }

        // separators
        if t.kind == TokenKind::Ampersand
            || (t.kind == TokenKind::Word
                && (t.text.eq_ignore_ascii_case("and") || t.text.eq_ignore_ascii_case("et")))
            || (t.kind == TokenKind::Word && t.text == "y")
        {
            flush(&mut cur, &mut authors);
            after_separator.push(authors.len());
            i += 1;
            continue;
        }

        if t.kind == TokenKind::Semicolon {
            // Semicolons separate authors in citation lists ("Choi,J.H.; Im,W.T.; …")
            flush(&mut cur, &mut authors);
            after_separator.push(authors.len());
            i += 1;
            continue;
        }

        if t.kind == TokenKind::Comma {
            // peek next token to decide: comma+year, comma+author, comma+& etc.
            //
            // Quirk 1 (preserved verbatim, do not "fix"): all three outcomes below run the
            // exact same `flush(); i += 1; continue;` regardless of which lookahead branch
            // matched — the classification is vestigial in the current Java source.
            let mut j = i + 1;
            while j < to
                && (tokens[j].kind == TokenKind::Ampersand
                    || (tokens[j].kind == TokenKind::Word
                        && (tokens[j].text.eq_ignore_ascii_case("and")
                            || tokens[j].text.eq_ignore_ascii_case("et"))))
            {
                j += 1;
            }
            if j < to {
                let next = &tokens[j];
                if next.kind == TokenKind::Number {
                    flush(&mut cur, &mut authors);
                    i += 1;
                    continue;
                }
                if next.kind == TokenKind::Word
                    && (starts_upper(&next.text) || is_particle(&next.text))
                {
                    flush(&mut cur, &mut authors);
                    i += 1;
                    continue;
                }
            }
            flush(&mut cur, &mut authors);
            i += 1;
            continue;
        }

        // particle
        if t.kind == TokenKind::Word && starts_lower(&t.text) && is_particle(&t.text) {
            append_space(&mut cur);
            cur.push_str(&t.text);
            i += 1;
            // Pull through abbreviation dots that follow ("v." / "v.d." style particles).
            while i < to && tokens[i].kind == TokenKind::Dot {
                cur.push('.');
                i += 1;
            }
            continue;
        }

        // "Smith, Jr.", "Loeblich, III", "Smith, J.K., Jr.", "Loeblich, A.R. III": the generation
        // belongs to the author before the comma, it is neither one of its own nor initials
        if t.kind == TokenKind::Word
            && starts_upper(&t.text)
            && t.text != "I"
            && !after_separator.contains(&authors.len())
            // "ROY, SEN & SAHA"
            && !(shouted_team && is_lone_short_surname(tokens, i, from, to))
            && !(cur.is_empty() && is_two_initials_after_comma(tokens, i, from, to))
            && (cur.is_empty() || only_initials(&cur))
        {
            // undotted, "Sen" and "Jun" are surnames ("Smith, Sen & Roy")
            let generation = generation_after_initials(tokens, i, to).filter(|(suffix, k)| {
                author_ends_at(tokens, *k, to) && !matches!(suffix.as_str(), "Sen" | "Jun")
            });
            if let Some((suffix, next)) = generation {
                let initials = std::mem::take(&mut cur);
                if !initials.is_empty() {
                    authors.push(initials.trim().to_string());
                }
                if let Some(author) = take_last_author(&mut authors, &after_separator) {
                    authors.push(format!("{author} {suffix}"));
                    i = next;
                    continue;
                }
                cur = authors.pop().unwrap_or_default();
            }
        }

        // surname token
        if t.kind == TokenKind::Word && starts_upper(&t.text) {
            let text = t.text.clone();
            // A roman-numeral generational suffix directly after a complete surname
            // ("Loeblich III" = Loeblich the third) stays behind the surname as a suffix,
            // rendered upper-case ("Iii" → "III") — it is NOT the initials "I.I.I." that
            // the all-caps-trailing-initials inversion below would otherwise produce.
            // An undotted `I` is the first generation when nothing else can be meant: the
            // author already has leading initials (`G. B. Sowerby I`), or another author
            // of the team carries a later generation (#22). Java read it as an initial.
            // After leading initials a dotted `I.` that ends the author is the generation
            // too (`G.B. Sowerby I.`): such an author carries no initials behind the surname.
            let dotted = i + 1 < to && tokens[i + 1].kind == TokenKind::Dot;
            let generation_i = text == "I"
                && if dotted {
                    starts_with_initial(&cur) && author_ends_at(tokens, i + 2, to)
                } else {
                    starts_with_initial(&cur) || team_has_generation
                };
            if !cur.is_empty()
                && contains_lower(&cur)
                && !cur.ends_with('.')
                && !ends_with_particle_only(&cur)
                && (generation_i || GENERATIONAL_SUFFIXES.contains(&text.to_uppercase().as_str()))
            {
                append_space(&mut cur);
                cur.push_str(&text.to_uppercase());
                i += 1 + usize::from(generation_i && dotted);
                continue;
            }
            // "SMITH JR.": in a shouted surname a dotted "JR." is the junior, no initials
            if matches!(text.as_str(), "JR" | "SR")
                && dotted
                && contains_lower(&cur)
                && tokens[i - 1].kind == TokenKind::Word
                && is_all_upper(&tokens[i - 1].text)
                && author_ends_at(tokens, i + 2, to)
            {
                append_space(&mut cur);
                cur.push_str(&title_case_shouted(&text));
                cur.push('.');
                i += 2;
                continue;
            }
            // An all-capital particle between two all-capital words of a name is the particle
            // of a compound surname, not the initials of the word before it: "LIDTH DE JEUDE",
            // "ALVAREZ DEL TORO", "THYS VAN DEN AUDENAERDE" (#123).
            let mid_particle = !cur.is_empty()
                && !only_initials(&cur)
                && i > from
                && tokens[i - 1].kind == TokenKind::Word
                && tokens[i - 1].text.chars().count() >= 3
                && is_all_upper(&tokens[i - 1].text)
                && is_shouted_particle(tokens, i, to);
            // No-comma "<Surname> <Initials>" inversion pattern: if cur already holds a
            // Latin surname AND the incoming token is a short all-caps word, treat it as
            // the initials trailing the surname and flush as a single inverted author. A
            // trailing dot in cur means we are mid-abbreviation (e.g. "v.d." awaiting
            // "L"), not after a complete surname — skip the inversion in that case.
            if !mid_particle
                && !cur.is_empty()
                && text.chars().count() <= 3
                && is_all_upper(&text)
                && contains_lower(&cur)
                && !cur.ends_with('.')
                && (!ends_with_particle_only(&cur) || surname_is_particle(&cur, tokens, i, to))
            {
                let mut initials = text.clone();
                let mut j = i + 1;
                while j < to && tokens[j].kind == TokenKind::Dot {
                    initials.push('.');
                    j += 1;
                }
                // Take the rest of a dotted run ("Sars G.O.", "Smith A.B.C."). Stopping
                // after the first letter left "O." as an author of its own, which
                // invert_all then put in front: "O.G.Sars" (#24). Java does the same. A
                // particle inside the run ("Sowerby J. de C.") is kept with the initials
                // after it, rendered like the initials-first "J.de C.Sowerby" (#26).
                let mut particle_initials = String::new();
                if j == i + 1 && text.chars().count() == 1 {
                    // "Müller O F", "Smith J A K": spaced initials without dots
                    j = take_undotted_initials(tokens, j, to, &mut initials);
                } else if j > i + 1 {
                    j = take_initials_run(tokens, j, to, &mut initials);
                    if j + 2 < to
                        && tokens[j].kind == TokenKind::Word
                        && starts_lower(&tokens[j].text)
                        && is_particle(&tokens[j].text)
                        && tokens[j + 1].kind == TokenKind::Word
                        && tokens[j + 1].text.chars().count() == 1
                        && is_all_upper(&tokens[j + 1].text)
                        && tokens[j + 2].kind == TokenKind::Dot
                    {
                        let mut after = String::new();
                        let end = take_initials_run(tokens, j + 1, to, &mut after);
                        particle_initials =
                            format!("{} {}", tokens[j].text, format_initials(&after));
                        j = end;
                    }
                }
                // "Martens E. von, 1880", "Hoeven J. van der": particles ending the author belong
                // in front of the surname
                if particle_initials.is_empty() && j > i + 1 {
                    if let Some((particles, end)) = trailing_particles(tokens, j, to) {
                        particle_initials = particles + " ";
                        j = end;
                    }
                }
                // Pick up an optional "-X" continuation so "Pan Z-X" is treated as one
                // author pair (initials "Z-X") rather than two. (In practice the
                // tokenizer already glues an undotted "Z-X" into one WORD token, so this
                // peek only ever fires when a DOT separates the hyphen from what came
                // before, e.g. "Pan Z.-X" / "Pan Z .-X".)
                let mut k = j;
                if k < to {
                    let peek = &tokens[k];
                    if peek.kind == TokenKind::Other
                        && peek.text == "-"
                        && k + 1 < to
                        && tokens[k + 1].kind == TokenKind::Word
                        && tokens[k + 1].text.chars().count() == 1
                    {
                        initials.push('-');
                        initials.push_str(&tokens[k + 1].text);
                        k += 2;
                        while k < to && tokens[k].kind == TokenKind::Dot {
                            initials.push('.');
                            k += 1;
                        }
                    }
                }
                // "Forename M. Surname": a DOTTED middle initial followed by a
                // capitalised surname-shaped word means the all-caps token is a middle
                // initial of a single spelled-out-forename author ("Roy L.Taylor"), not
                // the inversion "L.Roy" + "Taylor". Skip the flip in that case and let
                // the normal surname handling below build the full author. Only dotted
                // initials qualify (`j > i + 1` requires at least one DOT consumed) — an
                // undotted run-on ("Balsamo M Fregni") still flips to end the current
                // author, and always does so regardless of what follows (see the module
                // doc comment's Quirk 5 note on the stale Java inline comment here).
                //
                // A generation after the initials ("Sowerby G.B. II", "Turnbow R.H. Jr.")
                // belongs to the surname: Java read "II" as the initials "I.I." and "Jr"
                // as the surname of a spelled-out-forename author. A particle surname
                // counts as a surname here ("Gosewijn W.J. van Niewenhuizen", #25).
                let generation = generation_after_initials(tokens, k, to);
                let middle_initial_surname_follows = generation.is_none()
                    && j > i + 1
                    && k < to
                    && tokens[k].kind == TokenKind::Word
                    && ((starts_upper(&tokens[k].text) && contains_lower(&tokens[k].text))
                        || particle_surname_at(tokens, k, to));
                // After an author whose initials come first, initials and a surname are the
                // next author of a team that lost its comma: "S.G.M. Carr D.J. Carr" (#125).
                if middle_initial_surname_follows && starts_with_initial(&cur) {
                    flush(&mut cur, &mut authors);
                }
                if !middle_initial_surname_follows {
                    let surname = cur.trim().to_string();
                    cur.clear();
                    let mut author = format!(
                        "{}{}{}",
                        format_initials(&initials),
                        particle_initials,
                        surname
                    );
                    if let Some((suffix, next)) = generation {
                        author.push(' ');
                        author.push_str(&suffix);
                        k = next;
                    }
                    authors.push(author);
                    i = k;
                    continue;
                }
            }
            // If full ALL-CAPS author name (e.g. FISCHER) length > 1, normalise to title case
            // an all-capital particle opening an author takes its usual case, and a short surname
            // after it is no initials: "DE VIS" -> "de Vis". In the middle of a name it is lower
            // case: "NIETO-MONTES DE OCA" -> "Nieto-Montes de Oca", "BAUDI DI SELVE" -> "Baudi di
            // Selve".
            let opens = cur.is_empty() || only_initials(&cur);
            let particle =
                mid_particle || ((opens || particle_run) && is_shouted_particle(tokens, i, to));
            let text = if mid_particle {
                t.text.to_lowercase()
            } else if particle {
                shouted_particle_case(&t.text, opens)
            } else if particle_run
                || (shouted_team && cur.is_empty() && is_lone_short_surname(tokens, i, from, to))
            {
                title_case_shouted(&t.text)
            } else {
                normalise_author_case(&t.text)
            };
            particle_run = particle;
            append_space(&mut cur);
            cur.push_str(&text);
            i += 1;
            // A single capital letter without a trailing dot is an abbreviated initial —
            // supply the dot so subsequent tokens chain ("A S. Xu" → "A.S.Xu").
            if text.chars().count() == 1
                && text.chars().next().is_some_and(|c| c.is_uppercase())
                && (i >= to || (tokens[i].kind != TokenKind::Dot && !elision_at(tokens, i, to)))
            {
                cur.push('.');
            }
            // chain "<DOT> [WORD]" sequences for "Müll.Arg." style and "L. f" style.
            while i < to {
                let nx = &tokens[i];
                if nx.kind == TokenKind::Dot {
                    cur.push('.');
                    i += 1;
                    continue;
                }
                if nx.kind == TokenKind::Word {
                    let nxt = nx.text.clone();
                    // Filius / junior / etc. — case-sensitive: lowercase only. An
                    // uppercase "F" following a surname is an initial, not the filius
                    // suffix, so we don't collapse it here.
                    if AUTHOR_SUFFIXES.contains(&nxt.as_str())
                        && manuscript_ex_at(tokens, i, to).is_none()
                    {
                        // abbreviated surname ends with '.': "Burm.f." — no separator needed
                        // full surname ends with a letter: "Hooker f." — use a space
                        if !cur.is_empty() && !cur.ends_with('.') {
                            cur.push(' ');
                        }
                        cur.push_str(&nxt);
                        i += 1;
                        // optional dot after suffix
                        if i < to && tokens[i].kind == TokenKind::Dot {
                            cur.push('.');
                            i += 1;
                        }
                        continue;
                    }
                    // continued upper-case piece (common in compound surnames
                    // "Saint-Lager", "Müll.Arg.")
                    if starts_upper(&nx.text)
                        && !cur.is_empty()
                        && cur.ends_with('.')
                        && !(only_initials(&cur)
                            && (is_shouted_particle(tokens, i, to)
                                || nx.text != "I"
                                    && generation_after_initials(tokens, i, to)
                                        .is_some_and(|(_, k)| author_ends_at(tokens, k, to))))
                    {
                        cur.push_str(&normalise_author_case(&nx.text));
                        i += 1;
                        continue;
                    }
                    break;
                }
                break;
            }
            continue;
        }

        // lone "f." or "f" sitting after a separator: treat as filius glued to last author
        if t.kind == TokenKind::Word
            && t.text.chars().count() <= 3
            && AUTHOR_SUFFIXES.contains(&t.text.to_lowercase().as_str())
        {
            // attach to the last completed author if any, else to current buffer
            if cur.is_empty() && !authors.is_empty() {
                let mut last = authors.pop().expect("just checked non-empty");
                if !last.ends_with('.') {
                    last.push('.');
                }
                last.push_str(&t.text);
                authors.push(last);
            } else {
                if !cur.is_empty() && !cur.ends_with('.') {
                    cur.push('.');
                }
                cur.push_str(&t.text);
            }
            i += 1;
            if i < to && tokens[i].kind == TokenKind::Dot {
                if !cur.is_empty() && !cur.ends_with('.') {
                    cur.push('.');
                } else if !authors.is_empty() {
                    let last_idx = authors.len() - 1;
                    if !authors[last_idx].ends_with('.') {
                        authors[last_idx].push('.');
                    }
                }
                i += 1;
            }
            continue;
        }

        if t.kind == TokenKind::Word {
            append_space(&mut cur);
            cur.push_str(&t.text);
            i += 1;
            // chain trailing dot for abbreviations like "al."
            if i < to && tokens[i].kind == TokenKind::Dot {
                cur.push('.');
                i += 1;
            }
            continue;
        }

        // An apostrophe next to a year is a quotation mark around it ("2018 ['2019']"), not part
        // of an author name.
        if t.kind == TokenKind::Other
            && t.text == "'"
            && ((i > from && tokens[i - 1].kind == TokenKind::Number)
                || (i + 1 < to && tokens[i + 1].kind == TokenKind::Number))
        {
            i += 1;
            continue;
        }
        // Apostrophe between authors / inside an author span — preserve it so that
        // names with internal apostrophes ("L.'t Mannetje", "M'Coy", "d'Urv.", "'t Hart")
        // render verbatim. Glue to the preceding character when there's no whitespace
        // gap in the input ("d'Urv"); otherwise insert a space ("Henk 't").
        // …but an apostrophe opening an author before a capitalised surname, and never closed, is
        // a stray quote, no elision ("Nereidavus kulkovi 'Kulkov"); "'t Hart" keeps its "t".
        if t.kind == TokenKind::Other
            && t.text == "'"
            && cur.is_empty()
            && tokens.get(i + 1).is_some_and(|nx| {
                nx.kind == TokenKind::Word && nx.start == t.end && starts_upper(&nx.text)
            })
            && !tokens[i + 1..to]
                .iter()
                .any(|q| q.kind == TokenKind::Other && q.text == "'")
        {
            i += 1;
            continue;
        }
        if t.kind == TokenKind::Other && t.text == "'" {
            let has_gap = !cur.is_empty() && i > 0 && tokens[i - 1].end < t.start;
            if has_gap {
                append_space(&mut cur);
            }
            cur.push('\'');
            i += 1;
            if i < to && tokens[i].kind == TokenKind::Word {
                cur.push_str(&tokens[i].text);
                i += 1;
                // "L' Hér. ex Aiton"
                if starts_upper(&tokens[i - 1].text) && i < to && tokens[i].kind == TokenKind::Dot {
                    cur.push('.');
                    i += 1;
                }
            }
            continue;
        }
        // "?" inside an author span (typically a transcription artefact for a missing
        // letter, "Istv?nffi") — silently glue the next word onto cur without a space.
        if t.kind == TokenKind::Other && t.text == "?" && !cur.is_empty() {
            i += 1;
            if i < to && tokens[i].kind == TokenKind::Word {
                cur.push_str(&tokens[i].text);
                i += 1;
            } else if is_lone_initial(&cur)
                && after_separator.last() == Some(&authors.len())
                && tokens[i..to].first().is_none_or(|q| {
                    matches!(
                        q.kind,
                        TokenKind::Number
                            | TokenKind::Comma
                            | TokenKind::Ampersand
                            | TokenKind::Semicolon
                    )
                })
            {
                // "Chrysanthus & F? 1967": a doubted author of its own, no initial of the one
                // before the "&" (`Redtenbacher, W?, 1842` is); the mark keeps [`invert_all`] from
                // joining them and is dropped after it (#80)
                cur.push('?');
            }
            continue;
        }
        // Hyphen between abbreviated initial parts ("C.-K.", "J.-j.") — keep the hyphen
        // and preserve the input case of the single-letter follow-up so compound initials
        // round-trip cleanly ("Y.-j." stays "Y.-j.", "C.-K." stays "C.-K.").
        if t.kind == TokenKind::Other
            && t.text == "-"
            && !cur.is_empty()
            && cur.ends_with('.')
            && i + 1 < to
            && tokens[i + 1].kind == TokenKind::Word
        {
            let nx_text = tokens[i + 1].text.clone();
            cur.push('-');
            if nx_text.chars().count() == 1 {
                cur.push_str(&nx_text);
                i += 2;
                if i < to && tokens[i].kind == TokenKind::Dot {
                    cur.push('.');
                    i += 1;
                }
                continue;
            }
            i += 1;
            continue;
        }
        // "/" between two author words ("Smith/Jones") marks alternative authorship. Keep
        // the slash glued (no surrounding spaces) so the ambiguity stays visible in the
        // output; the name is already flagged UNCERTAIN_AUTHORSHIP upstream.
        if t.kind == TokenKind::Other
            && t.text == "/"
            && !cur.is_empty()
            && i + 1 < to
            && tokens[i + 1].kind == TokenKind::Word
        {
            cur.push('/');
            cur.push_str(&tokens[i + 1].text);
            i += 2;
            continue;
        }
        // Unknown punctuation in an author run — skip silently
        i += 1;
    }
    flush(&mut cur, &mut authors);

    // A bracketed year is the imprint year printed on the work next to the actual year ("Storr,
    // 1970 [1969]", ICZN Recommendation 22A.2.3); on its own it is the actual year, established
    // from external evidence (the cataloguers' convention: "Hübner, [1806]").
    if let Some(year) = bracketed_year {
        if into.year.is_none() {
            into.year = Some(year);
            into.bracketed_year = true;
        } else if into.imprint_year.is_none() {
            into.imprint_year = Some(year);
        }
    }

    // An anonymous author alone ("Anon., 1830", "(Fr.) anon.", "Sw. ex Anon.") is the work's
    // anonymity, not an author. In a team ("Anonymous & Bennett") or as the ex author ("Anon. ex
    // Schltdl.") it stays an author string: the flag cannot say which author it means.
    if authors.len() == 1 && is_anon_word(&authors[0]) {
        authors.clear();
        into.anonymous = true;
    }
    if brackets.attributed {
        into.anonymous = true;
    }

    // An "ex" with no author after it ("Capuron ex ?", "Mill. ex") leaves the authors before it
    // as the only ones, instead of dropping them all; an anonymous one is an author ("Sw. ex
    // anon.").
    if authors.is_empty() && !into.anonymous {
        if let Some(ex) = ex_authors.take() {
            authors = ex;
            after_separator = std::mem::take(&mut ex_after_separator);
        }
    }
    let unmark = |list: Vec<String>| -> Vec<String> {
        list.into_iter()
            .map(|a| match a.strip_suffix('?') {
                Some(lone) if is_lone_initial(lone) => lone.to_string(),
                _ => a,
            })
            .collect()
    };
    if !authors.is_empty() {
        into.authors = unmark(invert_all(&authors, &after_separator));
    }
    if let Some(ex) = ex_authors {
        if !ex.is_empty() {
            into.ex_authors = unmark(invert_all(&ex, &ex_after_separator));
        }
    }
    year_range
}

/// A single capital letter and its dot: an initial, or an author cut short (`F?`).
fn is_lone_initial(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some_and(char::is_uppercase) && cs.next() == Some('.') && cs.next().is_none()
}

/// Java `AuthorshipParser.invertAll(List<String>)`. Walks the author list applying two
/// transforms: (1) merge pairs where author N is a surname and author N+1 is initials
/// only, producing the combined "Initials.Surname" form ("LeConte" + "J.L." →
/// "J.L.LeConte"); (2) invert single authors of the form "Surname X.Y." or "Surname,
/// X.Y." into the same canonical form.
///
/// Unlike Java, (1) is restricted across an `&` / `and` / `et` / `y` / `;` (`after_separator`
/// holds the indices of the authors that follow one), which separate two authors: `Lam. & DC.`
/// is Lamarck and de Candolle, not `D.C.Lam.` (#21). A join across one survives only for a
/// full surname followed by dotted or hyphenated initials, because sources that turn the comma
/// of `Lea, A.M.` into `Lea & A.M.` are common (4,272 ChecklistBank rows). It is refused when
/// the left author is an abbreviation (`Lam.`, `Lap. & G.` = Laporte & Gory) or the right one
/// has a capital run (`DC.`, `A.DC.`, `HBK.`, `MULSANT & REY`). The rare initials written as a
/// run after a full surname (`Sclater & PL`) are the cost.
///
/// A lone initial before a separator shares the surname of the single-initialled author after
/// it: `A. & D. Löve` are A.Löve and D.Löve, `R. & G. Forst.` the two Forsters (5,267
/// ChecklistBank rows, all such family pairs). Java kept `A.` as an author of its own. `L.` is
/// left alone: it is Linnaeus.
///
/// A Chinese, Korean or Taiwanese surname and the spelled-out given name after its comma are one
/// person, rendered given name first: `Liu, Xian-wei` is `Xian-wei Liu`, `Park, Jong-Seok` is
/// `Jong-Seok Park` (see [`cjk_names`]). An unhyphenated given name (`Wang, Yuwen`) joins only
/// when no other author of the team is a bare surname: `Fan, Chiba & Wang` are three people.
/// Java kept both words as authors.
fn invert_all(authors: &[String], after_separator: &[usize]) -> Vec<String> {
    let mut out = Vec::with_capacity(authors.len());
    let mut i = 0;
    while i < authors.len() {
        let cur = &authors[i];
        if i + 1 < authors.len() {
            let next = &authors[i + 1];
            if !after_separator.contains(&(i + 1)) {
                let joins = match cjk_names::given_name_after(cur, next) {
                    Some(GivenName::Hyphenated) => true,
                    Some(GivenName::Joined) => !authors
                        .iter()
                        .enumerate()
                        .any(|(j, a)| j != i && j != i + 1 && cjk_names::is_bare_surname(a)),
                    None => false,
                };
                if joins {
                    out.push(format!("{next} {cur}"));
                    i += 2;
                    continue;
                }
            }
            if after_separator.contains(&(i + 1)) && cur != "L." {
                if let Some(surname) = shared_surname(cur, next) {
                    out.push(format!("{cur}{surname}"));
                    i += 1;
                    continue;
                }
            }
            let separated = after_separator.contains(&(i + 1));
            let joinable = if separated {
                !cur.ends_with('.') && !has_capital_run(next)
            } else {
                // "Kunth, A.DC. & Poir.": de Candolle, and "C.Presl" has its initials already
                !is_de_candolle(next) && !starts_with_initial(cur)
            };
            if joinable && looks_like_surname(cur) && looks_like_initials(next) {
                out.push(format!("{}{}", format_initials(next), cur));
                i += 2;
                continue;
            }
            if joinable && !separated {
                // "Haan, W. de", "Hoeven, J. van der"
                if let Some((initials, particles)) =
                    initials_and_particles(next).filter(|_| looks_like_surname(cur))
                {
                    out.push(format!("{}{particles} {cur}", format_initials(initials)));
                    i += 2;
                    continue;
                }
                // "COX, J.C.", "LI, X.": a surname too short to tell from initials but for the
                // dotted ones after it
                if is_short_shouted_surname(cur) && next.contains('.') && looks_like_initials(next)
                {
                    out.push(format!(
                        "{}{}",
                        format_initials(next),
                        title_case_shouted(cur)
                    ));
                    i += 2;
                    continue;
                }
            }
        }
        out.push(invert_author(cur));
        i += 1;
    }
    out
}

/// The surname `next` lends to the lone initial `cur` in [`invert_all`]: `cur` is one capital
/// and its dot (`A.`), `next` one initial and a surname (`D.Löve`, `G.Forst.`) — returned as
/// `Löve`, `Forst.`.
fn shared_surname<'a>(cur: &str, next: &'a str) -> Option<&'a str> {
    let one_initial = |s: &str| {
        let mut cs = s.chars();
        cs.next().is_some_and(char::is_uppercase) && cs.next() == Some('.')
    };
    // or as many of two or three on both sides, `P.L. & H.M.Crouan`; "H.B.K." before `D.Löve` are
    // Humboldt, Bonpland and Kunth
    let initials = |s: &str| {
        let mut rest = s;
        let mut n = 0;
        while one_initial(rest) {
            rest = rest[rest.find('.').expect("just seen") + 1..].trim_start();
            n += 1;
        }
        (n, s.len() - rest.len())
    };
    let ((n, end), (next_n, surname)) = (initials(cur), initials(next));
    if n == 0 || end != cur.len() || n != next_n {
        return None;
    }
    let surname = &next[surname..];
    let mut cs = surname.chars();
    (cs.next().is_some_and(char::is_uppercase) && cs.next().is_some_and(char::is_lowercase))
        .then_some(surname)
}

/// Java `AuthorshipParser.invertAuthor(String)`. Re-orders names like "Surname J.L." into the canonical "J.L.Surname" form (no space between dotted
/// initials and the surname). Package-private in Java (widened visibility); no caller
/// outside this module in this port, so kept private here (see the module doc comment).
fn invert_author(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() {
        return String::new();
    }

    // "Surname X.Y." (trailing dotted initials). Without a dot the trailing
    // all-caps part is a CJK-style surname-first author ("Zhang F", "Pan Z-X") and must
    // be preserved verbatim. Particles like "Van", "de" must be kept on the surname side.
    if let Some(last_space) = s.rfind(' ') {
        if last_space > 0 {
            let first = s[..last_space].trim();
            let last = s[last_space + 1..].trim();
            if last.contains('.')
                && looks_like_surname(first)
                && looks_like_initials(last)
                && !contains_particle(first)
            {
                return format!("{}{}", format_initials(last), first);
            }
        }
    }
    s.to_string()
}

/// Takes the single-capital initials of a run from `tokens[j]` on into `out`, with their
/// dots, and returns the index past them. A capital qualifies when a dot follows it, when
/// it is glued to the token before it (`de Souza J.I`), or when the author ends right after
/// it (`Sars G. O, 1903`, #27). A spaced, undotted `I` at the end is left for
/// [`generation_after_initials`] (`Sowerby G.B. I`).
fn take_initials_run(tokens: &[Token], mut j: usize, to: usize, out: &mut String) -> usize {
    while j < to
        && tokens[j].kind == TokenKind::Word
        && tokens[j].text.chars().count() == 1
        && is_all_upper(&tokens[j].text)
        && ((j + 1 < to && tokens[j + 1].kind == TokenKind::Dot)
            || tokens[j].start == tokens[j - 1].end
            || (tokens[j].text != "I" && author_ends_at(tokens, j + 1, to)))
    {
        out.push_str(&tokens[j].text);
        j += 1;
        while j < to && tokens[j].kind == TokenKind::Dot {
            out.push('.');
            j += 1;
        }
    }
    j
}

/// The rest of an undotted, spaced run of initials ("Müller O F", "Smith J A K") from `tokens[j]`
/// on, if the author ends with it; returns the index past it, or `j` where it does not
/// ("Balsamo M Fregni"). An `I` at the end is left for [`generation_after_initials`].
fn take_undotted_initials(tokens: &[Token], j: usize, to: usize, out: &mut String) -> usize {
    let mut k = j;
    while k < to
        && tokens[k].kind == TokenKind::Word
        && tokens[k].text.chars().count() == 1
        && is_all_upper(&tokens[k].text)
        && !(tokens[k].text == "I" && author_ends_at(tokens, k + 1, to))
    {
        k += 1;
    }
    let ends = author_ends_at(tokens, k, to) || matches!(tokens[k].text.as_str(), "I" | "?");
    if k == j || !ends {
        return j;
    }
    for t in &tokens[j..k] {
        out.push_str(&t.text);
    }
    k
}

/// Particles from `tokens[k]` on that end the author ("von" of "Martens E. von", "van der" of
/// "Hoeven J. van der"), and the index past them.
fn trailing_particles(tokens: &[Token], k: usize, to: usize) -> Option<(String, usize)> {
    let end = (k..to)
        .find(|&e| {
            let t = &tokens[e];
            !(t.kind == TokenKind::Word && starts_lower(&t.text) && is_particle(&t.text))
        })
        .unwrap_or(to);
    // the "in" of a citation and the "y" between authors are in the particle table too
    let ends = end > k && author_ends_at(tokens, end, to) && !author_ends_at(tokens, k, to);
    let words: Vec<&str> = tokens[k..end].iter().map(|t| t.text.as_str()).collect();
    ends.then(|| (words.join(" "), end))
}

/// `W.de`, `J.van der`: the initials of a surname-first author and the particles behind them,
/// which belong in front of the surname.
fn initials_and_particles(s: &str) -> Option<(&str, &str)> {
    let (initials, particles) = s.split_at(s.rfind('.')? + 1);
    let particles = particles.trim();
    (looks_like_initials(initials)
        && !particles.is_empty()
        && particles
            .split_whitespace()
            .all(|p| starts_lower(p) && is_particle(p)))
    .then_some((initials, particles))
}

/// The last author read, to put a generation behind it: with its initials in front if they follow
/// a comma ("Smith", "J.K." -> `J.K.Smith`). `None` where it is no full surname.
fn take_last_author(authors: &mut Vec<String>, after_separator: &[usize]) -> Option<String> {
    let last = authors.last()?;
    if looks_like_initials(last) {
        let [.., surname, initials] = &authors[..] else {
            return None;
        };
        if after_separator.contains(&(authors.len() - 1))
            || !looks_like_surname(surname)
            || starts_with_initial(surname)
        {
            return None;
        }
        let author = format!("{}{surname}", format_initials(initials));
        authors.truncate(authors.len() - 2);
        return Some(author);
    }
    (contains_lower(last) && !last.ends_with('.')).then(|| authors.pop().expect("just seen"))
}

/// The generation of "Sowerby 2nd", a digit and its glued ordinal ending the author.
fn ordinal_generation(tokens: &[Token], i: usize, to: usize) -> Option<&'static str> {
    let nx = tokens
        .get(i + 1)
        .filter(|nx| i + 1 < to && nx.kind == TokenKind::Word && nx.start == tokens[i].end)?;
    if !author_ends_at(tokens, i + 2, to) {
        return None;
    }
    match (tokens[i].text.as_str(), nx.text.as_str()) {
        ("1", "st") => Some("I"),
        ("2", "nd") => Some("II"),
        ("3", "rd") => Some("III"),
        ("4", "th") => Some("IV"),
        _ => None,
    }
}

/// A capitalised particle that is the whole surname, before dotted initials ending the author:
/// "Das I.", "Le T.H.", "Ten L.N.".
fn surname_is_particle(cur: &str, tokens: &[Token], i: usize, to: usize) -> bool {
    let cur = cur.trim();
    let mut run = String::new();
    starts_upper(cur)
        && !cur.contains([' ', '.'])
        && tokens.get(i + 1).is_some_and(|d| d.kind == TokenKind::Dot)
        && author_ends_at(tokens, take_initials_run(tokens, i, to, &mut run), to)
        && !run.is_empty()
}

/// A stray space after an elision ("O' Brien", "D' Orbigny"): the apostrophe at `tokens[i]`, glued
/// to the letter before it, goes on with a capitalised name.
fn elision_at(tokens: &[Token], i: usize, to: usize) -> bool {
    tokens[i].kind == TokenKind::Other
        && tokens[i].text == "'"
        && i > 0
        && tokens[i - 1].end == tokens[i].start
        && i + 1 < to
        && tokens[i + 1].kind == TokenKind::Word
        && starts_upper(&tokens[i + 1].text)
}

/// `DC.`, `A.DC.`, `C.DC.` and the team `HBK.` are authors, not the initials of the one before
/// them: "Lam., DC. & Poir." (#21 for the comma).
fn is_de_candolle(s: &str) -> bool {
    s.ends_with("DC.") || matches!(s, "HBK." | "H.B.K.")
}

/// Two or three capitals with a vowel, no dot: "COX", "LI", "WU".
fn is_short_shouted_surname(s: &str) -> bool {
    (2..=3).contains(&s.chars().count())
        && s.chars().all(char::is_uppercase)
        && s.chars().any(|c| "AEIOUYÄÖÜÉÈÅØ".contains(c))
}

/// A single letter glued to the year before it, telling apart works of one year: "1961a", "1926A".
fn is_glued_year_letter(tokens: &[Token], i: usize, to: usize) -> bool {
    i > 0
        && i < to
        && tokens[i].kind == TokenKind::Word
        && tokens[i].start == tokens[i - 1].end
        && tokens[i].text.len() == 1
        && tokens[i].text.chars().all(|c| c.is_ascii_alphabetic())
}

/// A number of one or two digits ending the authors, no year and no end of a year range: it was
/// dropped without a trace, "Agathidium POW.sp.01", "Agathidium alba Smith, 01" (#247). Its index,
/// for the caller to leave it unparsed. A page is left as it was, after its marker or a colon:
/// "Smith p. 44", "Kimsey, 1991: 61".
fn trailing_short_number(tokens: &[Token], from: usize, to: usize) -> Option<usize> {
    let k = to.checked_sub(1).filter(|&k| k > from)?;
    let t = &tokens[k];
    let range =
        tokens[k - 1].kind == TokenKind::Other && matches!(tokens[k - 1].text.as_str(), "-" | "/");
    let page = tokens[k - 1].kind == TokenKind::Colon
        || k >= from + 2
            && tokens[k - 1].kind == TokenKind::Dot
            && matches!(tokens[k - 2].text.as_str(), "p" | "pp" | "pag");
    (t.kind == TokenKind::Number && t.text.chars().count() <= 2 && !range && !page).then_some(k)
}

/// True when the author being read ends before `tokens[k]`: the end of the span, a
/// separator, a year or a closing bracket, or an `in`/`ex` citation.
fn author_ends_at(tokens: &[Token], k: usize, to: usize) -> bool {
    if k >= to {
        return true;
    }
    let t = &tokens[k];
    match t.kind {
        TokenKind::Comma
        | TokenKind::Semicolon
        | TokenKind::Ampersand
        | TokenKind::Number
        | TokenKind::CloseParen
        | TokenKind::CloseBracket => true,
        TokenKind::Word => {
            ["in", "ex", "y"].contains(&t.text.as_str())
                || t.text.eq_ignore_ascii_case("and")
                || t.text.eq_ignore_ascii_case("et")
        }
        _ => false,
    }
}

/// True when the `y` at `tokens[i]` joins the paternal and maternal surname of one person listed in
/// [`double_surnames`] (`Bolívar y Pieltain`, `Dusmet y Alonso`, `Caballero y C.`, `Graells y de la
/// Agüera`); Java read every `y` as `&`. Any other `y` still separates two people: the string
/// cannot tell `Dusmet y Alonso` (one person) from `Spix y Agassiz` (two).
fn y_joins_surnames(tokens: &[Token], i: usize, from: usize, to: usize) -> bool {
    // the word before the y, behind an abbreviation's dot ("Dus. y Alon.")
    let left = match tokens[from..i].iter().rev().take(2).collect::<Vec<_>>()[..] {
        [w, ..] if w.kind == TokenKind::Word => w,
        [d, w] if d.kind == TokenKind::Dot && w.kind == TokenKind::Word => w,
        _ => return false,
    };
    // the first word after it that is no particle ("Asso y del Río")
    let right = tokens[i + 1..to]
        .iter()
        .take_while(|t| t.kind == TokenKind::Word)
        .find(|t| !double_surnames::skips(&t.text));
    right.is_some_and(|right| double_surnames::joins(&left.text, &right.text))
}

/// True when `tokens[k]` starts a particle surname: one or more particles (`de`, `van den`,
/// `v.`) and then a capitalised word with a lower-case letter (`van Niewenhuizen`). Not
/// when an initial follows that surname (`van Hoof R.`): that author is surname-first
/// itself, so it has no use for the initials in front of it.
fn particle_surname_at(tokens: &[Token], mut k: usize, to: usize) -> bool {
    let start = k;
    while k < to
        && tokens[k].kind == TokenKind::Word
        && starts_lower(&tokens[k].text)
        && is_particle(&tokens[k].text)
    {
        k += 1;
        while k < to && tokens[k].kind == TokenKind::Dot {
            k += 1;
        }
    }
    let initial_follows = k + 1 < to
        && tokens[k + 1].kind == TokenKind::Word
        && tokens[k + 1].text.chars().count() == 1
        && is_all_upper(&tokens[k + 1].text);
    k > start
        && k < to
        && tokens[k].kind == TokenKind::Word
        && starts_upper(&tokens[k].text)
        && contains_lower(&tokens[k].text)
        && !initial_follows
}

/// `Forster, JR` is Johann Reinhold and `Lepekhin, II` Ivan Ivanovich: two capitals with no dot after the
/// comma of a surname in mixed case are initials, not the junior or the second. `FORSTER, JR` can be
/// either and stays the junior.
fn is_two_initials_after_comma(tokens: &[Token], i: usize, from: usize, to: usize) -> bool {
    matches!(tokens[i].text.as_str(), "JR" | "SR" | "II")
        && tokens.get(i + 1).filter(|_| i + 1 < to).map(|t| t.kind) != Some(TokenKind::Dot)
        && i >= from + 2
        && tokens[i - 2].kind == TokenKind::Word
        && contains_lower(&tokens[i - 2].text)
        // with initials of their own already: "J.R. Forster, JR"
        && !(i >= from + 3 && tokens[i - 3].kind == TokenKind::Dot)
}

/// The generation at `tokens[k]` behind a surname-first author's initials, rendered as it
/// goes after the surname (`II`, `Jr.`), and the index past it. Roman numerals come out
/// upper-case and lose a trailing dot. A spaced, undotted `I` counts too, since the author
/// already has initials (#22); a dotted `I.` is another initial, and so is an `I` glued to
/// the run (`J.I`), which the caller has taken already.
fn generation_after_initials(tokens: &[Token], k: usize, to: usize) -> Option<(String, usize)> {
    if k >= to || tokens[k].kind != TokenKind::Word {
        return None;
    }
    let text = &tokens[k].text;
    let dotted = k + 1 < to && tokens[k + 1].kind == TokenKind::Dot;
    let next = if dotted { k + 2 } else { k + 1 };
    let upper = text.to_uppercase();
    if GENERATIONAL_SUFFIXES.contains(&upper.as_str()) || (text == "I" && !dotted) {
        return Some((upper, next));
    }
    let lower = text.to_lowercase();
    if ["jr", "junior", "jun", "sr", "senior", "sen"].contains(&lower.as_str()) {
        // ASCII by the match above, so slicing at 1 is safe.
        let dot = if dotted { "." } else { "" };
        let suffix = format!("{}{}{dot}", &upper[..1], &lower[1..]);
        return Some((suffix, next));
    }
    None
}

/// Two capitals in a row (`DC`, `A.DC.`, `HBK.`), as opposed to one initial per letter
/// (`A.M.`, `J-R`).
fn has_capital_run(s: &str) -> bool {
    let mut prev_upper = false;
    for c in s.chars() {
        let upper = c.is_uppercase();
        if upper && prev_upper {
            return true;
        }
        prev_upper = upper;
    }
    false
}

/// Java `AuthorshipParser.looksLikeSurname(String)`; unlike there, particles may open the surname
/// (`van den Boom`, `d'Orbigny`, `'t Hart`).
fn looks_like_surname(s: &str) -> bool {
    let mut s = s;
    while let Some((first, rest)) = s.split_once(' ') {
        // "den" and "dem" are no particles of their own, they are epithets too
        let particle =
            (starts_lower(first) && is_particle(first)) || matches!(first, "'t" | "den" | "dem");
        if !particle {
            break;
        }
        s = rest;
    }
    let s = s.strip_prefix("d'").unwrap_or(s);
    if s.chars().count() < 2 {
        return false;
    }
    match s.chars().next() {
        Some(c) if c.is_uppercase() => {}
        _ => return false,
    }
    s.chars().any(|c| c.is_lowercase())
}

/// Java `AuthorshipParser.looksLikeInitials(String)`. Initials are ≤4 single letters, the
/// first upper-case. A lower-case letter is only allowed immediately after a hyphen —
/// that is a hyphenated given-name initial ("Y.-j.", "C.-K."). This still rejects
/// abbreviated surnames ("Fr.", "Liu", "Sacc.") whose lower-case follow-up letters are NOT
/// preceded by a hyphen.
fn looks_like_initials(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    let mut letters = 0u32;
    let mut first_letter_seen = false;
    let mut prev_hyphen = false;
    for c in s.chars() {
        if c == '.' || c == ' ' {
            continue;
        }
        if c == '-' {
            prev_hyphen = true;
            continue;
        }
        if !c.is_alphabetic() {
            return false;
        }
        letters += 1;
        if letters > 4 {
            return false;
        }
        let upper = c.is_uppercase();
        if !first_letter_seen {
            if !upper {
                return false;
            }
            first_letter_seen = true;
        } else if !upper && !prev_hyphen {
            return false;
        }
        prev_hyphen = false;
    }
    letters > 0
}

/// Java `AuthorshipParser.formatInitials(String)`. Dotted hyphenated initials ("C.-K.",
/// "Y.-j.") get a dot after each letter and keep the input case of a single-letter
/// follow-up so compound initials round-trip cleanly. Dot-less CJK-style hyphenated
/// initials ("Z-X") get a single trailing dot, upper-cased. Plain (non-hyphenated) input
/// gets one dot per letter, upper-cased.
fn format_initials(s: &str) -> String {
    let had_dots = s.contains('.');
    let cleaned: String = s.chars().filter(|&c| c != '.' && c != ' ').collect();
    if cleaned.contains('-') {
        let mut b = String::new();
        for c in cleaned.chars() {
            if c == '-' {
                b.push('-');
            } else if had_dots {
                b.push(c);
                b.push('.');
            } else {
                b.extend(c.to_uppercase());
            }
        }
        if !had_dots {
            b.push('.');
        }
        return b;
    }
    let mut b = String::new();
    for c in cleaned.chars() {
        b.extend(c.to_uppercase());
        b.push('.');
    }
    b
}

/// Java `AuthorshipParser.isYearDisambiguator(String)`. True when the token text looks
/// like a year-disambiguator suffix after a year token: a single lowercase letter optionally
/// followed by all-digit characters — e.g. "h" (from "1935h", kept with the year when glued to
/// it), "k7" (OCR-garbled year-suffix artifact in "193k7", dropped).
fn is_year_disambiguator(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_digit())
}

/// Java `AuthorshipParser.isAllUpper(String)` — this class's own copy (distinct from the
/// tokenizer's and from `AuthorshipSplit`'s own same-named private helpers).
fn is_all_upper(s: &str) -> bool {
    let mut any = false;
    for c in s.chars() {
        if c.is_alphabetic() {
            any = true;
            if !c.is_uppercase() {
                return false;
            }
        }
    }
    any
}

/// True when the token text starts with an upper-case character — Java `Token.startsUpper()`
/// applied here to a plain `&str` (this file has no `Token` in scope at every call site,
/// e.g. inside `invert_author`/`looks_like_surname`, so it's a free `&str` function rather
/// than a `Token` method, matching `authorship_split.rs`'s own established pattern of
/// small per-file free-function bridges).
fn starts_upper(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_uppercase())
}

/// Java `Token.startsLower()` — see [`starts_upper`]'s doc comment for why this is a free
/// `&str` function here.
fn starts_lower(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_lowercase())
}

/// Java `AuthorshipParser.endsWithParticleOnly(StringBuilder)`. True when the accumulated
/// buffer ends with a particle word (or is just particles). In that case the next
/// all-caps token is the next author's initial, not a trailing surname-inversion signal —
/// there's no real surname accumulated yet. Particle attached to a preceding dot
/// ("H.da") is still considered a particle tail — split on whitespace and dots to find
/// the last word-ish token.
fn ends_with_particle_only(cur: &str) -> bool {
    let s = cur.trim();
    if s.is_empty() {
        return true;
    }
    let last = s
        .split(|c: char| c.is_whitespace() || c == '.')
        .rfind(|p| !p.is_empty())
        .unwrap_or("");
    is_particle(last)
}

/// True when the author buffer opens with a dotted initial (`G.B.Sowerby`, `A.Murray`).
fn starts_with_initial(cur: &str) -> bool {
    let mut cs = cur.chars();
    cs.next().is_some_and(char::is_uppercase) && cs.next() == Some('.')
}

/// Java `AuthorshipParser.containsLower(CharSequence)`.
fn contains_lower(s: &str) -> bool {
    s.chars().any(|c| c.is_lowercase())
}

/// Java `AuthorshipParser.containsParticle(String)`.
fn contains_particle(s: &str) -> bool {
    s.split_whitespace().any(is_particle)
}

/// Java `AuthorshipParser.flush(StringBuilder, List<String>)`.
fn flush(cur: &mut String, authors: &mut Vec<String>) {
    if !cur.is_empty() {
        authors.push(cur.trim().to_string());
        cur.clear();
    }
}

/// A year after the sanctioning author (ICN Art. 15: Fries or Persoon) is the name's own, as the
/// source writes it: "Pers.:Fr., 1801", "Retz.:Fr., 1769" predate Fries' sanctioning work. Java
/// dropped it. Any other "sanctioning author" is a colon misread ("C. Mu:2ller"). `tokens` is the
/// span from the colon on.
fn take_sanctioning_year(tokens: &[Token], auth: &mut Authorship) {
    if auth.year.is_none()
        && auth
            .sanctioning_author
            .as_deref()
            .is_some_and(is_sanctioning_author)
    {
        auth.year = tokens
            .iter()
            .find(|t| {
                t.kind == TokenKind::Number
                    && t.text.len() == 4
                    && t.text
                        .parse::<u16>()
                        .is_ok_and(|y| (1700..2100).contains(&y))
            })
            .map(|t| t.text.clone());
    }
}

/// Fries or Persoon, the two sanctioning authors (ICN Art. 15), in the form the sanctioning author
/// is cited: `Fr.` for Fries (`Fr`, `Fries`, `FR.`), `Pers.` for Persoon (`Pers`, `Persoon`).
/// Nothing else after a colon is a sanctioning author, nor a Fries with initials: `R.E.Fr.` is
/// Robert Elias Fries, no sanctioning author.
pub(crate) fn sanctioning_author(author: &str) -> Option<&'static str> {
    match author.trim().trim_end_matches('.').to_lowercase().as_str() {
        "fr" | "fries" => Some("Fr."),
        "pers" | "persoon" => Some("Pers."),
        _ => None,
    }
}

/// [`sanctioning_author`] is Fries or Persoon.
pub(crate) fn is_sanctioning_author(author: &str) -> bool {
    sanctioning_author(author).is_some()
}

/// Java `AuthorshipParser.appendSpace(StringBuilder)`.
fn append_space(cur: &mut String) {
    match cur.chars().last() {
        Some(' ') | Some('.') | Some('-') | None => {}
        Some(_) => cur.push(' '),
    }
}

/// Java `AuthorshipParser.appendAuthorWords(List<Token>, int, int, StringBuilder)`. Used
/// only to render the sanctioning-author span (a plain word+dot run, no separators/years).
fn append_author_words(tokens: &[Token], from: usize, to: usize, sb: &mut String) {
    let mut i = from;
    while i < to {
        if tokens[i].kind == TokenKind::Word {
            if !sb.is_empty() && !sb.ends_with('.') {
                sb.push(' ');
            }
            sb.push_str(&normalise_author_case(&tokens[i].text));
            i += 1;
            while i < to && tokens[i].kind == TokenKind::Dot {
                sb.push('.');
                i += 1;
            }
        } else {
            i += 1;
        }
    }
}

/// An all-capital particle before an all-capital surname, perhaps after more particles: "DE
/// SAUSSURE", "VAN DER WULP", "DE ST. HILAIRE". Alone or before a mixed-case surname ("DE
/// Saussure") it may be initials and is left as it is; so are a single letter and the connectors
/// "IN", "OF", "UND". "DEN" and "DEM", which the particle table lacks because they are epithets
/// too, count here ("VAN DEN BOSCH").
fn is_shouted_particle(tokens: &[Token], i: usize, to: usize) -> bool {
    let particle = |t: &Token| {
        t.kind == TokenKind::Word
            && is_all_upper(&t.text)
            && t.text.chars().count() > 1
            && (is_particle(&t.text) || matches!(t.text.as_str(), "DEN" | "DEM"))
            && !matches!(t.text.as_str(), "IN" | "OF" | "UND")
    };
    if i >= to || !particle(&tokens[i]) {
        return false;
    }
    let mut k = i + 1;
    while k < to && particle(&tokens[k]) {
        k += 1;
    }
    k < to
        && tokens[k].kind == TokenKind::Word
        && is_all_upper(&tokens[k].text)
        && (tokens[k].text.chars().count() >= 3
            || (tokens[k].text == "ST" && k + 1 < to && tokens[k + 1].kind == TokenKind::Dot))
}

/// A team written in capitals ("JIANG, ZHANG, ELDREDGE, SONG, LI, and CAI"): every word in
/// capitals but the lower-case connectors, and at least one of four letters or more.
fn is_shouted_team(tokens: &[Token]) -> bool {
    let words = || tokens.iter().filter(|t| t.kind == TokenKind::Word);
    words().any(|t| t.text.chars().count() >= 4 && is_all_upper(&t.text))
        && words().all(|t| {
            is_all_upper(&t.text) || matches!(t.text.as_str(), "and" | "et" | "ex" | "in" | "y")
        })
}

/// In an [`is_shouted_team`], a word of two or three capitals with a vowel standing alone between
/// separators is a short surname, not the initials of the author before it: "SONG, LI, TIHELKA",
/// "XUAN, CAI, and HUANG", "GRISMER, DAS & LEONG" (#123). A generation ("III"), the "AL" of an "ET
/// AL" and a word without a vowel ("NG", "JH") are none.
fn is_lone_short_surname(tokens: &[Token], i: usize, from: usize, to: usize) -> bool {
    let connector = |t: &Token| {
        matches!(
            t.kind,
            TokenKind::Comma | TokenKind::Ampersand | TokenKind::Semicolon
        ) || (t.kind == TokenKind::Word
            && (t.text.eq_ignore_ascii_case("and") || t.text.eq_ignore_ascii_case("et")))
    };
    let text = &tokens[i].text;
    (2..=3).contains(&text.chars().count())
        && is_all_upper(text)
        && text
            .chars()
            .any(|c| "AEIOUYÀÁÂÃÄÅÆÈÉÊËÌÍÎÏÒÓÔÕÖØÙÚÛÜÝ".contains(c))
        && !GENERATIONAL_SUFFIXES.contains(&text.as_str())
        && text != "AL"
        && (i == from
            || connector(&tokens[i - 1])
            || matches!(
                tokens[i - 1].kind,
                TokenKind::OpenParen | TokenKind::OpenBracket
            ))
        && (i + 1 == to
            || connector(&tokens[i + 1])
            || matches!(
                tokens[i + 1].kind,
                TokenKind::CloseParen | TokenKind::CloseBracket
            )
            // a year, not the number of a culture ("CIP 64.3", "AG 4")
            || (tokens[i + 1].kind == TokenKind::Number
                && tokens[i + 1].text.chars().count() == 4))
}

/// A [`is_shouted_particle`] in its usual case: lower case ("de Saussure", "van der Wulp"), but
/// capitalised the Italian ones ("Di Iorio", "Dalla Torre") and the French article opening the
/// name ("Le Conte", "La Ferté").
fn shouted_particle_case(s: &str, opens_name: bool) -> String {
    let lower = s.to_lowercase();
    let capitalised = matches!(
        lower.as_str(),
        "di" | "dal"
            | "dalla"
            | "dalle"
            | "dallo"
            | "degli"
            | "dei"
            | "della"
            | "delle"
            | "delli"
            | "dello"
            | "lo"
    ) || (opens_name && matches!(lower.as_str(), "le" | "la"));
    if capitalised {
        title_case_shouted(s)
    } else {
        lower
    }
}

/// Only initials so far, "E.C." of "E.C. VAN DYKE": the author's name has not begun.
fn only_initials(cur: &str) -> bool {
    let cur = cur.trim();
    !cur.is_empty()
        && cur.ends_with('.')
        && cur
            .split('.')
            .filter(|p| !p.is_empty())
            .all(|p| p.chars().count() == 1 && p.chars().all(char::is_uppercase))
}

/// Java `AuthorshipParser.normaliseAuthorCase(String)`. Normalises an ALL-CAPS author word
/// to title case ("FISCHER" → "Fischer"). Short all-caps tokens (< 4 chars) are kept
/// as-is — they are likely initials ("MA", "DC"). Package-private in Java (widened
/// visibility); no caller outside this module in this port, so kept private here. Unlike Java,
/// the letter after a "Mc" is a capital again ("MCCORD" → "McCord"); "Mac" is left alone, it is
/// both "Macdonald" and "MacDonald".
fn normalise_author_case(s: &str) -> String {
    if s.chars().count() < 4 {
        return s.to_string();
    }
    let all_upper = !s.chars().any(|c| c.is_alphabetic() && !c.is_uppercase());
    if !all_upper {
        return s.to_string();
    }
    title_case_shouted(s)
}

/// The title case of an all-capital word, whatever its length: every letter after the first of
/// each hyphen- or apostrophe-separated part lower case ("ST-HILAIRE" -> "St-Hilaire",
/// "O'BRIEN" -> "O'Brien"), and the letter after a "Mc" a capital again when a syllable follows
/// ("MCCORD" -> "McCord", not the acronym "MCCS").
fn title_case_shouted(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    let mut first = true;
    for c in s.chars() {
        if c.is_alphabetic() {
            if first {
                b.push(c);
                first = false;
            } else {
                b.extend(c.to_lowercase());
            }
        } else {
            b.push(c);
            first = true;
        }
    }
    if let Some(rest) = b.strip_prefix("Mc") {
        let syllable = rest.chars().count() >= 3
            && rest
                .chars()
                .any(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'y'));
        let mut chars = rest.chars();
        if let Some(c) = chars.next().filter(|c| c.is_lowercase() && syllable) {
            b = format!("Mc{}{}", c.to_uppercase(), chars.as_str());
        }
    }
    b
}

/// The tokens' text, with a space wherever the source had a gap between two of them.
fn spaced_text(tokens: &[Token]) -> String {
    let mut sb = String::new();
    for (k, t) in tokens.iter().enumerate() {
        if k > 0 && tokens[k - 1].end < t.start {
            sb.push(' ');
        }
        sb.push_str(&t.text);
    }
    sb
}

/// The unparsed text of `tokens`: [`spaced_text`], but without a space just inside a bracket, so
/// `( ilic)` reads `(ilic)` while `(swamp variant)` keeps its words apart. Java glued all tokens
/// together (`(swampvariant)`).
fn unparsed_text(tokens: &[Token]) -> String {
    let mut sb = String::new();
    for (k, t) in tokens.iter().enumerate() {
        if k > 0
            && tokens[k - 1].end < t.start
            && !matches!(tokens[k - 1].text.as_str(), "(" | "[")
            && !matches!(t.text.as_str(), ")" | "]")
        {
            sb.push(' ');
        }
        sb.push_str(&t.text);
    }
    sb
}

/// Java `AuthorshipParser.hasUpperWord(List<Token>, int, int)`. True if any token in
/// `[from, to)` is a WORD that starts with an upper-case letter — or, unlike Java, a surname
/// behind an elided particle (`d'Orbigny`, `d'Urv.`, `l'Hér.`), which the tokenizer keeps as
/// one lower-case-initial WORD. Java rejected `(d'Orbigny, 1826)` as a basionym, parking it as
/// unparsed on the name string and dropping it silently from a separately supplied authorship.
fn has_upper_word(tokens: &[Token], from: usize, to: usize) -> bool {
    tokens[from..to].iter().any(|t| {
        t.kind == TokenKind::Word && (starts_upper(&t.text) || is_elided_particle_surname(&t.text))
    })
}

/// A word like `d'Orbigny`: an apostrophe directly followed by an upper-case letter.
fn is_elided_particle_surname(s: &str) -> bool {
    s.split('\'').skip(1).any(starts_upper)
}

/// A spelling of the anonymous author, see [`ANON_WORDS`].
fn is_anon_word(s: &str) -> bool {
    let word = s.trim_end_matches('.');
    ANON_WORDS.iter().any(|a| word.eq_ignore_ascii_case(a))
}

/// Does `tokens[from..to)` hold a word spelling the anonymous author?
fn has_anon_word(tokens: &[Token], from: usize, to: usize) -> bool {
    tokens[from..to]
        .iter()
        .any(|t| t.kind == TokenKind::Word && is_anon_word(&t.text))
}

/// A manuscript mark, its dot and the comma after it ("MS,", "ms.,", "Ms.,"), between an author and
/// the one who published the name: its token count at `i`, else `None`.
fn manuscript_ex_at(tokens: &[Token], i: usize, to: usize) -> Option<usize> {
    let t = &tokens[i];
    if t.kind != TokenKind::Word || !matches!(t.text.as_str(), "ms" | "MS" | "Ms" | "mss" | "MSS") {
        return None;
    }
    let mut k = i + 1;
    if k < to && tokens[k].kind == TokenKind::Dot {
        k += 1;
    }
    let author_follows = k + 1 < to
        && tokens[k].kind == TokenKind::Comma
        && tokens[k + 1].kind == TokenKind::Word
        && (starts_upper(&tokens[k + 1].text) || is_particle(&tokens[k + 1].text));
    (i > 0 && author_follows).then_some(k + 1 - i)
}

/// "Everything collected so far becomes ex authors": the authors before an `ex`, or before the
/// closing bracket of a pre-starting-point author ("[Tourn.] L."). A second `ex` adds to them:
/// "Degen ex Nyár. ex Csürös, Gergely & Pop" keeps both Degen and Nyár., where Java kept only the
/// last ones.
fn start_ex_authors(
    cur: &mut String,
    authors: &mut Vec<String>,
    ex_authors: &mut Option<Vec<String>>,
    after_separator: &mut Vec<usize>,
    ex_after_separator: &mut Vec<usize>,
) {
    flush(cur, authors);
    let new = std::mem::take(authors);
    let separators = std::mem::take(after_separator);
    match ex_authors {
        Some(earlier) => {
            // a name repeated along the chain is listed once ("Sieber ex Sieber ex Steudel")
            if new.iter().all(|a| earlier.contains(a)) {
                return;
            }
            let offset = earlier.len();
            ex_after_separator.extend(separators.into_iter().map(|k| k + offset));
            earlier.extend(new);
        }
        None => {
            *ex_authors = Some(new);
            *ex_after_separator = separators;
        }
    }
}

/// A year the [`parse_authors`] walk reads as one: a 3-4 digit number.
fn is_year(t: &Token) -> bool {
    t.kind == TokenKind::Number && (3..=4).contains(&t.text.chars().count())
}

/// Square brackets around authors, read by their shape, for every nomenclatural code. The walk
/// in [`parse_authors`] skips the bracket tokens themselves; this says what they meant.
///
/// - The whole author slot in brackets — `[Denis & Schiffermüller], 1775`, `([Lightfoot],
///   1786)`, `(Gouan) [Clairv.]`, `L'Her. ex [Soland.]` — or an anonymous word followed by one —
///   `Anonymous [Bennett], 1830`: the work was published anonymously and its authors are known
///   from external evidence, "enclosed in square brackets to show the original anonymity" (ICZN
///   Recommendation 51D, <https://code.iczn.org/authorship/article-51-citation-of-names-of-authors/>).
///   Sets [`Authorship::anonymous`] and keeps the bracketed authors.
/// - Bracketed authors followed by a real author — `Lupinus [Tourn.] L.`, `[Kar. & Kir.] Regel`:
///   a pre-starting-point author, which the botanical code cited "preferably between square
///   brackets or by the use of the word ex" (Paris Code 1956, Recommendation 50D,
///   <https://www.iapt-taxon.org/historic/1956.htm>). Current codes keep only the *ex* form
///   (Tokyo 1994 Art. 46.5; Shenzhen 2018 Art. 46.7, Ex. 40: "Lupinus Tourn. ex L.",
///   <https://www.iapt-taxon.org/nomen/pages/main/art_46.html>; the Madrid Code 2025 was not
///   checked), so the bracketed authors become ex authors.
/// - Any other bracket — supplied initials (`Gerstaecker, [C.E.] A.`), dates (`Fieber [Nov.
///   1860]`), a year inside (`[Hübner, 1806]`), annotations (`[Orth. error]`) — keeps the walk's
///   behaviour: the brackets are dropped.
#[derive(Debug, Default)]
struct BracketedAuthors {
    /// The whole author slot is bracketed: the authors are attributed to an anonymous work.
    attributed: bool,
    /// `(anonymous word, opening bracket)` of "Anonymous [Bennett]": the walk jumps over the word.
    skip: Option<(usize, usize)>,
    /// The closing bracket of a pre-starting-point author, read like an `ex`.
    ex_at: Option<usize>,
}

impl BracketedAuthors {
    fn read(tokens: &[Token], from: usize, to: usize) -> Self {
        let mut shape = BracketedAuthors::default();
        let head = author_head_end(tokens, from, to);
        // the authors after the last `ex` outside brackets ("L'Her. ex [Soland.]")
        let run = last_ex_outside_brackets(tokens, from, head).map_or(from, |ex| ex + 1);
        if run >= head {
            return shape;
        }
        let first = &tokens[run];
        if first.kind == TokenKind::OpenBracket {
            let Some(close) = matching_bracket(tokens, run, head) else {
                return shape;
            };
            if close + 1 == head && looks_like_author_run(tokens, run + 1, close, false) {
                shape.attributed = true;
            } else if run == from
                && close + 1 < head
                && tokens[close + 1].kind == TokenKind::Word
                && starts_upper(&tokens[close + 1].text)
                && looks_like_author_run(tokens, run + 1, close, true)
            {
                // "[Sawada ex] Goh" already carries its `ex`
                if tokens[close - 1].text != "ex" {
                    shape.ex_at = Some(close);
                }
            }
        } else if first.kind == TokenKind::Word && is_anon_word(&first.text) {
            let mut open = run + 1;
            if open < head && tokens[open].kind == TokenKind::Dot {
                open += 1;
            }
            if open < head && tokens[open].kind == TokenKind::OpenBracket {
                if let Some(close) = matching_bracket(tokens, open, head) {
                    if close + 1 == head && looks_like_author_run(tokens, open + 1, close, false) {
                        shape.attributed = true;
                        shape.skip = Some((run, open));
                    }
                }
            }
        }
        shape
    }
}

/// Where the author names of `tokens[from..to)` end: at the first year outside brackets or an
/// bracketed year ("[Hübner], [1806]"), less the commas before it.
fn author_head_end(tokens: &[Token], from: usize, to: usize) -> usize {
    let mut depth = 0i32;
    let mut end = to;
    for j in from..to {
        match tokens[j].kind {
            TokenKind::OpenBracket if j + 1 < to && is_year(&tokens[j + 1]) => {
                end = j;
                break;
            }
            TokenKind::OpenBracket => depth += 1,
            TokenKind::CloseBracket => depth -= 1,
            TokenKind::Number if depth == 0 && is_year(&tokens[j]) => {
                end = j;
                break;
            }
            _ => {}
        }
    }
    while end > from && tokens[end - 1].kind == TokenKind::Comma {
        end -= 1;
    }
    end
}

/// The last `ex` of `tokens[from..to)` that is not inside square brackets.
fn last_ex_outside_brackets(tokens: &[Token], from: usize, to: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut last = None;
    for (j, t) in tokens.iter().enumerate().take(to).skip(from) {
        match t.kind {
            TokenKind::OpenBracket => depth += 1,
            TokenKind::CloseBracket => depth -= 1,
            TokenKind::Word if depth == 0 && t.text == "ex" => last = Some(j),
            _ => {}
        }
    }
    last
}

/// The `]` closing the `[` at `open`, within `tokens[..to)`.
fn matching_bracket(tokens: &[Token], open: usize, to: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (j, t) in tokens.iter().enumerate().take(to).skip(open) {
        match t.kind {
            TokenKind::OpenBracket => depth += 1,
            TokenKind::CloseBracket => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            _ => {}
        }
    }
    None
}

/// Is `tokens[from..to)` nothing but author names: at least one surname-like word (a capital and
/// one more letter, or `d'Orbigny`-style — bare initials are no author run), lower-case words
/// only as particles, team separators, author suffixes or anonymous words, no numbers, colons or
/// nested brackets, no note word, no in-citation ("[Péron in] Lamarck"), and ending in a word or
/// a dot ("[Bethune-] Baker" and "[Lambillion &] Cabeau" are no author runs). `trailing_ex` admits
/// a final `ex` ("[Sawada ex] Goh").
pub(crate) fn looks_like_author_run(
    tokens: &[Token],
    from: usize,
    to: usize,
    trailing_ex: bool,
) -> bool {
    if from >= to || !matches!(tokens[to - 1].kind, TokenKind::Word | TokenKind::Dot) {
        return false;
    }
    let mut surname = false;
    for (j, t) in tokens.iter().enumerate().take(to).skip(from) {
        match t.kind {
            TokenKind::Word => {
                let word = t.text.as_str();
                let lower = word.to_lowercase();
                if lower == "in" || lower == "apud" {
                    return false;
                }
                if starts_upper(word) || is_elided_particle_surname(word) {
                    if BRACKET_NOTE_WORDS.contains(&lower.as_str()) {
                        return false;
                    }
                    surname |= word.chars().filter(|c| c.is_alphabetic()).count() >= 2;
                } else if !(is_particle(word)
                    || matches!(word, "et" | "and" | "y" | "al")
                    || AUTHOR_SUFFIXES.contains(&lower.as_str())
                    || is_anon_word(word)
                    || (trailing_ex && word == "ex" && j + 1 == to))
                {
                    return false;
                }
            }
            TokenKind::Dot | TokenKind::Comma | TokenKind::Ampersand => {}
            TokenKind::Other if t.text == "-" || t.text == "'" => {}
            _ => return false,
        }
    }
    surname
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::tokenize;

    fn parse_str(input: &str) -> AuthState {
        let tokens = tokenize(input);
        parse(&tokens, 0)
    }

    fn authors(state: &AuthState) -> &[String] {
        &state.combination.authors
    }

    // ---- basic surname/initials inversion -------------------------------------------

    #[test]
    fn walker_f_flips_to_f_walker() {
        assert_eq!(authors(&parse_str("Walker F")), &["F.Walker".to_string()]);
    }

    #[test]
    fn run_on_all_caps_list_flips_every_author() {
        // The star example from the brief: three "Surname Initial(s)" pairs run
        // together with no separators at all — every all-caps token is undotted, so
        // every one flips (Quirk 5).
        assert_eq!(
            authors(&parse_str("Balsamo M Fregni E Tongiorgi MA")),
            &[
                "M.Balsamo".to_string(),
                "E.Fregni".to_string(),
                "M.A.Tongiorgi".to_string()
            ]
        );
    }

    #[test]
    fn balsamo_m_todaro_ma_variant() {
        assert_eq!(
            authors(&parse_str("Balsamo M Todaro MA")),
            &["M.Balsamo".to_string(), "M.A.Todaro".to_string()]
        );
    }

    #[test]
    fn comma_form_walker_f_also_flips() {
        assert_eq!(authors(&parse_str("Walker, F.")), &["F.Walker".to_string()]);
        assert_eq!(authors(&parse_str("Walker, F")), &["F.Walker".to_string()]);
    }

    #[test]
    fn particle_chain_keeps_h_da_c_monteiro_together() {
        // "H.da C." followed by "Monteiro": the buffer ends with a particle-only tail
        // ("da"/"C." — endsWithParticleOnly guards on the PARTICLE word, not the
        // trailing initial), so no inversion fires; it stays one chained author.
        assert_eq!(
            authors(&parse_str("H. da C. Monteiro")),
            &["H.da C.Monteiro".to_string()]
        );
    }

    #[test]
    fn isolated_zhang_f_before_separator_still_flips() {
        // Verified against NameParserImplTest's
        // "... Zhang F & Pan Z-X in Zhang, F, Pan, Z-X, ..., 2016" -> combAuthors(...,
        // "F.Zhang", "Z-X.Pan") — "F" is immediately followed by "&" (a separator, not
        // another surname) and still flips. This directly contradicts the Java inline
        // comment on this branch (see the module doc comment's Quirk 5 note); ported to
        // match the verified behaviour.
        assert_eq!(
            authors(&parse_str("Zhang F & Pan Z-X")),
            &["F.Zhang".to_string(), "Z-X.Pan".to_string()]
        );
    }

    #[test]
    fn trailing_dotted_initials_keep_their_order() {
        // #24: "Sars G.O." used to flip only "G." onto the surname and leave "O." as an
        // author of its own, which invert_all then put in front: "O.G.Sars".
        assert_eq!(authors(&parse_str("Sars G.O.")), &["G.O.Sars".to_string()]);
        assert_eq!(authors(&parse_str("Sars G. O.")), &["G.O.Sars".to_string()]);
        assert_eq!(authors(&parse_str("Sars G.O")), &["G.O.Sars".to_string()]);
        assert_eq!(
            authors(&parse_str("de Souza J.I")),
            &["J.I.de Souza".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Smith A.B.C.")),
            &["A.B.C.Smith".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Sars G.O. & Smith A.B.")),
            &["G.O.Sars".to_string(), "A.B.Smith".to_string()]
        );
    }

    #[test]
    fn particle_surname_after_the_initials_keeps_them() {
        // #25: initials followed by a particle surname belong to that surname, the same
        // "Forename M. Surname" shape as "Roy L. Taylor" — not to the word in front.
        assert_eq!(
            authors(&parse_str("Gosewijn W.J. van Niewenhuizen")),
            &["Gosewijn W.J.van Niewenhuizen".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Dumas & Wagner Rafael M. de Souza")),
            &["Dumas".to_string(), "Wagner Rafael M.de Souza".to_string()]
        );
        assert_eq!(
            authors(&parse_str("W.J. de Wilde")),
            &["W.J.de Wilde".to_string()]
        );
        // A particle author with initials of its own after it is surname-first too, so
        // the initials in front stay with the surname in front.
        assert_eq!(
            authors(&parse_str("Zijlstra C. van Hoof R. and Cook R.")),
            &[
                "C.Zijlstra".to_string(),
                "R.van Hoof".to_string(),
                "R.Cook".to_string()
            ]
        );
    }

    #[test]
    fn particle_inside_trailing_initials_keeps_one_author() {
        // #26: "Sowerby J. de C." is James de Carle Sowerby, written like the
        // initials-first "J. de C. Sowerby" → "J.de C.Sowerby".
        assert_eq!(
            authors(&parse_str("Sowerby J. de C.")),
            &["J.de C.Sowerby".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Sowerby J.de C.")),
            &["J.de C.Sowerby".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Cicchino & Castro D. del C.")),
            &["Cicchino".to_string(), "D.del C.Castro".to_string()]
        );
    }

    #[test]
    fn spaced_undotted_last_initial_keeps_its_place() {
        // #27: a last initial with neither a dot nor contact with the one before it.
        assert_eq!(authors(&parse_str("Sars G. O")), &["G.O.Sars".to_string()]);
        assert_eq!(
            authors(&parse_str("Machingambi N. M, Dreyer L. L & Roets F.")),
            &[
                "N.M.Machingambi".to_string(),
                "L.L.Dreyer".to_string(),
                "F.Roets".to_string()
            ]
        );
        assert_eq!(
            authors(&parse_str("Sharma Y. P & Mehmood")),
            &["Y.P.Sharma".to_string(), "Mehmood".to_string()]
        );
        // Followed by a surname it may start the next author, so it is left alone.
        assert_eq!(
            authors(&parse_str("Balsamo M. F Tongiorgi")),
            &["M.Balsamo".to_string(), "F.Tongiorgi".to_string()]
        );
    }

    #[test]
    fn generation_after_trailing_initials_stays_behind_the_surname() {
        // A generation written after surname-first initials belongs to that surname:
        // "Sowerby G.B. II" was read as the initials "I.I." (I.I.G.B.Sowerby) and
        // "Stekhoven J.H. Jr" as a forename-initials-surname author.
        assert_eq!(
            authors(&parse_str("Sowerby G.B. II")),
            &["G.B.Sowerby II".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Sowerby G. III")),
            &["G.Sowerby III".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Sowerby G.B. I")),
            &["G.B.Sowerby I".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Schuurmans Stekhoven J.H. Jr")),
            &["J.H.Schuurmans Stekhoven Jr".to_string()]
        );
        assert_eq!(
            authors(&parse_str("TURNBOW R. H. JR., FRANKLIN R. T.")),
            &["R.H.Turnbow Jr.".to_string(), "R.T.Franklin".to_string()]
        );
        // A dotted "I." is still an initial ("Kim I." = I. Kim).
        assert_eq!(authors(&parse_str("Kim I.")), &["I.Kim".to_string()]);
    }

    #[test]
    fn several_middle_initials_before_a_surname_keep_one_author() {
        // #24: the same split turned "Roy G.O. Taylor" into "G.Roy" + "O.Taylor", while
        // "Roy L. Taylor" with one middle initial stayed a single author.
        assert_eq!(
            authors(&parse_str("Roy G.O. Taylor")),
            &["Roy G.O.Taylor".to_string()]
        );
    }

    #[test]
    fn middle_initial_surname_follows_keeps_one_author() {
        // "Roy L. Taylor": a DOTTED middle initial followed by a capitalised
        // surname-shaped word means this is ONE author with a spelled-out forename,
        // not an inversion.
        assert_eq!(
            authors(&parse_str("Calder & Roy L. Taylor")),
            &["Calder".to_string(), "Roy L.Taylor".to_string()]
        );
    }

    // ---- hyphenated initials ----------------------------------------------------------

    #[test]
    fn dotted_hyphenated_initials_preserve_case_and_dots() {
        assert_eq!(
            authors(&parse_str("Y.-j. Wang")),
            &["Y.-j.Wang".to_string()]
        );
        assert_eq!(
            authors(&parse_str("C.-K. Yang")),
            &["C.-K.Yang".to_string()]
        );
    }

    #[test]
    fn comma_inverted_hyphenated_initials() {
        assert_eq!(
            authors(&parse_str("Wang, Y.-j.")),
            &["Y.-j.Wang".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Yang, C.-K.")),
            &["C.-K.Yang".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Wang, Y.-j. & Liu, Z.-q.")),
            &["Y.-j.Wang".to_string(), "Z.-q.Liu".to_string()]
        );
    }

    // ---- generational suffix ------------------------------------------------------------

    #[test]
    fn generational_suffix_stays_upper_and_behind_surname() {
        assert_eq!(
            authors(&parse_str("Loeblich III")),
            &["Loeblich III".to_string()]
        );
    }

    #[test]
    fn generational_suffix_is_matched_case_insensitively_but_rendered_upper() {
        assert_eq!(
            authors(&parse_str("Loeblich Iii")),
            &["Loeblich III".to_string()]
        );
    }

    #[test]
    fn generational_suffix_with_year_and_basionym() {
        let s = parse_str("(Paulsen) Loeblich III, 1969");
        assert_eq!(s.basionym.authors, vec!["Paulsen".to_string()]);
        assert_eq!(s.combination.authors, vec!["Loeblich III".to_string()]);
        assert_eq!(s.combination.year, Some("1969".to_string()));
        assert!(s.basionym_present);
    }

    #[test]
    fn bare_initials_i_v_x_are_not_generational_suffixes() {
        // Single-letter I/V/X are genuine author initials, not generation-suffix Roman
        // numerals — GENERATIONAL_SUFFIXES deliberately excludes them, so these still go
        // through the ordinary (undotted, run-on) flip instead.
        assert_eq!(authors(&parse_str("Smith V")), &["V.Smith".to_string()]);
    }

    // ---- apostrophes ------------------------------------------------------------------

    #[test]
    fn dot_then_apostrophe_particle_glues_with_no_gap() {
        assert_eq!(
            authors(&parse_str("L.'t Mannetje")),
            &["L.'t Mannetje".to_string()]
        );
    }

    #[test]
    fn glued_apostrophe_inside_a_word_is_a_single_token_already() {
        assert_eq!(authors(&parse_str("M'Coy")), &["M'Coy".to_string()]);
        assert_eq!(
            authors(&parse_str("Abdallah & Sa'ad")),
            &["Abdallah".to_string(), "Sa'ad".to_string()]
        );
    }

    #[test]
    fn leading_apostrophe_particle_with_no_preceding_gap() {
        assert_eq!(authors(&parse_str("'t Hart")), &["'t Hart".to_string()]);
    }

    #[test]
    fn apostrophe_particle_preceded_by_a_space_gets_a_space_back() {
        assert_eq!(
            authors(&parse_str("Henk 't Hart")),
            &["Henk 't Hart".to_string()]
        );
    }

    #[test]
    fn question_mark_transcription_artefact_glues_silently() {
        assert_eq!(
            authors(&parse_str("Istv?nffi, 1898")),
            &["Istvnffi".to_string()]
        );
        assert_eq!(
            parse_str("Istv?nffi, 1898").combination.year,
            Some("1898".to_string())
        );
    }

    // ---- basionym / phase A ------------------------------------------------------------

    #[test]
    fn basionym_and_combination_authors_with_year() {
        let s = parse_str("(L.) L., 1753");
        assert_eq!(s.basionym.authors, vec!["L.".to_string()]);
        assert_eq!(s.combination.authors, vec!["L.".to_string()]);
        assert_eq!(s.combination.year, Some("1753".to_string()));
        assert!(s.basionym_present);
    }

    #[test]
    fn basionym_only_no_trailing_combination() {
        let s = parse_str("(Wang & Liu, 1996)");
        assert_eq!(
            s.basionym.authors,
            vec!["Wang".to_string(), "Liu".to_string()]
        );
        assert_eq!(s.basionym.year, Some("1996".to_string()));
        assert!(s.basionym_present);
        assert!(s.combination.authors.is_empty());
        assert_eq!(s.unparsed_from, -1);
    }

    #[test]
    fn basionym_bracketed_imprint_year() {
        let s = parse_str("(Peters, 1876 [1877])");
        assert_eq!(s.basionym.authors, vec!["Peters".to_string()]);
        assert_eq!(s.basionym.year, Some("1876".to_string()));
        assert_eq!(s.basionym.imprint_year, Some("1877".to_string()));
    }

    #[test]
    fn lowercase_only_parens_are_not_a_basionym_and_are_parked_unparsed() {
        // hasUpperWord guard: "(ilic)" has no upper-case WORD inside, so it is NOT read
        // as a basionym — it is captured as unparsed and skipped, and parsing continues
        // with the trailing "L." as the combination.
        let s = parse_str("(ilic) L.");
        assert!(!s.basionym_present);
        assert!(s.basionym.authors.is_empty());
        assert_eq!(s.unparsed_from, 0);
        assert_eq!(s.unparsed_text, Some("(ilic)".to_string()));
        assert_eq!(s.combination.authors, vec!["L.".to_string()]);
    }

    #[test]
    fn an_elided_particle_surname_is_a_basionym_author() {
        // `d'Orbigny` starts lower-case but is a surname, not the malformed `(ilic)` the
        // hasUpperWord guard exists for. Rejecting it parked (or, on a separately supplied
        // authorship, silently dropped) ~15k d'Orbigny / d'Archiac / d'Urv. basionyms.
        let s = parse_str("(d'Orbigny, 1826)");
        assert!(s.basionym_present);
        assert_eq!(s.basionym.authors, vec!["d'Orbigny".to_string()]);
        assert_eq!(s.basionym.year, Some("1826".to_string()));
        assert_eq!(s.unparsed_from, -1);

        let s = parse_str("(d'Urv.) Mill.");
        assert_eq!(s.basionym.authors, vec!["d'Urv.".to_string()]);
        assert_eq!(s.combination.authors, vec!["Mill.".to_string()]);
    }

    #[test]
    fn basionym_colon_sanctioning_is_kept_on_the_basionym() {
        // "(Wulfen : Fr.)": the colon inside the basionym parens separates the original author
        // from the basionym's sanctioning author. Java dropped it.
        let s = parse_str("(Wulfen : Fr.) Schum.");
        assert_eq!(s.basionym.authors, vec!["Wulfen".to_string()]);
        assert_eq!(s.basionym.sanctioning_author.as_deref(), Some("Fr."));
        assert_eq!(s.combination.authors, vec!["Schum.".to_string()]);
        assert_eq!(s.combination.sanctioning_author, None);
    }

    // ---- sanctioning author (phase B, top-level colon) --------------------------------

    #[test]
    fn top_level_colon_splits_off_sanctioning_author() {
        let s = parse_str("L. : Fr.");
        assert_eq!(s.combination.authors, vec!["L.".to_string()]);
        assert_eq!(s.combination.sanctioning_author, Some("Fr.".to_string()));
    }

    #[test]
    fn a_basionym_keeps_only_fries_or_persoon_after_its_colon() {
        // without the abbreviation's dot too
        let s = parse_str("(Pers. : Fr)");
        assert_eq!(s.basionym.sanctioning_author.as_deref(), Some("Fr."));
        // a colon before anyone else is no sanctioning
        let s = parse_str("(Baba 1949: Burn 1962)");
        assert_eq!(s.basionym.authors, vec!["Baba".to_string()]);
        assert_eq!(s.basionym.sanctioning_author, None);
    }

    #[test]
    fn sanctioning_authors_are_fries_and_persoon() {
        for (a, cited) in [
            ("Fr.", "Fr."),
            ("Fr", "Fr."),
            ("Fr..", "Fr."),
            ("Fries", "Fr."),
            ("FR.", "Fr."),
            ("Pers.", "Pers."),
            ("Pers", "Pers."),
            ("Persoon", "Pers."),
        ] {
            assert_eq!(sanctioning_author(a), Some(cited), "{a}");
        }
        for a in [
            "Fritsch",
            "Persson",
            "2ller",
            "Burn",
            "R.E.Fr.",
            "H7 str.",
            "Fr.var.alba",
        ] {
            assert!(!is_sanctioning_author(a), "{a}");
        }
    }

    #[test]
    fn pers_colon_fr_sanctioning() {
        let s = parse_str("Pers. : Fr.");
        assert_eq!(s.combination.authors, vec!["Pers.".to_string()]);
        assert_eq!(s.combination.sanctioning_author, Some("Fr.".to_string()));
        let s = parse_str("Pers. : Fries");
        assert_eq!(s.combination.sanctioning_author, Some("Fr.".to_string()));
    }

    #[test]
    fn a_colon_before_anyone_else_is_left_unparsed() {
        let s = parse_str("Günther, 1875: 231 (fide Smith, 1943)");
        assert_eq!(s.combination.authors, vec!["Günther".to_string()]);
        assert_eq!(s.combination.year, Some("1875".to_string()));
        assert_eq!(s.combination.sanctioning_author, None);
        assert_eq!(s.unparsed_text.as_deref(), Some("231 (fide Smith, 1943)"));
    }

    // ---- years --------------------------------------------------------------------------

    #[test]
    fn plain_year_only() {
        let s = parse_str("1771");
        assert_eq!(s.combination.year, Some("1771".to_string()));
        assert!(s.combination.authors.is_empty());
    }

    #[test]
    fn second_plain_year_becomes_imprint_year() {
        // No brackets at all: "Ehrenberg, 1870, 1869" — second plain year is the
        // imprint year (first-wins for the main year).
        let s = parse_str("Ehrenberg, 1870, 1869");
        assert_eq!(s.combination.authors, vec!["Ehrenberg".to_string()]);
        assert_eq!(s.combination.year, Some("1870".to_string()));
        assert_eq!(s.combination.imprint_year, Some("1869".to_string()));
    }

    #[test]
    fn unquoted_bracketed_year_is_imprint_year() {
        let s = parse_str("Storr, 1970 [1969]");
        assert_eq!(s.combination.authors, vec!["Storr".to_string()]);
        assert_eq!(s.combination.year, Some("1970".to_string()));
        assert_eq!(s.combination.imprint_year, Some("1969".to_string()));
    }

    #[test]
    fn a_bracketed_year_on_its_own_is_the_year() {
        // the actual year, established from external evidence
        let s = parse_str("Fruhstorfer, [1912]");
        assert_eq!(s.combination.authors, vec!["Fruhstorfer".to_string()]);
        assert_eq!(s.combination.year, Some("1912".to_string()));
        assert!(s.combination.bracketed_year);
        assert_eq!(s.combination.imprint_year, None);
        // a plain year is not bracketed, nor is the one an imprint year follows
        assert!(!parse_str("Fruhstorfer, 1912").combination.bracketed_year);
        assert!(!parse_str("Storr, 1970 [1969]").combination.bracketed_year);
        // a bracketed range keeps its first year, bracketed
        let s = parse_str("(Hübner, [1819-1822])");
        assert_eq!(s.basionym.year, Some("1819".to_string()));
        assert!(s.basionym.bracketed_year);
    }

    #[test]
    fn year_range_with_hyphen_keeps_first_year_and_sets_flag() {
        let s = parse_str("Smith, 1845-1847");
        assert_eq!(s.combination.year, Some("1845".to_string()));
        assert!(s.year_range);
    }

    #[test]
    fn year_range_with_short_second_year_and_slash() {
        let s = parse_str("Smith, 1987/92");
        assert_eq!(s.combination.year, Some("1987".to_string()));
        assert!(s.year_range);
    }

    #[test]
    fn non_range_year_does_not_set_year_range_flag() {
        let s = parse_str("Smith, 1987");
        assert_eq!(s.combination.year, Some("1987".to_string()));
        assert!(!s.year_range);
    }

    #[test]
    fn uncertain_trailing_question_mark_folds_into_year() {
        let s = parse_str("Smith, 198?");
        assert_eq!(s.combination.year, Some("198?".to_string()));
    }

    #[test]
    fn trailing_year_disambiguator_letter_stays_with_the_year() {
        let s = parse_str("Smith, 1935h");
        assert_eq!(s.combination.year, Some("1935h".to_string()));
        assert_eq!(s.combination.authors, vec!["Smith".to_string()]);
        // spaced it is dropped, as is the OCR artefact "193k7"
        assert_eq!(
            parse_str("Smith, 1935 h").combination.year,
            Some("1935".to_string())
        );
    }

    #[test]
    fn short_number_that_is_not_year_shaped_is_silently_dropped() {
        // A 1-2 digit number doesn't match the year branch (3-4 digits required) and
        // isn't any other token kind either, so it falls through to the catch-all and
        // is silently dropped rather than glued into the author text.
        let s = parse_str("Smith 12");
        assert_eq!(s.combination.authors, vec!["Smith".to_string()]);
        assert_eq!(s.combination.year, None);
    }

    // ---- ex-authors ---------------------------------------------------------------------

    #[test]
    fn ex_author_split() {
        let s = parse_str("Wedd. ex Sch. Bip.");
        assert_eq!(s.combination.ex_authors, vec!["Wedd.".to_string()]);
        assert_eq!(s.combination.authors, vec!["Sch.Bip.".to_string()]);
    }

    #[test]
    fn hort_ex_author_already_normalised_by_stripandstash() {
        // NB: the "Hort."/"hortus(a)" -> lower-case "hort." normalisation is
        // StripAndStash's job (a separate, already-ported stage) — by the time
        // AuthorshipParser sees tokens the word is already "hort.". This test exercises
        // AuthorshipParser's own ex-author handling directly on that post-normalisation
        // form, not the raw "Hort. ex Vilmorin" input.
        let s = parse_str("hort. ex Vilmorin");
        assert_eq!(s.combination.ex_authors, vec!["hort.".to_string()]);
        assert_eq!(s.combination.authors, vec!["Vilmorin".to_string()]);
    }

    // ---- suffixes (AUTHOR_SUFFIXES dual case-discipline) --------------------------------

    #[test]
    fn dot_glued_filius_chains_case_sensitively_no_separator() {
        assert_eq!(authors(&parse_str("L.f")), &["L.f".to_string()]);
    }

    #[test]
    fn spaced_filius_chains_with_a_separating_space() {
        assert_eq!(authors(&parse_str("Hooker f.")), &["Hooker f.".to_string()]);
    }

    #[test]
    fn bis_suffix_chains_onto_the_surname() {
        assert_eq!(
            authors(&parse_str("Yong Wang bis")),
            &["Yong Wang bis".to_string()]
        );
        assert_eq!(
            authors(&parse_str("A.Murray bis")),
            &["A.Murray bis".to_string()]
        );
    }

    #[test]
    fn lone_suffix_after_comma_attaches_to_the_previous_completed_author() {
        // Constructed to exercise the case-insensitive standalone-after-separator
        // branch specifically (Quirk 2): after the COMMA flush, `cur` is empty and
        // "jr" arrives as a fresh top-level token (not chained from "Smith" within the
        // same pass), so it hits the `cur.is_empty() && !authors.is_empty()` arm which
        // pops the last author, appends a trailing dot if missing, then glues "jr" —
        // this is a structurally distinct code path from the chain sub-loop exercised
        // by `bis_suffix_chains_onto_the_surname` above (verified by tracing the Java
        // source; no directly analogous assertion exists in `NameParserImplTest` or the
        // corpus for this exact input).
        let s = parse_str("Smith, jr");
        assert_eq!(s.combination.authors, vec!["Smith.jr".to_string()]);
    }

    #[test]
    fn author_suffixes_case_insensitive_lone_branch_accepts_mixed_case_too() {
        // "jR" (lower-case first letter, so it does NOT hit the surname/upper-case
        // branch first — that branch would otherwise intercept anything starting
        // upper-case, e.g. a fully-capitalised "JR", before the lone-suffix branch ever
        // gets a look) still matches AUTHOR_SUFFIXES via the case-insensitive
        // `.to_lowercase()` comparison, and is glued on using its ORIGINAL casing.
        assert_eq!(authors(&parse_str("Smith, jR")), &["Smith.jR".to_string()]);
    }

    // ---- semicolon-separated citation list ----------------------------------------------

    #[test]
    fn semicolon_separated_citation_list() {
        assert_eq!(
            authors(&parse_str("Choi,J.H.; Im,W.T.; Yoo,J.S.")),
            &[
                "J.H.Choi".to_string(),
                "W.T.Im".to_string(),
                "J.S.Yoo".to_string()
            ]
        );
    }

    // ---- slash between authors -----------------------------------------------------------

    #[test]
    fn slash_between_two_authors_stays_glued() {
        assert_eq!(
            authors(&parse_str("Smith/Jones")),
            &["Smith/Jones".to_string()]
        );
    }

    // ---- malformed / catch-all ------------------------------------------------------------

    #[test]
    fn stray_unmatched_open_paren_is_silently_skipped() {
        let s = parse_str("Wedd. ex Sch. Bip. (");
        assert_eq!(s.combination.ex_authors, vec!["Wedd.".to_string()]);
        assert_eq!(s.combination.authors, vec!["Sch.Bip.".to_string()]);
    }

    #[test]
    fn diacritic_surname_chains_through_dot() {
        assert_eq!(authors(&parse_str("Müll.Arg.")), &["Müll.Arg.".to_string()]);
    }

    #[test]
    fn all_caps_long_surname_is_title_cased() {
        let s = parse_str("FISCHER 1885");
        assert_eq!(s.combination.authors, vec!["Fischer".to_string()]);
        assert_eq!(s.combination.year, Some("1885".to_string()));
    }

    #[test]
    fn all_caps_mc_surname_keeps_its_second_capital() {
        let s = parse_str("WILSON & MCCRANIE 1982");
        assert_eq!(authors(&s), &["Wilson".to_string(), "McCranie".to_string()]);
        // an acronym is no Mc name; Mac is left alone, it is both Macdonald and MacDonald
        assert_eq!(authors(&parse_str("MACDONALD")), &["Macdonald".to_string()]);
    }

    #[test]
    fn all_caps_particle_takes_its_usual_case() {
        for (raw, author) in [
            ("DE SAUSSURE", "de Saussure"),
            ("VAN DER WULP", "van der Wulp"),
            ("DE VIS", "de Vis"),
            ("DI IORIO", "Di Iorio"),
            ("DE DALLA TORRE", "de Dalla Torre"),
            ("LE CONTE", "Le Conte"),
            ("DE LA TORRE", "de la Torre"),
            ("VAN DEN BOSCH", "van den Bosch"),
            // inside a name (#123)
            ("LIDTH DE JEUDE", "Lidth de Jeude"),
            ("NIETO-MONTES DE OCA", "Nieto-Montes de Oca"),
            ("THYS VAN DEN AUDENAERDE", "Thys van den Audenaerde"),
            ("BAUDI DI SELVE", "Baudi di Selve"),
            ("BORY DE ST. VINCENT", "Bory de St.Vincent"),
        ] {
            assert_eq!(authors(&parse_str(raw)), &[author.to_string()], "{raw}");
        }
        // before a mixed-case surname it may be initials
        assert_eq!(
            authors(&parse_str("DE Saussure")),
            &["DE Saussure".to_string()]
        );
    }

    #[test]
    fn short_all_caps_word_is_kept_as_initials_not_title_cased() {
        // normaliseAuthorCase only title-cases ALL-CAPS words of length >= 4; "MA" (2
        // chars) stays untouched, matching its role as initials rather than a shouted
        // surname.
        assert_eq!(
            authors(&parse_str("Balsamo M Todaro MA")),
            &["M.Balsamo".to_string(), "M.A.Todaro".to_string()]
        );
    }

    // ---- particles -----------------------------------------------------------------------

    #[test]
    fn van_der_particle_chain_stays_lower_case() {
        assert_eq!(
            authors(&parse_str("van der Wulp")),
            &["van der Wulp".to_string()]
        );
    }

    #[test]
    fn capitalised_van_particle_chain() {
        assert_eq!(
            authors(&parse_str("Van de Putte")),
            &["Van de Putte".to_string()]
        );
    }

    // ---- multi-author separators ----------------------------------------------------------

    #[test]
    fn ampersand_and_et_and_y_separators() {
        assert_eq!(
            authors(&parse_str("Xing, Yan & Yin")),
            &["Xing".to_string(), "Yan".to_string(), "Yin".to_string()]
        );
        // a y between two surnames is one person; it separates where the string shows two
        assert_eq!(
            authors(&parse_str("Martinez y Saez")),
            &["Martinez y Saez".to_string()]
        );
        assert_eq!(
            authors(&parse_str("Ruiz-Carranza y Lynch")),
            &["Ruiz-Carranza".to_string(), "Lynch".to_string()]
        );
        // an & before an earlier year belongs to another team: this y closes a list
        assert_eq!(
            authors(&parse_str("Isbrücker & Nico, 1992 Nijssen, Ortega y Nico")),
            &["Isbrücker", "Nico", "Nijssen", "Ortega", "Nico"].map(String::from)
        );
    }

    #[test]
    fn literal_or_is_not_a_recognised_separator() {
        // "or" is not "and"/"et"/"y"/"&" — it glues into a single literal author string.
        assert_eq!(
            authors(&parse_str("Jarocki or Schinz")),
            &["Jarocki or Schinz".to_string()]
        );
    }

    // ---- edge cases / dead-code confirmation ----------------------------------------------

    #[test]
    fn empty_span_returns_a_fully_default_state_without_panicking() {
        let tokens = tokenize("Aus bus");
        // `from == tokens.len()`: both phase-A and phase-B guards are false, so phase C's
        // guard is also false on entry (see the module doc comment) — nothing panics and
        // nothing is recorded as unparsed.
        let s = parse(&tokens, tokens.len());
        assert!(s.combination.authors.is_empty());
        assert_eq!(s.unparsed_from, -1);
        assert_eq!(s.unparsed_text, None);
    }

    #[test]
    fn phase_c_never_fires_a_regression_pin() {
        // Phase B unconditionally sets `i = n` whenever it runs, and it runs whenever
        // `i < n` on entry — so by construction `i == n` on every path through `parse`,
        // meaning Phase C's own `if i < n` can never be true. This is a regression pin
        // for that observation across a handful of shapes that might plausibly have
        // been thought to reach it (a trailing unmatched paren, a basionym-only input, a
        // combination with a sanctioning author).
        // NB: "(ilic) L." is deliberately NOT in this list — it sets `unparsed_from`
        // too, but via Phase A's own malformed-basionym guard (`hasUpperWord` failing),
        // a completely different branch from Phase C; see
        // `lowercase_only_parens_are_not_a_basionym_and_are_parked_unparsed` above.
        for input in ["Wedd. ex Sch. Bip. (", "(Wang & Liu, 1996)", "L. : Fr."] {
            let s = parse_str(input);
            assert_eq!(
                s.unparsed_from, -1,
                "input {input:?} unexpectedly hit phase C"
            );
        }
    }
}

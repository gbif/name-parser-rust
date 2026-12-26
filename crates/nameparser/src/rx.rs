// SPDX-License-Identifier: Apache-2.0
//! Drop-in [`Regex`] and [`FancyRegex`] for the pipeline's patterns: the engines of the `regex` and
//! `fancy-regex` crates behind a cheap test that tells, for most names and most patterns, that there
//! is no match.
//!
//! A name runs through some 150 pattern searches, nearly all of which look for something rare — a
//! strain code, a manuscript note, a mangled quote — and find nothing. Each used to cost a full
//! search (0.2 µs, up to 3 µs in the backtracking engine), and the first one the compilation of the
//! pattern. Here every pattern is first reduced to what any match of it must contain, see [`Needs`]:
//! `\s+(?:str|strain)\b` needs a blank followed by an `s`, an `s` followed by a `t`, and a `t`
//! followed by an `r`. A haystack without one of these cannot match, so the engine is not asked, and
//! a pattern no name has asked for is never compiled.
//!
//! This never changes a result. The condition is derived from the syntax tree of the pattern, not
//! written by hand, and it is only ever *necessary*: where the derivation knows nothing about a
//! construct it demands nothing. The unit tests check it against the engines on the whole corpus:
//! compiled for them, every rejection is verified (`Regex::rejects`).

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::OnceLock;

use fancy_regex::Expr;
use regex_syntax::hir::{Class, Hir, HirKind};

pub(crate) use regex::{Captures, Match, Replacer};

// ---- what a haystack contains ----------------------------------------------------------------

/// Number of character groups [`group`] tells apart in the pairs, one bit each of a `u64`.
const GROUPS: usize = 64;

/// The group of a byte: every ASCII letter is its own, the other characters share a few. All bytes
/// of a non-ASCII character are one group, so a character next to another is always a byte of its
/// group next to a byte of the other's.
const fn group(b: u8) -> u8 {
    match b {
        b'a'..=b'z' => b - b'a',
        b'A'..=b'Z' => b - b'A' + 26,
        b'\t'..=b'\r' | b' ' => 52,
        b'0'..=b'9' => 53,
        b'.' => 54,
        b',' => 55,
        b'(' | b'[' => 56,
        b')' | b']' => 57,
        b'\'' | b'"' => 58,
        b'-' => 59,
        b'?' => 60,
        b'&' => 61,
        0x80..=0xFF => 62,
        _ => 63,
    }
}

const GROUP_OF: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut b = 0;
    while b < 256 {
        t[b] = group(b as u8);
        b += 1;
    }
    t
};

/// How often a character of the group occurs in a name, per mille — only to try the most telling
/// condition first, so a rough guess is good enough.
const fn frequency(group: u8) -> f32 {
    match group {
        0..=25 => 30.0,
        26..=51 => 4.0,
        52 => 120.0,
        53 => 30.0,
        54 | 55 => 15.0,
        56 | 57 | 62 => 8.0,
        61 => 4.0,
        _ => 1.0,
    }
}

/// The bit of an ASCII character in a set of characters. Bit 0 stands for all others (and for NUL,
/// which is no loss: it only makes the set larger).
const fn bit(b: u8) -> u128 {
    if b < 0x80 {
        1 << b
    } else {
        1
    }
}

/// Haystacks longer than this are searched without asking first.
const MAX_HAYSTACK: usize = 256;

/// The characters of a haystack and its pairs of neighbours, with a copy of the haystack to
/// recognise it again: most searches run on the same string as the one before.
struct Signature {
    len: usize,
    text: [u8; MAX_HAYSTACK],
    chars: u128,
    /// For each group the groups that follow it somewhere in the haystack.
    after: [u64; GROUPS],
    /// For each group the groups that precede it.
    before: [u64; GROUPS],
}

impl Signature {
    const EMPTY: Signature = Signature {
        len: 0,
        text: [0; MAX_HAYSTACK],
        chars: 0,
        after: [0; GROUPS],
        before: [0; GROUPS],
    };

    fn read(&mut self, haystack: &[u8]) {
        self.len = haystack.len();
        self.text[..haystack.len()].copy_from_slice(haystack);
        self.chars = 0;
        self.after = [0; GROUPS];
        self.before = [0; GROUPS];
        let mut previous: Option<u8> = None;
        for &b in haystack {
            self.chars |= bit(b);
            let g = GROUP_OF[b as usize];
            if let Some(p) = previous {
                self.after[p as usize] |= 1u64 << g;
                self.before[g as usize] |= 1u64 << p;
            }
            previous = Some(g);
        }
    }

    fn is_of(&self, haystack: &[u8]) -> bool {
        self.len == haystack.len() && self.text[..self.len] == *haystack
    }
}

/// Strings of different length do not evict each other: a step often searches the name and a part
/// of it in turn.
const SLOTS: usize = 4;

thread_local! {
    static SIGNATURES: RefCell<[Signature; SLOTS]> =
        const { RefCell::new([const { Signature::EMPTY }; SLOTS]) };
}

// ---- what a pattern needs --------------------------------------------------------------------

/// Something a match must contain. The weight is the number of times it is expected in a text of
/// 1000 characters: the lower, the more telling.
enum Need {
    /// One of these characters.
    Char { of: u128, weight: f32 },
    /// Two neighbours, looked up from the side with fewer groups: a character of one of `groups`,
    /// and one of `next` after it (or before it).
    Pair {
        groups: Box<[u8]>,
        next: u64,
        next_is_after: bool,
        weight: f32,
    },
    /// All needs of at least one of the branches of an alternation, none of which is empty.
    Either {
        one_of: OneOf,
        branches: Vec<Needs>,
        weight: f32,
    },
}

impl Need {
    fn char(of: u128) -> Need {
        let weight = expected(groups(of));
        Need::Char { of, weight }
    }

    /// A character of `left` directly before one of `right`.
    fn pair(left: u128, right: u128) -> Need {
        let (left, right) = (groups(left), groups(right));
        let next_is_after = left.count_ones() <= right.count_ones();
        let (few, next) = if next_is_after {
            (left, right)
        } else {
            (right, left)
        };
        Need::Pair {
            groups: (0..GROUPS as u8).filter(|g| few & (1 << g) != 0).collect(),
            next,
            next_is_after,
            weight: expected(left) * expected(right) / 1000.0,
        }
    }

    fn weight(&self) -> f32 {
        match self {
            Need::Char { weight, .. } | Need::Pair { weight, .. } | Need::Either { weight, .. } => {
                *weight
            }
        }
    }

    fn is_met(&self, s: &Signature) -> bool {
        match self {
            Need::Char { of, .. } => s.chars & of != 0,
            Need::Pair {
                groups,
                next,
                next_is_after,
                ..
            } => {
                let neighbours = if *next_is_after { &s.after } else { &s.before };
                groups.iter().any(|&g| neighbours[g as usize] & next != 0)
            }
            Need::Either {
                one_of, branches, ..
            } => one_of.is_met(s) && branches.iter().any(|needs| needs.are_met(s)),
        }
    }
}

/// The most telling need of every branch of an alternation in one flat list, asked before the
/// branches one by one: hardly any name has one of them.
#[derive(Default)]
struct OneOf {
    chars: u128,
    /// The groups that may follow a group, for one branch or another.
    after: Vec<(u8, u64)>,
    /// The groups that may precede a group.
    before: Vec<(u8, u64)>,
}

impl OneOf {
    fn of(branches: &[Needs]) -> OneOf {
        let mut one_of = OneOf::default();
        for branch in branches {
            let telling = branch
                .others
                .iter()
                .min_by(|a, b| a.weight().total_cmp(&b.weight()));
            match telling {
                Some(need) => one_of.add(need),
                None => one_of.chars |= branch.all,
            }
        }
        one_of
    }

    fn add(&mut self, need: &Need) {
        match need {
            Need::Char { of, .. } => self.chars |= of,
            Need::Pair {
                groups,
                next,
                next_is_after,
                ..
            } => {
                let list = if *next_is_after {
                    &mut self.after
                } else {
                    &mut self.before
                };
                for &g in groups {
                    merge(list, g, *next);
                }
            }
            Need::Either { one_of, .. } => {
                self.chars |= one_of.chars;
                for &(g, next) in &one_of.after {
                    merge(&mut self.after, g, next);
                }
                for &(g, next) in &one_of.before {
                    merge(&mut self.before, g, next);
                }
            }
        }
    }

    fn is_met(&self, s: &Signature) -> bool {
        s.chars & self.chars != 0
            || self
                .after
                .iter()
                .any(|&(g, next)| s.after[g as usize] & next != 0)
            || self
                .before
                .iter()
                .any(|&(g, next)| s.before[g as usize] & next != 0)
    }
}

fn merge(list: &mut Vec<(u8, u64)>, group: u8, next: u64) {
    match list.iter_mut().find(|(g, _)| *g == group) {
        Some((_, n)) => *n |= next,
        None => list.push((group, next)),
    }
}

/// More conditions than this rarely tell anything new.
const MAX_NEEDS: usize = 6;

/// Everything a match must contain, as far as it is worth asking for.
#[derive(Default)]
struct Needs {
    /// Characters that must all be there.
    all: u128,
    /// The other needs, the most telling first.
    others: Box<[Need]>,
    /// The weight of the most telling one.
    weight: f32,
}

impl Needs {
    fn of(needs: Vec<Need>) -> Needs {
        let weight = needs.iter().map(Need::weight).fold(f32::MAX, f32::min);
        let mut all = 0;
        let mut others = Vec::with_capacity(needs.len());
        for need in needs {
            match need {
                Need::Char { of, .. } if of.count_ones() == 1 => all |= of,
                other => others.push(other),
            }
        }
        others.sort_by(|a, b| a.weight().total_cmp(&b.weight()));
        others.truncate(MAX_NEEDS);
        Needs {
            all,
            others: others.into_boxed_slice(),
            weight,
        }
    }

    fn is_empty(&self) -> bool {
        self.all == 0 && self.others.is_empty()
    }

    fn are_met(&self, s: &Signature) -> bool {
        self.all & !s.chars == 0 && self.others.iter().all(|need| need.is_met(s))
    }

    /// Whether the haystack lacks something every match needs.
    fn reject(&self, haystack: &str) -> bool {
        let haystack = haystack.as_bytes();
        if haystack.len() > MAX_HAYSTACK || self.is_empty() {
            return false;
        }
        SIGNATURES.with_borrow_mut(|slots| {
            let signature = &mut slots[haystack.len() % SLOTS];
            if !signature.is_of(haystack) {
                signature.read(haystack);
            }
            !self.are_met(signature)
        })
    }
}

/// How many characters of these groups are expected in a text of 1000.
fn expected(groups: u64) -> f32 {
    (0..GROUPS as u8)
        .filter(|g| groups & (1 << g) != 0)
        .map(frequency)
        .sum()
}

/// The groups of a set of characters.
fn groups(set: u128) -> u64 {
    let mut g = if set & 1 != 0 { 1 << 62 | 1 << 63 } else { 0 };
    for b in 1..0x80u8 {
        if set & (1 << b) != 0 {
            g |= 1 << group(b);
        }
    }
    g
}

const ANY: u128 = u128::MAX;

/// What is known about the texts a part of a pattern matches. Every field errs on the side of
/// allowing too much.
struct Part {
    /// May match without consuming anything.
    nullable: bool,
    /// What its first character may be, if it consumes any; for a look-ahead, what must follow.
    first: u128,
    /// What its last character may be, if it consumes any; for a look-behind, what must precede.
    last: u128,
    /// A look-ahead / look-behind, which consumes nothing but tells about its neighbour.
    ahead: bool,
    behind: bool,
    /// Each of these is met by every haystack the part matches in.
    needs: Vec<Need>,
}

impl Part {
    /// Consumes nothing and tells nothing: an anchor, a word boundary, a negative look-around.
    fn empty() -> Part {
        Part {
            nullable: true,
            first: 0,
            last: 0,
            ahead: false,
            behind: false,
            needs: Vec::new(),
        }
    }

    /// Something this module does not understand.
    fn unknown() -> Part {
        Part {
            first: ANY,
            last: ANY,
            ..Part::empty()
        }
    }

    fn one_of(set: u128) -> Part {
        Part {
            nullable: false,
            first: set,
            last: set,
            needs: vec![Need::char(set)],
            ..Part::empty()
        }
    }

    fn concat(parts: impl IntoIterator<Item = Part>) -> Part {
        let mut all = Part::empty();
        // what the character before the next part may be, once there must be one
        let mut before: Option<u128> = None;
        for p in parts {
            if p.ahead {
                if let Some(before) = before {
                    all.needs.push(Need::pair(before, p.first));
                }
                all.needs.extend(p.needs);
                continue;
            }
            if p.behind {
                before = Some(before.map_or(p.last, |b| b & p.last));
                all.needs.extend(p.needs);
                continue;
            }
            if let (Some(before), false) = (before, p.nullable) {
                all.needs.push(Need::pair(before, p.first));
            }
            before = match before {
                Some(b) if p.nullable => Some(b | p.last),
                None if p.nullable => None,
                _ => Some(p.last),
            };
            if all.nullable {
                all.first |= p.first;
            }
            all.last = if p.nullable {
                all.last | p.last
            } else {
                p.last
            };
            all.nullable &= p.nullable;
            all.needs.extend(p.needs);
        }
        all
    }

    fn alternation(parts: Vec<Part>) -> Part {
        let mut all = Part {
            nullable: false,
            ..Part::empty()
        };
        let mut branches: Vec<Needs> = Vec::with_capacity(parts.len());
        for p in parts {
            if !(p.ahead || p.behind) {
                all.first |= p.first;
                all.last |= p.last;
            }
            all.nullable |= p.nullable;
            branches.push(Needs::of(p.needs));
        }
        if !branches.iter().any(Needs::is_empty) {
            let weight = branches.iter().map(|b| b.weight).sum();
            all.needs.push(Need::Either {
                one_of: OneOf::of(&branches),
                branches,
                weight,
            });
        }
        all
    }

    fn repeat(mut self, min: usize) -> Part {
        if self.ahead || self.behind {
            return Part::empty();
        }
        if min == 0 {
            self.nullable = true;
            self.needs.clear();
        } else if min > 1 && !self.nullable {
            self.needs.push(Need::pair(self.last, self.first));
        }
        self
    }
}

fn part_of_hir(hir: &Hir) -> Part {
    match hir.kind() {
        HirKind::Empty | HirKind::Look(_) => Part::empty(),
        HirKind::Literal(l) => Part::concat(l.0.iter().map(|&b| Part::one_of(bit(b)))),
        HirKind::Class(class) => {
            let mut set = 0u128;
            let mut add = |start: u32, end: u32| {
                for b in start..=end.min(0x7F) {
                    set |= bit(b as u8);
                }
                if end > 0x7F {
                    set |= 1;
                }
            };
            match class {
                Class::Unicode(c) => c.iter().for_each(|r| add(r.start() as u32, r.end() as u32)),
                Class::Bytes(c) => c.iter().for_each(|r| add(r.start() as u32, r.end() as u32)),
            }
            Part::one_of(set)
        }
        HirKind::Repetition(r) => part_of_hir(&r.sub).repeat(r.min as usize),
        HirKind::Capture(c) => part_of_hir(&c.sub),
        HirKind::Concat(subs) => Part::concat(subs.iter().map(part_of_hir)),
        HirKind::Alternation(subs) => Part::alternation(subs.iter().map(part_of_hir).collect()),
    }
}

/// A piece `fancy-regex` hands to the `regex` crate, or a literal.
fn part_of_pattern(pattern: &str, ignore_case: bool) -> Part {
    let flag = if ignore_case { "(?i)" } else { "" };
    match regex_syntax::parse(&format!("{flag}(?:{pattern})")) {
        Ok(hir) => part_of_hir(&hir),
        Err(_) => Part::unknown(),
    }
}

fn part_of_expr(expr: &Expr) -> Part {
    use fancy_regex::LookAround::{LookAhead, LookAheadNeg, LookBehind, LookBehindNeg};
    match expr {
        Expr::Empty | Expr::Assertion(_) | Expr::LookAround(_, LookAheadNeg | LookBehindNeg) => {
            Part::empty()
        }
        Expr::Literal { val, casei } => part_of_pattern(&regex_syntax::escape(val), *casei),
        Expr::Delegate { inner, casei } => part_of_pattern(inner, *casei),
        Expr::Concat(parts) => Part::concat(parts.iter().map(part_of_expr)),
        Expr::Alt(parts) => Part::alternation(parts.iter().map(part_of_expr).collect()),
        Expr::Group(inner) => part_of_expr(inner),
        Expr::AtomicGroup(inner) => part_of_expr(inner),
        Expr::Repeat { child, lo, .. } => part_of_expr(child).repeat(*lo),
        Expr::LookAround(inner, direction @ (LookAhead | LookBehind)) => {
            let inner = part_of_expr(inner);
            // tells about its neighbour only if there must be one
            let certain = !inner.nullable;
            Part {
                nullable: true,
                ahead: certain && matches!(direction, LookAhead),
                behind: certain && matches!(direction, LookBehind),
                first: if certain { inner.first } else { 0 },
                last: if certain { inner.last } else { 0 },
                needs: inner.needs,
            }
        }
        _ => Part::unknown(),
    }
}

// ---- the two engines -------------------------------------------------------------------------

/// [`regex::Regex`] behind its [`Needs`], compiled when first asked.
pub(crate) struct Regex {
    pattern: Box<str>,
    needs: Needs,
    engine: OnceLock<regex::Regex>,
}

impl Regex {
    /// Fails on a syntax error, like [`regex::Regex::new`]; the size limit is only checked when the
    /// pattern is compiled, on first use.
    pub(crate) fn new(pattern: &str) -> Result<Regex, Box<regex_syntax::Error>> {
        let hir = regex_syntax::parse(pattern).map_err(Box::new)?;
        Ok(Regex {
            pattern: pattern.into(),
            needs: Needs::of(part_of_hir(&hir).needs),
            engine: OnceLock::new(),
        })
    }

    fn engine(&self) -> &regex::Regex {
        self.engine
            .get_or_init(|| regex::Regex::new(&self.pattern).expect("pattern within size limit"))
    }

    fn rejects(&self, haystack: &str) -> bool {
        let rejects = self.needs.reject(haystack);
        #[cfg(test)]
        assert!(
            !rejects || !self.engine().is_match(haystack),
            "prefilter rejects a match of {} in {haystack:?}",
            self.pattern
        );
        rejects
    }

    pub(crate) fn is_match(&self, haystack: &str) -> bool {
        !self.rejects(haystack) && self.engine().is_match(haystack)
    }

    pub(crate) fn find<'h>(&self, haystack: &'h str) -> Option<Match<'h>> {
        if self.rejects(haystack) {
            return None;
        }
        self.engine().find(haystack)
    }

    pub(crate) fn find_iter<'r, 'h>(
        &'r self,
        haystack: &'h str,
    ) -> impl Iterator<Item = Match<'h>> + 'r
    where
        'h: 'r,
    {
        let matches = (!self.rejects(haystack)).then(|| self.engine().find_iter(haystack));
        matches.into_iter().flatten()
    }

    pub(crate) fn captures<'h>(&self, haystack: &'h str) -> Option<Captures<'h>> {
        self.captures_at(haystack, 0)
    }

    pub(crate) fn captures_at<'h>(&self, haystack: &'h str, start: usize) -> Option<Captures<'h>> {
        if self.rejects(haystack) {
            return None;
        }
        self.engine().captures_at(haystack, start)
    }

    pub(crate) fn captures_iter<'r, 'h>(
        &'r self,
        haystack: &'h str,
    ) -> impl Iterator<Item = Captures<'h>> + 'r
    where
        'h: 'r,
    {
        let matches = (!self.rejects(haystack)).then(|| self.engine().captures_iter(haystack));
        matches.into_iter().flatten()
    }

    pub(crate) fn split<'r, 'h>(&'r self, haystack: &'h str) -> regex::Split<'r, 'h> {
        self.engine().split(haystack)
    }

    pub(crate) fn replace<'h, R: Replacer>(&self, haystack: &'h str, by: R) -> Cow<'h, str> {
        if self.rejects(haystack) {
            return Cow::Borrowed(haystack);
        }
        self.engine().replace(haystack, by)
    }

    pub(crate) fn replace_all<'h, R: Replacer>(&self, haystack: &'h str, by: R) -> Cow<'h, str> {
        if self.rejects(haystack) {
            return Cow::Borrowed(haystack);
        }
        self.engine().replace_all(haystack, by)
    }
}

/// [`fancy_regex::Regex`] behind its [`Needs`], compiled when first asked.
pub(crate) struct FancyRegex {
    pattern: Box<str>,
    needs: Needs,
    engine: OnceLock<fancy_regex::Regex>,
}

type FancyResult<T> = Result<T, fancy_regex::Error>;

impl FancyRegex {
    /// Fails on a syntax error, like [`fancy_regex::Regex::new`].
    pub(crate) fn new(pattern: &str) -> FancyResult<FancyRegex> {
        let tree = Expr::parse_tree(pattern)?;
        Ok(FancyRegex {
            pattern: pattern.into(),
            needs: Needs::of(part_of_expr(&tree.expr).needs),
            engine: OnceLock::new(),
        })
    }

    fn engine(&self) -> &fancy_regex::Regex {
        self.engine
            .get_or_init(|| fancy_regex::Regex::new(&self.pattern).expect("pattern compiles"))
    }

    fn rejects(&self, haystack: &str) -> bool {
        let rejects = self.needs.reject(haystack);
        #[cfg(test)]
        assert!(
            !rejects || !matches!(self.engine().is_match(haystack), Ok(true)),
            "prefilter rejects a match of {} in {haystack:?}",
            self.pattern
        );
        rejects
    }

    pub(crate) fn is_match(&self, haystack: &str) -> FancyResult<bool> {
        if self.rejects(haystack) {
            return Ok(false);
        }
        self.engine().is_match(haystack)
    }

    pub(crate) fn find<'h>(
        &self,
        haystack: &'h str,
    ) -> FancyResult<Option<fancy_regex::Match<'h>>> {
        if self.rejects(haystack) {
            return Ok(None);
        }
        self.engine().find(haystack)
    }

    pub(crate) fn captures<'h>(
        &self,
        haystack: &'h str,
    ) -> FancyResult<Option<fancy_regex::Captures<'h, str>>> {
        if self.rejects(haystack) {
            return Ok(None);
        }
        self.engine().captures(haystack)
    }

    pub(crate) fn captures_iter<'r, 'h>(
        &'r self,
        haystack: &'h str,
    ) -> impl Iterator<Item = FancyResult<fancy_regex::Captures<'h, str>>> + 'r
    where
        'h: 'r,
    {
        let matches = (!self.rejects(haystack)).then(|| self.engine().captures_iter(haystack));
        matches.into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // In a test build [`Regex::rejects`] verifies every rejection against the engine and panics on
    // a wrong one, so it is enough here to search.

    fn rejects(pattern: &str, haystack: &str) -> bool {
        Regex::new(pattern).unwrap().rejects(haystack)
    }

    fn fancy_rejects(pattern: &str, haystack: &str) -> bool {
        FancyRegex::new(pattern).unwrap().rejects(haystack)
    }

    /// Every name of the test data, run through the whole pipeline: no pattern may be kept from a
    /// match.
    #[test]
    fn no_match_is_lost_on_the_corpus() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/");
        for file in [
            "benchmark-data.txt",
            "names-with-authors.txt",
            "hybrids.txt",
            "placeholder.txt",
            "otu.txt",
            "other.txt",
        ] {
            let names = std::fs::read_to_string(format!("{dir}{file}")).expect(file);
            for name in names.lines().filter(|l| !l.starts_with('#')) {
                let _ = crate::parse_name(name, None, None, None);
            }
        }
    }

    /// Random strings of the characters the patterns are about, on patterns with every construct.
    #[test]
    fn no_match_is_lost_on_random_strings() {
        let linear = [
            r"(?-u:\s+)(?:str|strain)\b",
            r"(?i)\s+,?\s*(sic|corrig\.?|(?-i:s\.\s*l\.?))$",
            r"^(\p{Lu}\p{Ll}+)(?-u:\s*)[(\[]\?[)\]]",
            r"(?:^|\s)c\.\s?l",
            r"\d{2,}[a-z]?|\p{Lu}{2}",
            r"(?:a|\s?)s|[^a-zA-Z .]{2}",
            r"(?i)k\.?s",
        ];
        let fancy = [
            r"(?<=\s)s(?=$|[\s.,])",
            r#"(['"])\s*(\p{L}+)\1(?!\.)"#,
            r"(?<=\p{L})\?(?=\p{Ll}|\d)",
            r"(?:\s+|(?<=,))((?i:sic|l)\b\.?(?:(?!\s+c)\s*[a-z])*+)",
            r"(?i)\bs\.(?=\s+c)|(?<![a-z])ic",
        ];
        let linear = linear.map(|p| Regex::new(p).unwrap());
        let fancy = fancy.map(|p| FancyRegex::new(p).unwrap());
        let alphabet: Vec<char> = "sSicClLtraAkKK\u{17F}é×†ß  \t\u{A0}..,,()[]'\"-?&19\0"
            .chars()
            .collect();
        let mut seed = 42u64;
        let mut random = |n: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let (mut asked, mut rejected) = (0, 0);
        for _ in 0..20_000 {
            let s: String = (0..random(12))
                .map(|_| alphabet[random(alphabet.len())])
                .collect();
            for re in &linear {
                asked += 1;
                rejected += usize::from(re.rejects(&s));
            }
            for re in &fancy {
                asked += 1;
                rejected += usize::from(re.rejects(&s));
            }
        }
        assert!(rejected * 2 > asked, "only {rejected} of {asked} rejected");
    }

    #[test]
    fn asks_for_characters_and_neighbours() {
        assert!(rejects(r"\s+(?:str|strain)\b", "Aus bus Smith"));
        assert!(!rejects(r"\s+(?:str|strain)\b", "Aus bus strigosus"));
        assert!(rejects(r"\d{4}", "Aus 1 bus 2"));
        assert!(!rejects(r"\d{4}", "Aus bus 1900"));
        // nothing is known of a pattern that can match the empty string
        assert!(!rejects(r"\s*x?", "Aus"));
    }

    /// All of one branch, not something of each.
    #[test]
    fn asks_for_a_whole_branch_of_an_alternation() {
        assert!(rejects(r"virus|phage", "Vipera aspis"));
        assert!(!rejects(r"virus|phage", "Lausannevirus"));
        assert!(!rejects(r"virus|phage|\s*", "Aus"));
    }

    #[test]
    fn folds_case_like_the_engine() {
        assert!(!rejects(r"(?i)sic", "SIC"));
        // the long s and the Kelvin sign are an s and a k when case is ignored
        assert!(!rejects(r"(?i)sic", "\u{17F}ic"));
        assert!(!rejects(r"(?i)k", "\u{212A}"));
        assert!(rejects(r"sic", "SIC"));
    }

    #[test]
    fn looks_around() {
        assert!(fancy_rejects(r"(?<=\s)Anon\b", "Aus bus (Anon)"));
        assert!(!fancy_rejects(r"(?<=\s)Anon\b", "Aus bus Anon"));
        assert!(fancy_rejects(r"\.(?=\d)", "Aus b. 1900"));
        assert!(!fancy_rejects(r"\.(?=\d)", "Aus b.1900"));
        // what must not be there is not asked for
        assert!(!fancy_rejects(r"a(?!\d)(?<!x)", "a"));
        assert!(!fancy_rejects(r#"(['"])a\1"#, "'a'"));
    }

    /// The copy of the haystack that recognises it is compared in full: a string in the same place
    /// and of the same length is another one.
    #[test]
    fn reads_every_haystack_anew() {
        let re = Regex::new("b").unwrap();
        let mut s = String::from("aaaa");
        assert!(!re.is_match(&s));
        s.replace_range(1..2, "b");
        assert!(re.is_match(&s));
    }

    #[test]
    fn long_haystacks_are_searched() {
        let long = "a".repeat(MAX_HAYSTACK + 1);
        assert!(!rejects("b", &long));
        assert!(rejects("b", &long[1..]));
        assert!(Regex::new("ab").unwrap().is_match(&(long + "b")));
    }

    #[test]
    fn a_syntax_error_is_reported_at_once() {
        assert!(Regex::new("(").is_err());
        assert!(FancyRegex::new("(").is_err());
    }
}

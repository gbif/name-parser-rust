// SPDX-License-Identifier: Apache-2.0
//! Java `org.gbif.nameparser.pipeline.StripAndStash` — the pre-tokenisation stripper.
//! Removes annotations from the working string and stashes them onto
//! `ParseContext`/`ParsedName`. Per Java's own class doc: order matters — markers are
//! stripped from the most specific to the most general so that, for instance, a
//! "[sic, porphyria]" comment doesn't leak through the plainer "[sic]" path. [`run`] is
//! the explicit, ordered list of 55 strip steps; each step is a self-contained function
//! that takes the working string, mutates the [`ParseContext`] as needed, and returns
//! the (possibly shortened/rewritten) working string.
//!
//! **Phase 1 Slice 2, batches 1 + 2b + 2c + 2d + 2e (this batch, FINAL): all 55 steps
//! ported.** [`run`] dispatches all 55 steps in Java's exact `StripAndStash.run(ParseContext)`
//! order — that order is load-bearing and was locked in by Task 2 — steps 1-19 (leading
//! normalizers + flaggers, batch 1), 20-30 (candidatus, cultivar Group/grex/quoted, extinct
//! dagger, t.infr., doubtful-genus brackets, sic/corrig, synonym bracket, bracketed + bare
//! nom-note, batch 2b), 31-44 (authorship placeholders, trailing-species, pro parte /
//! pro sp. / approved-lists, mihi, anon, the six-step taxonomic-note family, aggregate
//! suffix, batch 2c), 45-52 (published-in page/in-press/in-author-in-parens/
//! in-author-citation/IPNI/period-separated-reference/comma-prefixed-reference/
//! manuscript-marker, batch 2d), and 53-55 (suprarank prefix, leading infrageneric marker,
//! phrase name, batch 2e) all now carry their faithful port.
//! Landing batch 2e flips the golden harness (`tests/parse_golden.rs`) from a deferred
//! baseline print to an asserted-0 gate over the 10 downstream-independent fields — see
//! that file's own module doc.
//!
//! Step 13, `replace_homoglyphs`, delegates to `crate::unicode`'s full port of Java's
//! `UnicodeUtils` homoglyph table (Phase 1 Slice 4) — see that step's own doc comment.
//! Separately, Java's `stripAuthorshipMarkers` — an auxiliary-authorship
//! reimplementation that duplicates a handful of this file's own strip steps but is NOT
//! part of this ordered `run()` dispatch at all — is ported further down this same file
//! (`strip_authorship_markers`, Phase 1 Slice 4 Task 4) as its own, shorter, ordered step
//! list, invoked on the caller-supplied `authorship` string from `pipeline::mod`'s
//! aux-authorship path.

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::rx::FancyRegex;
use crate::rx::Regex;

use crate::model::{warnings, NamePart, NameType, NomCode, ParsedName, Rank};
use crate::pipeline::in_citation;
use crate::pipeline::ParseContext;
use crate::token;
use crate::unicode::java_trim;
use unicode_normalization::UnicodeNormalization;

/// Java `StripAndStash.run(ParseContext ctx)`. Ordered dispatcher: threads the working
/// string through all 55 steps in Java's exact order (`StripAndStash.java:568-626`),
/// each step consuming the string by value and returning the (possibly
/// shortened/rewritten) result; steps also mutate `ctx` (`ctx.name`, `ctx.pending*`, …)
/// as a side effect for the ones that stash annotations rather than just discard them.
/// All 55 steps (batches 1, 2b, 2c, 2d, 2e) now carry a faithful port — see the module
/// doc.
pub(crate) fn run(ctx: &mut ParseContext) {
    let mut s = ctx.working.clone();
    s = repair_letter_epithet(s);
    s = repair_citation_shapes(ctx, s);
    s = stash_trailing_identifier(ctx, s);
    s = close_bracket_after_year(ctx, s);
    s = repair_colon_diacritics(ctx, s);
    s = flag_uncertain_authorship(ctx, s);
    s = strip_glued_classification(ctx, s);
    s = lower_capitalised_rank(s);
    s = keep_lowest_infrageneric(ctx, s);
    s = extract_generic_author(ctx, s);
    s = unquote_candidatus(s);
    s = strip_quoted_monomial(ctx, s);
    s = apply_missing_genus_placeholder(ctx, s);
    s = normalise_spelt_out_markers(s);
    s = strip_leading_genus_qualifier(ctx, s);
    s = strip_bracketed_genus_doubt(ctx, s);
    s = qualify_bracketed_doubt(ctx, s);
    s = strip_shouted_vernacular(ctx, s);
    s = stash_family_designation(ctx, s);
    s = stash_genus_designation(ctx, s);
    s = shorten_species_near(s);
    s = strip_rank_lineage(ctx, s);
    s = strip_leading_species_label(ctx, s);
    s = strip_repeated_shouted_epithet(ctx, s);
    s = strip_apomict_prefix(&mut ctx.name, s);
    s = strip_species_rank(ctx, s);
    s = lower_capitalised_epithet(ctx, s);
    s = lower_capitalised_infraspecific_epithet(ctx, s);
    s = correct_misspelt_rank_marker(s);
    s = strip_stray_qmark_after_marker(s);
    s = strip_infra_rank_letters(ctx, s);
    s = normalise_letter_subdivision_marker(ctx, s);
    s = normalise_unranked_marker(s);
    s = normalise_stirps_marker(s);
    s = lower_capitalised_marker(s);
    s = unbracket_infrageneric_marker(ctx, s);
    s = capitalise_infrageneric_epithet(s);
    s = normalise_greek_letter_marker(s);
    s = strip_superspecies_marker(ctx, s);
    s = strip_bracketed_aggregate_marker(ctx, s);
    s = join_particle_epithet(s);
    s = hyphenate_particle_phrase_epithet(ctx, s);
    s = normalise_minor_shapes(s);
    s = repair_question_mark_in_word(ctx, s);
    s = stash_misplaced_qualifier(ctx, s);
    s = stash_bracketed_rank_note(ctx, s);
    s = split_glued_year(ctx, s);
    s = strip_strain_designation(ctx, s);
    s = stash_physiological_race(ctx, s);
    s = stash_trailing_rank_marker_code(ctx, s);
    s = stash_organism_label_tail(ctx, s);
    s = stash_trailing_strain_code(ctx, s);
    s = stash_numbered_uninomial(ctx, s);
    s = stash_trailing_culture_accession(ctx, s);
    s = stash_trailing_accession(ctx, s);
    s = stash_trailing_voucher(ctx, s);
    s = stash_aggregate_designation(ctx, s);
    s = stash_bracketed_annotation(ctx, s);
    s = stash_underscore_designation(ctx, s);
    s = split_underscore_binomial(s);
    s = GLUED_ABBREVIATED_AUTHOR.replace(&s, "$1 $2$3").into_owned();
    s = strip_imprint_years(ctx, s);
    s = settle_ex_citation(ctx, s);
    s = strip_null_between_epithets(ctx, s);
    s = normalise_hyphens(ctx, s);
    s = split_hyphen_glued_author(ctx, s);
    s = replace_homoglyphs(ctx, s);
    s = repair_win1252_artefacts(ctx, s);
    s = normalise_double_underscores(ctx, s);
    s = stash_trailing_otu_code(ctx, s);
    s = strip_serovar_serotype(ctx, s);
    s = stash_antigenic_formula(ctx, s);
    s = strip_angle_bracket_authorship(ctx, s);
    s = strip_html(ctx, s);
    s = unquote_note(ctx, s);
    s = unbracket_in_citation(ctx, s);
    s = strip_candidatus(ctx, s);
    s = normalise_hort_ex_placeholder(ctx, s);
    s = pipe_to_ampersand(ctx, s);
    s = split_glued_particle(ctx, s);
    s = split_glued_note(ctx, s);
    s = normalise_manuscript_word(ctx, s);
    s = move_manuscript_marker_behind_author(s);
    s = unbracket_manuscript_marker(ctx, s);
    s = strip_sine_note(ctx, s);
    s = normalise_cultivar_spelling(ctx, s);
    s = strip_cultivar_group_grex(ctx, s);
    s = lower_shouted_qualifier(s);
    s = strip_rank_nova(ctx, s);
    s = strip_quoted_attributed_author(s);
    s = unquote_manuscript_epithet(s);
    s = strip_quoted_cultivar(ctx, s);
    s = strip_bare_cultivar_marker(ctx, s);
    s = strip_extinct_dagger(ctx, s);
    s = strip_tinfr_marker(ctx, s);
    s = strip_doubtful_genus_brackets(ctx, s);
    s = strip_sic_and_corrig(ctx, s);
    s = stash_synonym_bracket(ctx, s);
    s = strip_quoted_spelling_variant(ctx, s);
    s = unbracket_nova_note(s);
    s = strip_status_notes(ctx, s);
    s = strip_bracketed_nom_note(ctx, s);
    s = strip_nom_note(ctx, s);
    s = strip_not_validly_published(ctx, s);
    s = strip_authorship_placeholders(ctx, s);
    s = strip_trailing_species_word(ctx, s);
    s = strip_pro_parte(ctx, s);
    s = strip_pro_sp_annotation(ctx, s);
    s = strip_approved_lists(ctx, s);
    s = strip_mihi(ctx, s);
    s = normalise_anon(ctx, s);
    s = normalise_glued_et_al(ctx, s);
    s = strip_colon_concept_reference(ctx, s);
    s = split_note_from_basionym_bracket(ctx, s);
    s = split_second_citation(ctx, s);
    s = stash_trailing_bracket_author(ctx, s);
    s = strip_bracketed_tax_note(ctx, s);
    s = strip_alternative_subgenera(ctx, s);
    s = strip_paren_tax_note(ctx, s);
    s = strip_species_status_note(ctx, s);
    s = strip_sensu_lato_remainder(ctx, s);
    s = strip_sensu_stricto_ss(ctx, s);
    s = strip_tax_note(ctx, s);
    // again before the note: "L. p.p. non Mill."
    s = strip_pro_parte(ctx, s);
    s = strip_aggregate_suffix(ctx, s);
    s = strip_published_page(ctx, s);
    s = strip_in_press(ctx, s);
    s = manuscript_in_as_ex(&s);
    s = strip_bracketed_manuscript(ctx, s);
    s = strip_in_author_citations(ctx, s);
    s = strip_ipni_citation(ctx, s);
    s = strip_period_separated_reference(ctx, s);
    s = strip_comma_prefixed_reference(ctx, s);
    s = stash_text_after_year(ctx, s);
    s = stash_trailing_lowercase_bracket(ctx, s);
    s = strip_manuscript_marker(ctx, s);
    s = strip_supra_rank_prefix(ctx, s);
    s = strip_leading_infrageneric_marker(ctx, s);
    s = stash_phrase_name(ctx, s);
    ctx.working = s;
}

// ===================================================================================
// Batch 1 (steps 1-19): leading normalizers + flaggers. Java StripAndStash.java's
// `flagUncertainAuthorship` through `stripHtml`. Ported (Phase 1 Slice 2, Task 3).
//
// Per-pattern flag rule applied throughout (see `pipeline::preflight`'s module doc for the
// rule spelled out in full, and `regexes.rs`'s module doc for the possessive-quantifier
// note): Java `Pattern.UNICODE_CHARACTER_CLASS` -> keep the crate's default Unicode
// `\d\s\w\b`; otherwise ASCII-scope every `\s`/`\d`/`\w`/`\b` atom via `(?-u:…)` (the WHOLE
// alternation when there's no `\p{…}` class AND no unescaped wildcard `.` anywhere in the
// pattern; only the individual atoms when either is present); `\p{Lu}`/`\p{Ll}`/`\p{L}`
// always Unicode; `CASE_INSENSITIVE` -> `(?i)`. A handful of patterns carry lookaround or a
// backreference the linear `regex` crate can't express at all — those use `fancy_regex`
// verbatim (each one's own doc comment explains why a restructuring was rejected, following
// `regexes.rs`'s `CORRIG` precedent) except where the ONLY call site is a boolean
// existence check (`.find()`/`.matches()`, never `.replaceAll()`), in which case dropping
// the lookahead is a sound restructuring (same class as Preflight's `PURE_ALPHANUM`).
//
// Every worked example below was spot-checked against the real Java CLI oracle
// (`name-parser-cli-4.2.0-SNAPSHOT-shaded.jar`) on adjunct test input — not just traced by
// hand — since the corpus golden harness alone can't validate step-level behaviour for
// fields the tokenizer/authorship-parser/Assemble stages would otherwise surface.
// ===================================================================================

/// Java `hasEarlierYear(String, int)` (StripAndStash.java:362-365): true if a 4-digit year
/// appears anywhere in `s[0, end)`. `end` is a byte offset from a prior match's `.start()`,
/// always a valid UTF-8 char boundary.
///
/// Java YEAR_4DIGIT (StripAndStash.java:161): `\b\d{4}\b`, no flags. Has `\b`/`\d`, no
/// `\p{...}`, no unescaped wildcard -> whole pattern ASCII-scoped.
static YEAR_4DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b\d{4}\b)").unwrap());

fn has_earlier_year(s: &str, end: usize) -> bool {
    YEAR_4DIGIT.is_match(&s[..end])
}

/// Generalised non-overlapping `.replace_all` for a `fancy_regex::Regex`, tolerant of a
/// match error (breaks rather than propagating/panicking — this pipeline must never panic
/// on arbitrary, possibly-malformed input; `fancy_regex::Regex::replace_all` itself
/// `.unwrap()`s internally on any match error, so it is deliberately NOT used here). Mirrors
/// `regexes::strip_corrig_fancy`'s manual find_iter+splice loop, generalised with a
/// per-match closure so a caller needing to reinsert a captured group (`GREEK_MARKER`'s
/// "$1 " replacement) and a caller needing only a fixed replacement (`STAR_MARKER`,
/// `NULL_EPITHET_MID`) can share one implementation.
fn fancy_replace_all(
    re: &FancyRegex,
    s: &str,
    replacement: impl Fn(&fancy_regex::Captures<'_, str>) -> String,
) -> String {
    let mut result = String::with_capacity(s.len());
    let mut last = 0usize;
    for m in re.captures_iter(s) {
        let caps = match m {
            Ok(c) => c,
            Err(_) => break,
        };
        let whole = caps.get(0).expect("group 0 is always present in a match");
        result.push_str(&s[last..whole.start()]);
        result.push_str(&replacement(&caps));
        last = whole.end();
    }
    result.push_str(&s[last..]);
    result
}

// ---- Step 1: flagUncertainAuthorship ----

/// Java TRAILING_QMARK (StripAndStash.java:298): `\s\?\s*$`, no flags. Has `\s`, no
/// `\p{...}`, no unescaped wildcard -> whole pattern ASCII-scoped (trailing `$` left
/// outside the wrap, per convention — anchors aren't `u`-sensitive either way).
static TRAILING_QMARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\s\?\s*)$").unwrap());
/// A question mark glued to a closing manuscript marker, "Oxalis_barrelieri ined.?": doubtful like
/// a free-standing one. Without the space it kept the marker from being read, and "ined" became an
/// infraspecific epithet. Rust-only.
static INED_QMARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\bined\.?)(\?(?-u:\s*))$").unwrap());

/// Java UNCERTAIN_AUTHOR_QMARK (StripAndStash.java:302-303):
/// `\p{L}\?(?=\s*(?:$|[&,]))`, `Pattern.UNICODE_CHARACTER_CLASS` (keep default Unicode
/// `\s`). RESTRUCTURED: the trailing lookahead is dropped. The `regex` crate has no
/// lookaround at all, but the ONLY call site (`flag_uncertain_authorship` below) uses this
/// pattern solely as a boolean `.find()` gate — never `.replaceAll()` — so consuming the
/// lookahead's content instead of merely peeking at it is unobservable: existence of a
/// match is identical either way. (Same restructuring class as Preflight's
/// `PURE_ALPHANUM`.)
///
/// Rust-only, also before a year when the word is capitalised: `Barovski? 1926`, `Rondot? 1887?`,
/// which Java dropped silently (#80). A lower-case word before the year is an epithet, not an
/// author.
///
/// Rust-only, the word must look like an author, as before the year: capitalised, after a space,
/// bracket or slash, maybe abbreviated (`Sess?`, `DC.?`, `d'Orb.?`, `Roque et al./Savoie?`), and
/// may close a square bracket (`Schaufuss, C. [or L.W.?]`). Java took any letter, so the doubted
/// epithet of `Abies alba?` and the genus of `Abies?` were uncertain authors, and missed the dot of
/// `Mikania attenuata DC.?`, whose `?` was dropped without a trace. A separate authorship comes
/// here with a space put in front ([`on_authorship`]).
static UNCERTAIN_AUTHOR_QMARK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[\s(/](?:\p{Ll}{1,3}')?\p{Lu}[\p{L}'.\-]*\?\s*(?:$|[&,\]])|(?:^|[\s(])\p{Lu}[\p{L}'.\-]*\?\s+\d{4}",
    )
    .unwrap()
});

/// Java UNCERTAIN_AUTHOR_OR (StripAndStash.java:304-305): `\p{Lu}\p{L}*\s+or\s+\p{Lu}`,
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode. Rust-only, the author before the
/// `or` stands after a space or bracket, never first: the genus of the moth `Tethea or
/// Schiffermüller & Denis, 1776` is no author. A separate authorship comes with a space put in
/// front ([`on_authorship`]).
static UNCERTAIN_AUTHOR_OR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s(]\p{Lu}\p{L}*\s+or\s+\p{Lu}").unwrap());

/// Java UNCERTAIN_AUTHOR_SLASH (StripAndStash.java:306-307): `\p{L}\s*/\s*\p{L}`,
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode. Rust-only, a capitalised word stands
/// on one side, as an author does (`Smith/Jones`, `Smith/de Vries`): lower-case words on both sides
/// are alternative epithets (`Acalitus sp. brevitarsus/phyllereus`) or a designation (`Barbus sp.
/// (big mouth/big eye)`), no authorship.
static UNCERTAIN_AUTHOR_SLASH: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Lu}\p{L}*\s*/\s*\p{L}|\p{L}\s*/\s*\p{Lu}").unwrap());

/// Java `StripAndStash.flagUncertainAuthorship` (StripAndStash.java:538-551). Flags
/// open-nomenclature uncertainty before any of it is normalised away. A trailing standalone
/// "?" ("… (Author, 1886) ?") is dropped but marks the name doubtful. A "?" glued to an
/// author word ("Sess?", "Smith?") or alternative authors joined by "or" / "/" ("Jarocki or
/// Schinz", "Smith/Jones") mark the authorship uncertain WITHOUT stripping anything — the
/// "?"/"or"/"/" stay in the working string (spot-checked against the Java CLI oracle: "Aus
/// bus Sess?" keeps the literal "Sess?" through this step — the "?" is only later dropped by
/// the tokenizer; "Aus bus Jarocki or Schinz, 1900" keeps the literal " or "
/// in the author text all the way to the final parse). Internal "letter?letter"
/// transcription artefacts ("Istv?nffi") are left to `repair_question_mark_in_word` (step 7).
fn flag_uncertain_authorship(ctx: &mut ParseContext, mut s: String) -> String {
    if TRAILING_QMARK.is_match(&s) {
        ctx.trailing_qmark = true;
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::QUESTION_MARKS_REMOVED);
        s = java_trim(&TRAILING_QMARK.replace_all(&s, "")).to_string();
    } else if let Some(qmark) = INED_QMARK.captures(&s).and_then(|c| c.get(1)) {
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::QUESTION_MARKS_REMOVED);
        s.truncate(qmark.start());
    }
    if UNCERTAIN_AUTHOR_QMARK.is_match(&s)
        || UNCERTAIN_AUTHOR_OR.is_match(&s)
        || UNCERTAIN_AUTHOR_SLASH.is_match(&s)
    {
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::UNCERTAIN_AUTHORSHIP);
    }
    s
}

// ---- Step 2: extractGenericAuthor ----

/// Java INFRAGEN_AUTHOR_BEFORE_MARKER (StripAndStash.java:211-216),
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode, ported verbatim. "Cordia
/// (Adans.) Kuntze sect. Salimori" — authorship placed BEFORE an infrageneric rank marker.
/// group(1)=genus, group(2)=author span (optional parenthesised basionym + combination
/// author words), group(3)=marker + sectional epithet. Rust-only: the genus may carry its hybrid
/// sign ("XAgroelymus Lapage sect. Agroelinelymus"), where Java lost the author, and the marker its
/// notho prefix ("Aconitum W. Mucher nothosect. Acopellus"), and the section may have an author of
/// its own ("Rosa L. subg. Caninae DC.").
static INFRAGEN_AUTHOR_BEFORE_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^((?:[×xX]\s?)?\p{Lu}[\p{Ll}]+)\s+((?:\(\s*[^()]*\)\s*)?\p{Lu}[\p{L}.'\-]*(?:\s+\p{Lu}[\p{L}.'\-]*)*)\s+((?:notho|n)?(?:subg|subgen|subgenus|sect|sectio|section|subsect|subsectio|subsection|supersect|ser|series|subser|subseries|superser|divisio|div|tr|subtr|unr)\.?\s+\p{Lu}[\p{Ll}]+(?:\s+[(\p{Lu}].*)?)$",
    )
    .unwrap()
});

/// Java `StripAndStash.extractGenericAuthor` (StripAndStash.java:559-566). Splits off an
/// authorship placed before an infrageneric rank marker as the genus author: "Cordia
/// (Adans.) Kuntze sect. Salimori" leaves "Cordia sect. Salimori" for the pipeline (the
/// sectional epithet is not read as an author) and stashes "(Adans.) Kuntze" in
/// `ctx.pending_generic_author` for `Pipeline` to apply as the generic
/// authorship — the section itself is unauthored.
fn extract_generic_author(ctx: &mut ParseContext, s: String) -> String {
    // Java calls `.matches()` (full-string match); the pattern's own `^…$` anchors make
    // `.captures()` here equivalent (a match can only ever span the whole string).
    if let Some(caps) = INFRAGEN_AUTHOR_BEFORE_MARKER.captures(&s) {
        let author = caps.get(2).unwrap().as_str();
        ctx.pending_generic_author = Some(java_trim(author).to_string());
        return format!(
            "{} {}",
            caps.get(1).unwrap().as_str(),
            caps.get(3).unwrap().as_str()
        );
    }
    s
}

// ---- Step 3: stripQuotedMonomial ----

/// An epithet opening with the letter a mark on the wing or shell has the shape of, written without
/// its hyphen: `Xestia c nigrum`, `Curculio c.album`, `Agrotis c.-nigrum`, `Papilio C album` (ICZN
/// Art. 32.5.2.4.3 has `c-album`). Group 1 the genus and its subgenus, group 2 the letter, group 3
/// what separates it, group 4 the word, group 5 what follows.
static LETTER_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}(?:\p{Ll}[\p{Ll}\-]+|\p{Ll}{0,3}\.)(?:(?-u:\s+)\(\p{Lu}\p{Ll}+\))?(?-u:\s+))([A-Za-z])(\.(?-u:\s*)-?|(?-u:\s+)|-(?-u:\s+))(\p{Ll}{4,})((?:[\s,(].*)?)$").unwrap()
});

/// The second part of most of those epithets, a colour or the mark itself.
static LETTER_EPITHET_COLOUR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:alb|nigr|atr|aure|aurat|argente|flav|rubr|rufe?|gris|fusc|fulv|graec|brunne|lute|cinere|purpure|viride?|notat|signat|insignit|inscript|punct|macul|liter|litter|duple)(?:um|us|a|os?um|os?us|os?a|is|e|x|at[ua][ms]?|ata)$").unwrap()
});

/// Puts the hyphen of a [`LETTER_EPITHET`] back. The letter was the epithet, `nigrum` an infraspecific
/// one or the author. Only before a colour or a mark that does not begin with the letter: in lists of
/// subspecies it is the species epithet cut short, `Corvus c. cornix`, `Passer d domesticus`, and what
/// follows the infraspecific epithet, which was read as the author. Not `f. alba`, a form, nor `x`, a
/// hybrid sign. Rust-only.
fn repair_letter_epithet(s: String) -> String {
    let Some(caps) = LETTER_EPITHET.captures(&s) else {
        return s;
    };
    let (genus, letter, word) = (&caps[1], &caps[2], &caps[4]);
    let dotted = caps[3].starts_with('.');
    let tail = caps.get(5).map_or("", |m| m.as_str());
    let small = letter.to_lowercase();
    if small == "x" || small == "f" {
        return s;
    }
    let rank = dotted && matches!(small.as_str(), "a" | "b" | "m" | "v" | "s" | "t");
    if !rank && !word.starts_with(&small) && LETTER_EPITHET_COLOUR.is_match(word) {
        return format!("{genus}{small}-{word}{tail}");
    }
    let no_epithet = token::is_particle(word)
        || is_rank_marker_word(word)
        || MISSING_GENUS_NOTE_KEYWORD.is_match(word)
        || matches!(
            word,
            "strain"
                | "isolate"
                | "clone"
                | "type"
                | "group"
                | "complex"
                | "species"
                | "clade"
                | "lineage"
                | "race"
                | "auctorum"
                | "form"
                | "morph"
                | "comb"
                | "nomen"
                | "name"
                | "stat"
                | "status"
                | "parte"
                | "lato"
                | "stricto"
                | "strictu"
                | "ampl"
                | "litt"
                | "litteris"
                | "genus"
        );
    if letter != small || no_epithet || caps[3].ends_with('-') {
        return s;
    }
    format!("{genus}{small} infrasp. {word}{tail}")
}

/// `ap.` for `apud` between two authors: `Maxim. ap. Syr.`.
static APUD_ABBREVIATED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\p{L}\d.)])(?-u:\s+)ap\.(?-u:\s+)(\p{Lu})").unwrap());

/// The date a database keeps for the year, written behind the authorship: `(Herz, 1903), 1903-01-01`.
/// Group 1 is the name with its authorship, group 2 the year of the date.
static EXPORTED_DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\p{L}.*?),?(?-u:\s+)((?-u:\d{4}))-(?-u:\d{2})-(?-u:\d{2})$").unwrap()
});

/// A semicolon for the comma before a rank marker: `Abies alba; var. alpina`.
static SEMICOLON_BEFORE_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\p{Ll});(?-u:\s*)((?:subsp|ssp|var|subvar|f|forma)\.(?-u:\s*)\p{Ll})").unwrap()
});

/// A question mark before the year: `Smith, ?1978`.
static QMARK_BEFORE_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([\p{L}.)],?(?-u:\s+))\?(?-u:\s*)((?-u:\d{4}))(?-u:\b)").unwrap()
});

/// Four small shapes of an authorship: [`APUD_ABBREVIATED`], glued into the author before;
/// [`EXPORTED_DATE`], one more year or an imprint year; [`SEMICOLON_BEFORE_MARKER`], the marker being
/// read as an author; and [`QMARK_BEFORE_YEAR`], which lost its doubt where `1978?` keeps it. Rust-only.
fn repair_citation_shapes(_ctx: &mut ParseContext, mut s: String) -> String {
    if s.contains(" ap. ") {
        s = APUD_ABBREVIATED.replace_all(&s, "$1 apud $2").into_owned();
    }
    if s.contains(';') {
        s = SEMICOLON_BEFORE_MARKER.replace(&s, "$1 $2").into_owned();
    }
    if s.contains('?') {
        s = QMARK_BEFORE_YEAR.replace(&s, "$1$2?").into_owned();
    }
    if let Some(caps) = EXPORTED_DATE.captures(&s) {
        if caps[1].contains(&caps[2]) {
            return caps[1].to_string();
        }
    }
    s
}

/// The rank of the name put before its author in the authorship column: `Aegeria` + `gen. Fabricius,
/// 1807`.
static LEADING_RANK_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?-u:\s*)(gen|sp|spec|ssp|subsp|fam|ord|trib)\.(?-u:\s+)(\(?\p{Lu}\p{Ll}.*)$")
        .unwrap()
});

/// See [`LEADING_RANK_LABEL`]: it was part of the author, `gen.Fabricius`. It tells the rank of a
/// uninomial that has none yet, as it does on the name string. Rust-only.
fn strip_leading_rank_label(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = LEADING_RANK_LABEL.captures(&s) else {
        return s;
    };
    if ctx.name.rank == Rank::Unranked && ctx.name.uninomial.is_some() {
        match &caps[1] {
            "gen" => ctx.name.rank = Rank::Genus,
            "fam" => ctx.name.rank = Rank::Family,
            _ => {}
        }
    }
    format!(" {}", &caps[2])
}

/// A quoted binomial before its authorship, `"Pseudomonas denitrificans" (Christensen, 1903) Bergey et
/// al., 1923`, as bacteriologists cite a name not validly published. Without the authorship Preflight
/// takes the quotes off. Group 2 the name, group 3 the authorship.
static QUOTED_BINOMIAL: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r#"^(['"])\s*(\p{Lu}\p{Ll}+(?:\s+\p{Ll}[\p{Ll}-]+){1,2})\s*\1(\s+[\p{Lu}(].*)$"#,
    )
    .unwrap()
});

/// Java QUOTED_MONOMIAL (StripAndStash.java:162-164):
/// `^(['"])\s*([\p{Lu}][\p{L}-]+)\s*\1(\s+.+)?$`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode (fancy_regex's own default, so no scoping needed either way). Contains a
/// BACKREFERENCE (`\1`, matching whichever quote char group 1 captured) -> needs
/// `fancy_regex` (the `regex` crate has no backreferences at all). Contains a literal `"`
/// -> `r#"…"#` raw string.
static QUOTED_MONOMIAL: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r#"^(['"])\s*([\p{Lu}][\p{L}-]+)\s*\1(\s+.+)?$"#).unwrap());

/// Java `StripAndStash.stripQuotedMonomial` (StripAndStash.java:655-666). A leading
/// monomial wrapped in quotes ("'Prosthète' Hesse, 1861" / "\"Foo\" Bar, 2000") marks a
/// word that is not an available scientific name. Strips the quotes and flags doubtful. Java
/// put the quotes back on the parsed uninomial or genus (`'Prosthète'`); Rust-only, the name
/// part comes out clean, as ColDP and name matching need it, and only the doubtful flag tells
/// of the quotes (#190).
fn strip_quoted_monomial(ctx: &mut ParseContext, s: String) -> String {
    if s.starts_with(['\'', '"']) {
        if let Ok(Some(caps)) = QUOTED_BINOMIAL.captures(&s) {
            return format!("{}{}", &caps[2], &caps[3]);
        }
    }
    if let Ok(Some(caps)) = QUOTED_MONOMIAL.captures(&s) {
        ctx.name.doubtful = true;
        let tail = caps.get(3).map(|m| m.as_str()).unwrap_or("");
        return java_trim(&format!("{}{}", caps.get(2).unwrap().as_str(), tail)).to_string();
    }
    s
}

// ---- Step 4: applyMissingGenusPlaceholder ----

/// Java MISSING_GENUS_EPITHET (StripAndStash.java:341-342): `^[a-z][a-z\-]+\s+\p{Lu}.*`, no
/// flags. Has `\s` and `\p{Lu}` -> only `\s` ASCII-scoped. Called via `.matches()` in Java
/// -> trailing `$` added (the pattern already opens with `^`). Rust-only: the author may open
/// with the basionym's bracket (`denisi (Arlé, 1939)`), when it holds a year, a comma, a dot or an
/// ampersand — a bare word there is the subgenus of a lower-cased genus (`balea (Balea) swalesi`).
static MISSING_GENUS_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z][a-z\-]+(?-u:\s+)(?:\p{Lu}|\(\p{Lu}[^)]*[\d.,&][^)]*\)).*$").unwrap()
});

/// A lone epithet: `denisi`, perhaps of an aggregate, `abbreviata group` (#100).
static LONE_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[a-z][a-z\-]+(?: (?:group|complex|aggregate|agg\.?))?$").unwrap()
});

/// A hybrid sign before a lone epithet: `× columbiana`, a nothospecies whose genus is missing. Not
/// the letter x, which may stand for the genus itself.
static LONE_NOTHO_EPITHET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^×(?-u:\s*)([a-z][a-z\-]+)$").unwrap());

/// Java MISSING_GENUS_NOTE_KEYWORD (StripAndStash.java:343-344):
/// `^(?:non|nec|not|sensu|sec|auct|auctt|fide|emend|ss|s|cf|aff|hort)\b.*`, no flags. Has
/// `\b` and an unescaped wildcard `.*` -> only `\b` ASCII-scoped (never whole-wrapped,
/// since that would also flip `.`'s Unicode-scalar-vs-byte meaning). Called via
/// `.matches()` -> trailing `$` added.
static MISSING_GENUS_NOTE_KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:non|nec|not|sensu|sec|auct|auctt|fide|emend|ss|s|cf|aff|hort)\b.*$").unwrap()
});

/// Java `StripAndStash.firstWord` (StripAndStash.java:649-653): the leading non-whitespace
/// run, per Java's own `Character.isWhitespace` semantics (not Rust's broader default) —
/// reuses `token::is_whitespace_java`.
fn first_word(s: &str) -> &str {
    match s.find(token::is_whitespace_java) {
        Some(idx) => &s[..idx],
        None => s,
    }
}

/// A rank of the family group in lower case opening the name, `tribe Poeae`, `subfamily Harpalinae
/// Bonelli, 1810`: no epithet with its genus missing. `tribus` only before the name of a tribe.
static LEADING_FAMILY_GROUP_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:(?:(?:sub|super)?famil(?:y|ia)|(?:sub|super|infra)?tribe|(?:sub|super|infra)tribus)\s+\p{Lu}|tribus\s+\p{Lu}\p{Ll}+(?:eae|ini)(?-u:\b))").unwrap()
});

/// Java `StripAndStash.applyMissingGenusPlaceholder` (StripAndStash.java:668-701).
/// Missing-genus placeholder forms — the user-facing genus is replaced by "?":
///   `"denheyeri Eghbalian, …, 2017"`         -> `"? denheyeri Eghbalian, …, 2017"` (+ warning)
///   `"Missing penchinati Bourguignat, 1870"` -> `"? penchinati Bourguignat, 1870"` (no warning)
///   `"\"? gryphoidis"`, `"? alba Smith"`     -> `"? gryphoidis"`, `"? alba Smith"` (no warning)
/// Emits `NameType::Placeholder` for all three forms; `Warnings::MISSING_GENUS` only for
/// the inferred (third) form, since the other two carry an explicit "?"/"Missing" marker
/// the user wrote on purpose — all three spot-checked against the Java CLI oracle. Skips
/// the inferred form when the first word is a known taxonomic-note keyword that's NOT a
/// real epithet, or a surname particle ("van Berg") — a particle-led input is an author
/// name, not an epithet whose genus went missing.
fn apply_missing_genus_placeholder(ctx: &mut ParseContext, s: String) -> String {
    let mut missing: Option<String> = None;
    let mut emit_warning = false;
    if s.starts_with("\"? ") || s.starts_with("\"?\t") {
        let rest: String = s.chars().skip(3).collect();
        missing = Some(format!("? {}", java_trim(&rest)));
    } else if let Some(rest) = s
        .strip_prefix('?')
        .map(java_trim)
        .filter(|r| r.chars().next().is_some_and(char::is_lowercase))
    {
        // "? alba Smith", "?alba": the same explicit mark without the quote. Rust-only: Java
        // parsed a SCIENTIFIC name with the genus "?".
        missing = Some(format!("? {rest}"));
    } else if let Some(caps) = LONE_NOTHO_EPITHET.captures(&s) {
        // "× columbiana" was made the nothogenus Columbiana (#100)
        missing = Some(format!("? ×{}", &caps[1]));
        emit_warning = true;
    } else if s.starts_with("Missing ") {
        let rest: String = s.chars().skip(8).collect();
        if rest.chars().next().is_some_and(|c| c.is_lowercase()) {
            missing = Some(format!("? {rest}"));
        }
    } else if s.chars().count() > 1
        && s.chars().next().is_some_and(|c| c.is_lowercase())
        && (MISSING_GENUS_EPITHET.is_match(&s) || lone_epithet_of_a_species(ctx, &s))
        && !MISSING_GENUS_NOTE_KEYWORD.is_match(&s)
        && !token::is_particle(first_word(&s))
        && !matches!(LEADING_INFRAGEN_MARKER.is_match(&s), Ok(true))
        && !LEADING_FAMILY_GROUP_MARKER.is_match(&s)
    {
        missing = Some(format!("? {s}"));
        emit_warning = true;
    }
    if let Some(missing) = missing {
        ctx.name.type_ = NameType::Placeholder;
        if emit_warning {
            ctx.name.add_warning(warnings::MISSING_GENUS);
        }
        return missing;
    }
    s
}

/// A lone lower-case word is an epithet whose genus is missing when its author comes separately or
/// the rank says species or below: `denisi` + `(Arlé, 1939)` + species. Rust-only: it was made the
/// genus of an informal name, "Denisi sp.". Without a rank or an authorship it is a placeholder all
/// the same (#100): it may as well be a genus in lower case (`abelisaurus`), but there is no taxon to
/// anchor a name on. Only a rank above the species keeps it a uninomial (`abelisaurus` + genus).
fn lone_epithet_of_a_species(ctx: &ParseContext, s: &str) -> bool {
    LONE_EPITHET.is_match(s)
        && (ctx
            .authorship_input
            .as_deref()
            .is_some_and(|a| !java_trim(a).is_empty())
            || ctx
                .requested_rank
                .is_none_or(|r| r.is_species_or_below() || r == Rank::Unranked))
}

/// A qualifier in front of a capitalised genus: a question mark, glued or spaced (`?Sydonia alba`,
/// `? Dudresnaya sp.`, `?Monotremata`), or an open-nomenclature `cf.`/`aff.` (`cf. Platypeltis
/// croftii`, `aff. Tetradonia sp. BOLD:AEF5834`). Tokenised as is, the `?` / `Cf` became the
/// uninomial and the real genus was read as an author. Mirrors the in-name `Sydonia? alba` /
/// `Abies cf. alba` handling, and so is an `nr.` (`nr. Orbiculoidea sampsoni`, #131) — the mark
/// becomes the GENERIC epithet qualifier (`cf.`/`aff.`/`nr.`
/// normalised to lowercase with a dot) and a `?` also flags the name doubtful; `Pipeline::run` adds
/// INFORMAL once a species epithet is parsed (see `ParseContext::qualified_genus`). A `?` before a
/// lowercase epithet (`? alba`) is the missing-genus placeholder handled by
/// [`apply_missing_genus_placeholder`] and never reaches this capitalised form.
static LEADING_GENUS_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    // the genus may still carry HTML (`cf. <em>Dicopia</em> fragilis`) — strip_html runs later
    // or shouted, which a later step writes in title case (`cf. VERBENACEAE`, #232)
    Regex::new(r"^(?:(\?)(?-u:\s*)|(?i:(cf|aff|nr))\.?(?-u:\s+))((?:<[^>]+>)?\p{Lu}(?:\p{Ll}|\p{Lu}{2,}(?:(?-u:\s)|$)).*)$")
        .unwrap()
});

/// A species near the one named, written "sp. nr." or "n. sp. nr." after its epithet: "Phytocoris
/// ceanothicus, sp. nr.", "Bitoma parallela [sp.nr.]", "Dracaena goldieana spec.nr. Damen" (#131).
/// Group 1 the binomial, group 2 what follows.
static SPECIES_NEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?:(?-u:\s+)\(\p{Lu}\p{Ll}+\))?(?-u:\s+)\p{Ll}[\p{Ll}\-]+)(?:(?-u:\s*),(?-u:\s*)|(?-u:\s+))[\[(]?(?-u:\s*)(?:n\.(?-u:\s*))?(?:sp|spec)\.?(?-u:\s*)nr\.?(?-u:\s*)[\])]?((?-u:\s+).*)?$")
        .unwrap()
});

/// Writes a [`SPECIES_NEAR`] as the "nr." qualifier of the epithet, as "Trouessartia funiculata nr."
/// has it: it was an author "sp.nr.", or the epithet "n" of a species by "sp.nr.".
fn shorten_species_near(s: String) -> String {
    match SPECIES_NEAR.captures(&s) {
        // "Anoplotermes group sp. nr. E1 TB-2014": a group, no epithet
        Some(caps) if !caps[1].ends_with(" group") && !caps[1].ends_with(" complex") => {
            format!("{} nr.{}", &caps[1], caps.get(2).map_or("", |m| m.as_str()))
        }
        _ => s,
    }
}

/// See [`LEADING_GENUS_QUALIFIER`].
fn strip_leading_genus_qualifier(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = LEADING_GENUS_QUALIFIER.captures(&s) else {
        return s;
    };
    if caps.get(1).is_some() {
        ctx.name.set_epithet_qualifier(NamePart::Generic, "?");
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::QUESTION_MARKS_REMOVED);
    } else {
        let q = format!("{}.", caps[2].to_ascii_lowercase());
        ctx.name.set_epithet_qualifier(NamePart::Generic, &q);
    }
    ctx.qualified_genus = true;
    caps[3].to_string()
}

/// A question mark in brackets after the genus, `Agrion (?) satelles`, `Taeromys(?) marmosurus`,
/// `Agrion [?] satelles`: the doubt of the genus, as `?Agrion satelles`. Group 1 is the genus,
/// group 2 the epithet and what follows.
static BRACKETED_GENUS_DOUBT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s*)[(\[](?-u:\s*)\?(?-u:\s*)[)\]](?-u:\s*)(\p{Ll}[\p{Ll}\-]+\.?(?:(?-u:\s).*)?)$")
        .unwrap()
});

/// A question mark inside a subgenus's brackets, before or after it, or glued after them: `Glenea
/// (? Macroglenea) anulicornis`, `Glenea (Macroglenea?) anulicornis`, `Glenea (Macroglenea)?
/// anulicornis`. Group 1 is the genus, 2, 3 or 4 the subgenus, 5 the epithet and what follows.
static BRACKETED_SUBGENUS_DOUBT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s*)\((?:(?-u:\s*)\?(?-u:\s*)(\p{Lu}\p{Ll}+)(?-u:\s*)\)|(?-u:\s*)(\p{Lu}\p{Ll}+)(?-u:\s*)\?(?-u:\s*)\)|(?-u:\s*)(\p{Lu}\p{Ll}+)(?-u:\s*)\)\?)(?-u:\s*)(\p{Ll}[\p{Ll}\-]+\??(?:(?-u:\s).*)?)$")
        .unwrap()
});

/// A question mark in brackets after a genus, before its author or at the end, or at the end of a
/// species name: `Agrion (?) Selys, 1840`, `Agrion virgo (?)`. Group 1 the name, group 2 what follows.
/// Between an epithet and an author it stands for the unknown author of the basionym, `Tragacantha
/// leporina (?) Kuntze`.
static BRACKETED_DOUBT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?:(?-u:\s+)\(\p{Lu}\p{Ll}+\))?(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+){0,2})(?-u:\s*)[(\[](?-u:\s*)\?(?-u:\s*)[)\]]((?-u:\s).*)?$").unwrap()
});

/// An open-nomenclature qualifier inside a subgenus's brackets: `Rubus (cf. Rubus) fruticosus`.
static QUALIFIED_SUBGENUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s*)\()(?-u:\s*)(cf|aff|nr)\.?(?-u:\s+)(\p{Lu}\p{Ll}+\)(?:(?-u:\s).*)?)$").unwrap()
});

/// A question mark between a rank marker and its epithet: `subsp. ?plicatus`, `var. ? rivularis`,
/// `var. (?) pubescens`. Group 1 what comes before, group 2 the epithet and what follows.
static DOUBT_AFTER_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s).*(?-u:\s)(?:subsp|ssp|var|subvar|f|subf|forma)\.?)(?-u:\s*)(?:\?|\(\?\))(?-u:\s*)(\p{Ll}[\p{Ll}\-]{2,}(?:(?-u:\s).*)?)$").unwrap()
});

/// See [`BRACKETED_DOUBT`], [`QUALIFIED_SUBGENUS`] and [`DOUBT_AFTER_MARKER`]. The bracket was left
/// unparsed without doubting the name, `cf. Rubus` a basionym author, and `?plicatus` a phrase.
fn qualify_bracketed_doubt(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = QUALIFIED_SUBGENUS.captures(&s) {
        ctx.name
            .set_epithet_qualifier(NamePart::Infrageneric, &format!("{}.", &caps[2]));
        ctx.qualified_genus = true;
        return format!("{}{}", &caps[1], &caps[3]);
    }
    if !s.contains('?') {
        return s;
    }
    if let Some(caps) = DOUBT_AFTER_MARKER.captures(&s) {
        ctx.name.set_epithet_qualifier(NamePart::Infraspecific, "?");
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::QUESTION_MARKS_REMOVED);
        ctx.qualified_genus = true;
        return format!("{} {}", &caps[1], &caps[2]);
    }
    if let Some(caps) = BRACKETED_DOUBT.captures(&s) {
        let rest = caps.get(2).map_or("", |m| m.as_str());
        let next = first_word(rest.trim_start());
        let genus = !caps[1].contains(char::is_whitespace);
        if next.is_empty()
            || genus && (!next.starts_with(char::is_lowercase) || token::is_particle(next))
        {
            return format!("{} ?{rest}", &caps[1]);
        }
    }
    s
}

/// See [`BRACKETED_GENUS_DOUBT`] and [`BRACKETED_SUBGENUS_DOUBT`]. The bracket made a uninomial and
/// the epithet its author, or unparsed with a separate authorship; the `?` is now the qualifier of
/// the genus or the subgenus, as a leading `?Genus` is ([`strip_leading_genus_qualifier`]), and
/// flags the name doubtful (#174). A particle after it opens an author (`Agrion (?) de Selys`).
fn strip_bracketed_genus_doubt(ctx: &mut ParseContext, s: String) -> String {
    let (out, part, epithet) = if let Some(caps) = BRACKETED_GENUS_DOUBT.captures(&s) {
        (
            format!("{} {}", &caps[1], &caps[2]),
            NamePart::Generic,
            caps[2].split_whitespace().next().unwrap_or("").to_string(),
        )
    } else if let Some(caps) = BRACKETED_SUBGENUS_DOUBT.captures(&s) {
        let subgenus = caps
            .get(2)
            .or(caps.get(3))
            .or(caps.get(4))
            .unwrap()
            .as_str();
        (
            format!("{} ({subgenus}) {}", &caps[1], &caps[5]),
            NamePart::Infrageneric,
            caps[5].split_whitespace().next().unwrap_or("").to_string(),
        )
    } else {
        return s;
    };
    if token::is_particle(&epithet) {
        return s;
    }
    ctx.name.set_epithet_qualifier(part, "?");
    ctx.name.doubtful = true;
    ctx.name.add_warning(warnings::QUESTION_MARKS_REMOVED);
    ctx.qualified_genus = true;
    out
}

/// A taxon followed by `gen.` and what it says about an unnamed genus in it: `Carabidae gen. sp.`,
/// `Amblyopinina gen. sp. 83 JJS-2019`, `Elachistidae gen. elachJanzen01 sp. Janzen592`,
/// `Carabidae gen. 3` — or the name of a genus-group taxon in it: `Achatinella gen. Baldwinia Ancey,
/// 1899` (#174). Group 1 is the taxon, group 2 what follows `gen`.
static GENUS_DESIGNATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)gen(?:\.(?-u:\s*)|(?-u:\s+))(\S.*?)(?-u:\s*)$").unwrap()
});

/// A taxon followed by `fam.` and the designation of an unnamed family in it, a letter, a code or an
/// unnamed genus: `Digenea fam. B sp. MAT.CG.2`, `Mesostigmata fam. MRY1 sp.`, `Tetraphyllidea fam.
/// gen. sp. scpl02`. Group 1 is the taxon, group 2 the designation. A family's name after `fam.`
/// and the placeholders (`fam. indet.`, `fam. Incertae sedis`, `fam. n.`) are not.
static FAMILY_DESIGNATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)fam\.?(?-u:\s+)((?:\p{Lu}|\p{Lu}+\d[\p{L}\d]*|gen\.)(?:(?-u:\s+).*)?)$")
        .unwrap()
});

/// See [`FAMILY_DESIGNATION`]. As for [`GENUS_DESIGNATION`], the designation, marker included, is
/// the phrase of an informal name on the taxon, of rank SPECIES when it designates a species too,
/// else FAMILY. Read as is, `fam` became the epithet and the rest its author.
fn stash_family_designation(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = FAMILY_DESIGNATION.captures(&s) else {
        return s;
    };
    let species = GENUS_DESIGNATION_SPECIES.is_match(&caps[2]);
    let phrase_start = caps.get(1).unwrap().end();
    ctx.name.phrase = Some(java_trim(&s[phrase_start..]).to_string());
    ctx.name.rank = if species { Rank::Species } else { Rank::Family };
    ctx.name.type_ = NameType::Informal;
    caps[1].to_string()
}

/// A uninomial labelled with its rank, `Ojrotella gen.`. Group 1 is the uninomial.
static BARE_GENUS_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)gen\.?(?-u:\s*)$").unwrap());

/// What a [`GENUS_DESIGNATION`] may not start with: the placeholders Preflight owns (`gen. indet.`,
/// `gen. inc.`, `gen. et sp. indet.`).
static GENUS_DESIGNATION_EXCLUDED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:indet|inc|incertae|et|&)(?-u:\b)").unwrap());

/// A new genus, `gen. n.` / `gen. nov.`: the nom-note step's, unless a new species of it follows
/// (`Monimiaceae gen. nov. sp. (Mt Hemmant)`).
static GENUS_DESIGNATION_NOVA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:n|nov)\.?(?:(?-u:\s)|$)").unwrap());

/// A species marker in a [`GENUS_DESIGNATION`]: the unnamed taxon is a species of the unnamed genus.
/// A lowercase epithet at the end does too (`Entiminae gen. 3 stolidus`).
static GENUS_DESIGNATION_SPECIES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i:(?:^|(?-u:\s)|n_)(?:sp|spp|spec|nsp)(?:\.|(?-u:\s)|_|$))|(?-u:\s)\p{Ll}{3,}$")
        .unwrap()
});

/// An author after `gen.`, the genus's own: a capitalised word and straight after it its year,
/// `Fabricius, 1807`.
static GENUS_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\p{Lu}\p{Ll}+\.?(?-u:\s*),?(?-u:\s*)(?-u:\d{4})(?-u:\b)").unwrap()
});

/// A genus-group name after `gen.`: a capitalised word of letters, no code.
static GENUS_GROUP_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}\p{Ll}{2,}(?:(?-u:\s)|$)").unwrap());

/// See [`GENUS_DESIGNATION`]. Read as is, `gen` became the species epithet and the rest its author.
/// A designation is the phrase of an informal name on the taxon, as the glued `Rossellidae_n_gen`
/// is ([`GLUED_NEW_GENUS`]): marker included, of rank SPECIES when it designates a species too,
/// else GENUS. A genus-group name is an unranked infrageneric name, as after `unr.`, unless a
/// species marker follows (`Eucoilinae gen. Schick sp. 4 MB390` designates a species).
fn stash_genus_designation(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = BARE_GENUS_MARKER.captures(&s) {
        // `Ojrotella gen.`: the rank of the uninomial
        if ctx.requested_rank.is_none_or(|r| r == Rank::Genus) {
            ctx.name.rank = Rank::Genus;
            return caps[1].to_string();
        }
        return s;
    }
    let Some(caps) = GENUS_DESIGNATION.captures(&s) else {
        return s;
    };
    let rest = caps.get(2).unwrap().as_str();
    let species = GENUS_DESIGNATION_SPECIES.is_match(rest);
    if GENUS_DESIGNATION_EXCLUDED.is_match(rest)
        || (!species && GENUS_DESIGNATION_NOVA.is_match(rest))
    {
        return s;
    }
    if !species && GENUS_AUTHOR.is_match(rest) {
        // `Aegeria gen. Fabricius, 1807`: the genus and its author
        if ctx.requested_rank.is_none_or(|r| r == Rank::Genus) {
            ctx.name.rank = Rank::Genus;
        }
        return format!("{} {rest}", &caps[1]);
    }
    if !species && GENUS_GROUP_WORD.is_match(rest) {
        return format!("{} unr. {rest}", &caps[1]);
    }
    let phrase_start = caps.get(1).unwrap().end();
    ctx.name.phrase = Some(java_trim(&s[phrase_start..]).to_string());
    ctx.name.rank = if species { Rank::Species } else { Rank::Genus };
    ctx.name.type_ = NameType::Informal;
    caps[1].to_string()
}

/// A classification path written as abbreviated rank markers, `supf. Arrenuroidea fam. Arrenuridae`
/// / `phy. Annelida cla. Polychaeta` / `(supergen. Allopsontus)`: the last taxon is the name, at
/// the last marker's rank; every earlier `marker. Taxon` pair is dropped. Read as is, the first
/// marker became the uninomial (`Supf`) and the rest its author. Only the lowercase, dotted
/// abbreviations seen in the wild count, so a capitalised `Gen. Nov.` or a real genus never does.
/// (`trib.`/`subtrib.`/`subfam.` keep their own step, [`strip_supra_rank_prefix`].)
static LINEAGE_HEAD_PAIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:{LINEAGE_MARKERS})\.(?-u:\s+)[\p{{Lu}}][\p{{L}}]+(?-u:\s+)((?:{LINEAGE_MARKERS})\..+)$"
    ))
    .unwrap()
});
static LINEAGE_LAST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:\(({LINEAGE_MARKERS})\.(?-u:\s+)([\p{{Lu}}][\p{{L}}]+)\)|({LINEAGE_MARKERS})\.(?-u:\s+)([\p{{Lu}}][\p{{L}}]+(?:(?-u:\s).*)?))$"
    ))
    .unwrap()
});
const LINEAGE_MARKERS: &str =
    "phy|subphy|cla|subc|infc|supo|ord|subo|info|supf|fam|subf|supergen|gen";

fn lineage_marker_rank(marker: &str) -> Option<Rank> {
    Some(match marker {
        "phy" => Rank::Phylum,
        "subphy" => Rank::Subphylum,
        "cla" => Rank::Class,
        "subc" => Rank::Subclass,
        "infc" => Rank::Infraclass,
        "supo" => Rank::Superorder,
        "ord" => Rank::Order,
        "subo" => Rank::Suborder,
        "info" => Rank::Infraorder,
        "supf" => Rank::Superfamily,
        "fam" => Rank::Family,
        "subf" => Rank::Subfamily,
        "supergen" => Rank::Supergenus,
        "gen" => Rank::Genus,
        _ => return None,
    })
}

/// See [`LINEAGE_LAST`].
fn strip_rank_lineage(ctx: &mut ParseContext, s: String) -> String {
    let mut path = s.as_str();
    while let Some(caps) = LINEAGE_HEAD_PAIR.captures(path) {
        path = caps.get(1).unwrap().as_str();
    }
    let Some(caps) = LINEAGE_LAST.captures(path) else {
        return s;
    };
    let (marker, taxon) = match (caps.get(1), caps.get(3)) {
        (Some(m), _) => (m.as_str(), caps.get(2).unwrap().as_str()),
        (None, Some(m)) => (m.as_str(), caps.get(4).unwrap().as_str()),
        (None, None) => return s,
    };
    match lineage_marker_rank(marker) {
        Some(rank) => {
            ctx.name.rank = rank;
            taxon.to_string()
        }
        None => s,
    }
}

/// The higher classification between a name and its author, as one museum exports it: `Physa turrita
/// subterclass Tectipleura A. E. Férussac, 1814`, `Carcinus maenas subsection Heterotremata section
/// Eubrachyura (Linnaeus, 1758)`. Group 1 the name, group 2 the classification, group 3 the author.
/// Behind a genus alone only the ranks no infrageneric name has, or two of them: `Rubus series
/// Radulae` is one.
static GLUED_CLASSIFICATION: LazyLock<Regex> = LazyLock::new(|| {
    const NAME: &str = r"\p{Lu}\p{Ll}+(?:\s+\(\p{Lu}\p{Ll}+\))?";
    const EPITHETS: &str = r"\s+\p{Ll}[\p{Ll}\-]+(?:\s+\p{Ll}[\p{Ll}\-]+)??(?:\s+(?:subsp|var|f)\.\s+\p{Ll}[\p{Ll}\-]+)?";
    const HIGH: &str = "higher taxon|subterclass|parvorder|infraphylum|supercohort";
    const TAXON: &str = r"\s+\p{Lu}\p{Ll}+";
    const SECOND: &str = r"\s+(?:section|epifamily)\s+\p{Lu}\p{Ll}+";
    Regex::new(&format!(
        r"^(?:({NAME}{EPITHETS})(\s+(?:{HIGH}|(?:sub)?section|division){TAXON}(?:{SECOND})?)|({NAME})(\s+(?:(?:{HIGH}){TAXON}(?:{SECOND})?|subsection{TAXON}{SECOND})))(\s.*)?$"
    ))
    .unwrap()
});

/// See [`GLUED_CLASSIFICATION`]: it goes, with a warning. The rank became an epithet and the taxon the
/// first author.
fn strip_glued_classification(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = GLUED_CLASSIFICATION.captures(&s) else {
        return s;
    };
    let name = caps.get(1).or(caps.get(3)).map_or("", |m| m.as_str());
    let taxa = caps.get(2).or(caps.get(4)).map_or("", |m| m.as_str());
    if is_indet_species_marker(second_word(name)) {
        return s;
    }
    ctx.name
        .add_warning(&format!("{}{}", warnings::REMOVED_PREFIX, java_trim(taxa)));
    format!("{name}{}", caps.get(5).map_or("", |m| m.as_str()))
}

/// A stray species label in front of a binomial or trinomial, `Sp. Abacobius jekelii` /
/// `spec. Abacobius jekelii` (~900 CLB names): read as is, `Sp` became the uninomial and the name
/// its author. The label is dropped; a plain binomial head gets the SPECIES rank it announces,
/// anything richer keeps the rank parsing infers.
static LEADING_SPECIES_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:[Ss]p|[Ss]pec)\.(?-u:\s+)([\p{Lu}][\p{L}.]*(?:(?-u:\s+)\([\p{Lu}][\p{L}]*\))?(?-u:\s+)[\p{Ll}].*)$",
    )
    .unwrap()
});
static BINOMIAL_HEAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^[\p{Lu}][\p{L}.]*(?:(?-u:\s+)\([\p{Lu}][\p{L}]*\))?(?-u:\s+)[\p{Ll}][\p{L}\-]*(?:(?-u:\s+)[^\p{Ll}].*)?$",
    )
    .unwrap()
});

/// See [`LEADING_SPECIES_LABEL`].
fn strip_leading_species_label(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = LEADING_SPECIES_LABEL.captures(&s) else {
        return s;
    };
    let name = caps[1].to_string();
    if BINOMIAL_HEAD.is_match(&name) {
        ctx.name.rank = Rank::Species;
    }
    name
}

// ---- Step 5: stripInfraRankLetters ----

/// Java GREEK_MARKER_TEST (StripAndStash.java:316-317):
/// `.*[\p{Ll}.]\s*[α-ω⍺](?:\s+|\.\s*)\p{Ll}.*`, no flags. Has `\s` (x2) and
/// `\p{Ll}` -> only `\s` ASCII-scoped. Called via `.matches()` on a `.*CORE.*` pattern —
/// equivalent to an unanchored `is_match` on CORE alone (dropping the `.*` bookends) since
/// `.` matches any non-newline char and no name string embeds a newline — restructured to
/// the core-only form. Extended beyond Java with the German `ß` (U+00DF), which digitised floras
/// print for β ("Capitularia pyxidata ß longipes"), but only as a word of its own: glued to a
/// letter it is the one in a surname (`Weiß`).
static GREEK_MARKER_TEST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[\p{Ll}.](?:(?-u:\s*)[\x{03B1}-\x{03C9}\x{237A}]|(?-u:\s+)\x{00DF})(?:(?-u:\s+)|\.(?-u:\s*))\p{Ll}",
    )
    .unwrap()
});

/// The lookalike `ß` for β as the epithet itself, after its rank marker (group 1): `var. ß`.
static ESZETT_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"((?-u:\s)(?:var|subvar|f|fo|forma|subsp|ssp)\.?(?-u:\s+))\x{00DF}((?-u:\s)|$)")
        .unwrap()
});

/// Java STAR_MARKER_TEST (StripAndStash.java:318-319): `.*\p{Ll}\s+\*+\s+\p{Ll}.*`, no
/// flags. Has `\s` (x2) and `\p{Ll}` -> only `\s` ASCII-scoped. Same `.*CORE.*` ->
/// core-only restructuring as `GREEK_MARKER_TEST`.
static STAR_MARKER_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Ll}(?-u:\s+)\*+(?-u:\s+)\p{Ll}").unwrap());

/// Java GREEK_MARKER (StripAndStash.java:320-321):
/// `([\p{Ll}.])\s*[α-ω⍺](?:\s+|\.\s*)(?=[\p{Ll}])`, no flags (so Java's own `\s` here is
/// ASCII-only). Has a trailing LOOKAHEAD (not consumed by the match, so the replacement's
/// "$1 " leaves the following lowercase letter untouched right after it) -> needs
/// `fancy_regex` (the `regex` crate has no lookaround at all). NOT restructured to a
/// captured-and-reinserted group (unlike the `_TEST` sibling above): this pattern is used
/// for `.replaceAll`, and Java's zero-width lookahead lets a SECOND marker reuse the same
/// letter as ITS trailing-lookahead target when markers are adjacent — a capturing/consuming
/// rewrite would swallow that letter on the first match and miss the second (the same
/// adjacency asymmetry `regexes::CORRIG`'s doc comment documents at length). Greek-letter
/// rank markers are rare enough that the corpus gate is unlikely to exercise (and so could
/// not catch) such a subtle divergence, so the safer verbatim port is used instead.
/// `fancy_regex` has NO ASCII/non-Unicode mode at all — `(?-u:…)` is a hard parse error in
/// it, unconditionally (`fancy_regex::parse`'s flag parser rejects `-u` outright, unlike the
/// `regex` crate) — so ASCII-only `\s` is spelled out here as the literal Java ASCII
/// whitespace set `[ \t\n\x0B\f\r]` (space/tab/LF/VT/FF/CR) instead of the `\s` shorthand,
/// rather than attempting to scope it. The `ß` lookalike for β as in [`GREEK_MARKER_TEST`].
static GREEK_MARKER: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r"([\p{Ll}.])(?:[ \t\n\x0B\f\r]*[\x{03B1}-\x{03C9}\x{237A}]|[ \t\n\x0B\f\r]+\x{00DF})(?:[ \t\n\x0B\f\r]+|\.[ \t\n\x0B\f\r]*)(?=[\p{Ll}])",
    )
    .unwrap()
});

/// Java STAR_MARKER (StripAndStash.java:322-323): `(?<=\p{Ll})\s+\*+\s+(?=\p{Ll})`, no
/// flags (ASCII-only `\s` in Java). Both boundaries are lookaround (lookbehind AND
/// lookahead) -> `fancy_regex`, same adjacency reasoning as `GREEK_MARKER`. Same
/// `fancy_regex`-has-no-ASCII-mode constraint as `GREEK_MARKER` -> `\s` spelled out as the
/// literal ASCII whitespace set rather than `(?-u:…)`-scoped.
static STAR_MARKER: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"(?<=\p{Ll})[ \t\n\x0B\f\r]+\*+[ \t\n\x0B\f\r]+(?=\p{Ll})").unwrap()
});

/// A "?." standing between a rank marker's abbreviation and the epithet, "Phalaris canariensis L.
/// m. ?. bracteata Jansen & Wacht.": an OCR artefact or a garbled second marker. Group 1 = the
/// marker, group 2 = the epithet's first letter.
static STRAY_QMARK_AFTER_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\s\p{Ll}{1,12}\.)(?-u:\s+)\?\.((?-u:\s+)\p{Ll})").unwrap());

/// See [`STRAY_QMARK_AFTER_MARKER`]: dropped, so the marker reaches its epithet. Rust-only.
fn strip_stray_qmark_after_marker(s: String) -> String {
    if !s.contains("?.") {
        return s;
    }
    STRAY_QMARK_AFTER_MARKER
        .replace_all(&s, "$1$2")
        .into_owned()
}

/// A Greek letter numbering a variety after the author of the species, the usual form of old botanical
/// works: `Rosa canina L. β dumetorum`, `Rosa canina Smith, 1900 β. dumetorum`. Group 1 what stands
/// before the letter, group 2 the epithet and what follows. The letter alone went, and the epithet
/// was left over or became an author, `Smith dumetorum`; it marks an unranked infraspecific name
/// there as it does right after the epithet (#90).
static GREEK_LETTER_AFTER_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)\p{Ll}[\p{Ll}\-]+(?-u:\s+)[(\p{Lu}](?:.*?[\p{L}.\d)])?)(?-u:\s*),?(?-u:\s+)[\x{03B1}-\x{03C9}](?-u:\.\s*|\s+)(\p{Ll}[\p{Ll}\-]{2,}(?:(?-u:\s).*)?)$").unwrap()
});

/// Java `StripAndStash.stripInfraRankLetters` (StripAndStash.java:703-717). Strips
/// Greek-like single-letter rank markers (α, β, …, and the APL-alpha lookalike U+237A) and
/// informal "***" markers sitting between two lowercase epithets — fungal rank markers
/// that must not be converted to ASCII letters or taken as authorship by downstream passes.
/// E.g. "Foo bar α baz" -> "Foo bar baz" and "Foo bar *** baz" -> "Foo bar baz" (both
/// spot-checked against the Java CLI oracle, which then parses the collapsed three-word
/// form as a normal trinomial).
fn strip_infra_rank_letters(_ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = GREEK_LETTER_AFTER_AUTHOR.captures(&s) {
        let last = caps[1].split_whitespace().last().unwrap_or_default();
        if !is_rank_marker_word(last.trim_end_matches('.')) {
            return format!("{} infrasp. {}", &caps[1], &caps[2]);
        }
    }
    if s.contains('\u{237A}') || GREEK_MARKER_TEST.is_match(&s) || STAR_MARKER_TEST.is_match(&s) {
        let s = fancy_replace_all(&GREEK_MARKER, &s, |caps| format!("{} ", &caps[1]));
        return fancy_replace_all(&STAR_MARKER, &s, |_| " ".to_string());
    }
    s
}

// ---- Step 6: normaliseLetterSubdivisionMarker ----

/// Java LETTER_SUBDIVISION_MARKER (StripAndStash.java:131-135),
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode, ported verbatim. Old floras
/// subdivide a species informally with letters ("a.", "b.", "a.b.") between the species
/// name and a trailing epithet.
static LETTER_SUBDIVISION_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}[\p{Ll}-]+\s+[\p{Ll}][\p{Ll}-]+(?:\s+\p{Lu}[\p{Ll}]*\.?)*)\s+((?:[a-z]\.){1,3}[a-z]?)\s+([\p{Ll}][\p{Ll}-]{2,})(\s+[\p{Lu}(].*)?\s*$",
    )
    .unwrap()
});

/// Java `RankMarkers.LETTER_SUBDIVISION` (RankMarkers.java:21): the synthetic single-token
/// marker `StripAndStash` substitutes for informal letter-based species subdivisions, so
/// the rank-marker machinery treats the trailing epithet as an infraspecific one of unknown
/// rank, `Rank::InfraspecificName`. Never appears in user input.
const LETTER_SUBDIVISION: &str = "infrasubdivision";

/// Java `RankMarkers.matchInfraspecific(String) != null` — MINIMAL existence-only port.
/// This is a small pre-existing stand-in for the real `RankMarkers.INFRASPECIFIC` map (word
/// -> `Rank`), predating `rank_markers.rs` (the dedicated rank-handling module, which now
/// carries the full word -> `Rank` map); only the boolean null-check this one call site
/// (`normalise_letter_subdivision_marker` below) needs is kept here rather than routed
/// through that module (see `rank_markers.rs`'s own module doc for the cross-reference).
/// Key set transcribed verbatim from `RankMarkers.java`'s `INFRASPECIFIC` map (including
/// `LETTER_SUBDIVISION` itself, which Java's own map also carries as a key, and the
/// non-letter `"*"` key, which this call site can never actually produce). In practice the
/// calling regex can only ever split a SINGLE ASCII lowercase letter into `segments[0]`
/// (see the doc comment below), so only the `"f"` entry is reachable here — the full key
/// set is nonetheless transcribed in full (not hand-trimmed down to just "f") so this stays
/// an honest stand-in for the real map, not a call-site-specific shortcut.
const KNOWN_INFRASPECIFIC_MARKERS: &[&str] = &[
    LETTER_SUBDIVISION,
    "subsp",
    "ssp",
    "var",
    "subvar",
    "subv",
    "f",
    "forma",
    "form",
    "fo",
    "subf",
    "subforma",
    "pv",
    "pathovar",
    "bv",
    "biovar",
    "ct",
    "chemoform",
    "sv",
    "serovar",
    "morph",
    "morphovar",
    "phagovar",
    "nat",
    "natio",
    "mut",
    "mutatio",
    "agamosp",
    "agamossp",
    "agamovar",
    "conv",
    "convar",
    "subspec",
    "variety",
    "fm",
    "fma",
    "prol",
    "proles",
    "ab",
    "aberration",
    "strain",
    "str",
    "st",
    "m",
    "r",
    "morpha",
    "monstr",
    "mod",
    "modif",
    "modificatio",
    "*",
];

fn is_known_infraspecific_marker(word: &str) -> bool {
    KNOWN_INFRASPECIFIC_MARKERS.contains(&word.to_lowercase().as_str())
}

/// Java `StripAndStash.normaliseLetterSubdivisionMarker` (StripAndStash.java:719-737).
/// Rewrites an informal letter-based subdivision marker ("a.", "b.", "a.b.") to the
/// synthetic `LETTER_SUBDIVISION` token, UNLESS the "letter" is itself a real rank marker
/// ("f." = forma), in which case the input is left alone for the normal rank-marker path.
/// Any abbreviated author before the marker is left in place (dropped by the mid-name-author
/// logic downstream — not this step's concern). Both branches spot-checked against the Java
/// CLI oracle: "Graphis scripta L. a.b pulverulenta" is rewritten (Java ranked it OTHER),
/// "Graphis scripta L. f. pulverulenta" comes back `rank=FORM` (left alone).
fn normalise_letter_subdivision_marker(_ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = LETTER_SUBDIVISION_MARKER.captures(&s) {
        let marker = caps.get(2).unwrap().as_str();
        // Java: `m.group(2).split("[^a-z]+")`. The only non-"[a-z]" character `marker` can
        // ever contain is '.' (its own capturing group is `(?:[a-z]\.){1,3}[a-z]?`), so
        // splitting on '.' and dropping empty pieces reproduces Java's regex-split +
        // trailing-empty-discard exactly for this constrained shape (consecutive dots can't
        // occur either, so no internal empty pieces are possible).
        let segments: Vec<&str> = marker.split('.').filter(|seg| !seg.is_empty()).collect();
        // Rust-only: also the "s." of a subspecies (`authorship_split::is_subspecies_s`), not in
        // the map because it stands for other things elsewhere
        let real_marker = segments.len() == 1
            && (is_known_infraspecific_marker(segments[0]) || segments[0] == "s");
        if !real_marker {
            let g1 = caps.get(1).unwrap().as_str();
            let g3 = caps.get(3).unwrap().as_str();
            let author = caps.get(4).map_or("", |m| m.as_str());
            // "v." is a variety, as Java's RankUtils has it; "v. der" opens an author, and "s.l.
            // sensu" a note
            if token::is_particle(g3) || MISSING_GENUS_NOTE_KEYWORD.is_match(g3) {
                return s;
            }
            let marker = if marker == "v." {
                "var."
            } else {
                LETTER_SUBDIVISION
            };
            return format!("{g1} {marker} {g3}{author}");
        }
    }
    s
}

// ---- Step 7: repairQuestionMarkInWord ----

/// Java LETTER_QMARK_LETTER (StripAndStash.java:295): `.*\p{L}\?\p{L}.*`, no flags. Has
/// `\p{L}` and an unescaped wildcard `.*` bookends, no `\s`/`\d`/`\w`/`\b` atoms at all ->
/// nothing to ASCII-scope. Called via `.matches()` on a `.*CORE.*` shape -> restructured to
/// the core-only `is_match` form (same reasoning as `GREEK_MARKER_TEST`). Shared with
/// `stripAuthorshipMarkers` (StripAndStash.java:440, ported below as
/// `strip_authorship_markers`) — defining it once here makes it directly reusable by that
/// call site too.
static LETTER_QMARK_LETTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{L}\?\p{L}").unwrap());

/// Java QMARK_BETWEEN_LETTERS (StripAndStash.java:296): `(\p{L})\?(\p{L})`, no flags. No
/// `\s`/`\d`/`\w`/`\b` atoms -> nothing to scope, ported verbatim. Shared with
/// `stripAuthorshipMarkers` (ported below as `strip_authorship_markers`), same as its
/// sibling above.
static QMARK_BETWEEN_LETTERS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\p{L})\?(\p{L})").unwrap());

/// U+FFFD REPLACEMENT CHARACTER(s) between two letters.
static LETTER_FFFD_LETTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\p{L})\x{FFFD}+(\p{L})").unwrap());

/// The replacement character a broken encoding leaves for a letter ("Fusinus eucos\u{FFFD}nius",
/// "Guen\u{FFFD}e 1857") is a missing letter, like a "?" inside a word: removed, it no longer
/// splits the word in two. Pipeline flags it, see [`lost_letter_words`].
fn remove_replacement_characters(mut s: String) -> String {
    if s.contains('\u{FFFD}') {
        while LETTER_FFFD_LETTER.is_match(&s) {
            s = LETTER_FFFD_LETTER.replace_all(&s, "$1$2").into_owned();
        }
    }
    s
}

/// A `?` for a lost apostrophe: `d?Orbigny`, `L?Hér.`, `O?Donoghue`.
static LOST_APOSTROPHE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[^\p{L}])([dDlLO])\?(\p{Lu})").unwrap());

/// Puts the apostrophe back that a broken encoding turned into a `?` after an elided particle or
/// an O': `d'Orbigny`, not the glued `dOrbigny` that was read as an epithet (#104). Flagged
/// `UNUSUAL_CHARACTERS`, as the lost letters are.
fn repair_lost_apostrophe(name: Option<&mut ParsedName>, s: String) -> String {
    if s.contains('?') && LOST_APOSTROPHE.is_match(&s) {
        if let Some(name) = name {
            name.add_warning(warnings::UNUSUAL_CHARACTERS);
        }
        return LOST_APOSTROPHE.replace_all(&s, "$1$2'$3").into_owned();
    }
    s
}

/// A word with a `?` or U+FFFD between two of its letters.
static LOST_LETTER_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\p{L}[\p{L}?\x{FFFD}]*[?\x{FFFD}][\p{L}?\x{FFFD}]*\p{L}").unwrap()
});

/// A double surname with a `?` for the last letter of its first part, and perhaps of the second:
/// `Petrovi?-Obradovi?`.
static LOST_LETTER_BEFORE_HYPHEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Lu}[\p{L}?]*\p{Ll}\?-\p{Lu}[\p{L}?]*").unwrap());

/// The words of `s` that [`repair_question_mark_in_word`] glues, as (glued, verbatim). A broken
/// encoding put the `?` or U+FFFD in place of a letter, so the verbatim spelling is the truer one
/// for an author: `(S?rensen, 1873)` is no author Srensen (#104).
pub(crate) fn lost_letter_words(s: &str) -> Vec<(String, String)> {
    let s = repair_lost_apostrophe(None, s.to_string());
    let mut words: Vec<(String, String)> = LOST_LETTER_BEFORE_HYPHEN
        .find_iter(&s)
        .map(|m| (m.as_str().replace('?', ""), m.as_str().to_string()))
        .collect();
    let s = LOST_LETTER_BEFORE_HYPHEN.replace_all(&s, "");
    let glued = LOST_LETTER_WORD
        .find_iter(&s)
        .map(|m| m.as_str())
        .filter(|w| LETTER_QMARK_LETTER.is_match(w) || LETTER_FFFD_LETTER.is_match(w))
        .map(|w| {
            let glued = remove_qmarks_between_letters(remove_replacement_characters(w.to_string()));
            (glued, w.to_string())
        });
    words.extend(glued);
    words
}

/// Removes every "?" between two letters. Matches of [`QMARK_BETWEEN_LETTERS`] share their letters
/// ("D?s?gl."), so one pass leaves every second one — Java's did, and a later step then took the
/// rest of the word's punctuation with it ("Dsgl").
fn remove_qmarks_between_letters(mut s: String) -> String {
    if s.contains("?-") {
        s = LOST_LETTER_BEFORE_HYPHEN
            .replace_all(&s, |c: &regex::Captures| c[0].replace('?', ""))
            .into_owned();
    }
    while LETTER_QMARK_LETTER.is_match(&s) {
        s = QMARK_BETWEEN_LETTERS.replace_all(&s, "$1$2").into_owned();
    }
    s
}

/// Java `StripAndStash.repairQuestionMarkInWord` (StripAndStash.java:739-748). A "?" inside
/// a word is a transcription artefact for a missing letter ("Istv?nffi") — strips the "?"
/// and glues the surrounding word parts directly together (no placeholder letter is
/// guessed: "Istv?nffi" -> "Istvnffi"). Java flagged doubtful + `QUESTION_MARKS_REMOVED`; here
/// Pipeline flags it once the parse is done, see [`lost_letter_words`]. (The
/// identical inline logic also opens the separate `stripAuthorshipMarkers`
/// auxiliary-authorship path (ported below as `strip_authorship_markers`) —
/// `StripAndStash.java` duplicates it rather than sharing a helper, so this port does too,
/// reusing the same static patterns.)
fn repair_question_mark_in_word(ctx: &mut ParseContext, s: String) -> String {
    let s = remove_replacement_characters(repair_lost_apostrophe(Some(&mut ctx.name), s));
    if s.contains('?') {
        return remove_qmarks_between_letters(s);
    }
    s
}

// ---- Step 8: stripStrainDesignation ----

/// Java STRAIN_DESIGNATION (StripAndStash.java:175-179):
/// `\s+(?:str|strain)\b\s*\.?(?:\s+(?:str|strain)\b\s*\.?)*\s*(['"])(.+?)\1\s*$`,
/// `Pattern.CASE_INSENSITIVE` (so Java's `\s`/`\b` here are ASCII-only). Has a BACKREFERENCE
/// (`\1`, matching whichever quote char group 1 captured) -> needs `fancy_regex` (the
/// `regex` crate has no backreferences at all). Contains a literal `"` -> `r#"…"#` raw
/// string. `fancy_regex` has no ASCII/non-Unicode mode at all (`(?-u:…)` is a hard parse
/// error, unconditionally — see `GREEK_MARKER`'s doc comment for the same constraint), so
/// `\s` is spelled out as the literal ASCII whitespace set `[ \t\n\x0B\f\r]` rather than
/// scoped; `\b` is left as `fancy_regex`'s only option (Unicode word-boundary) — a divergence
/// from Java's ASCII `\b` only for a "str"/"strain" token directly abutting a non-ASCII
/// word character with no space, vanishingly rare in practice and forced by this crate's
/// architecture rather than a faithfulness lapse.
static STRAIN_DESIGNATION: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r#"(?i)[ \t\n\x0B\f\r]+(?:str|strain)\b[ \t\n\x0B\f\r]*\.?(?:[ \t\n\x0B\f\r]+(?:str|strain)\b[ \t\n\x0B\f\r]*\.?)*[ \t\n\x0B\f\r]*(['"])(.+?)\1[ \t\n\x0B\f\r]*$"#,
    )
    .unwrap()
});

/// Java `StripAndStash.stripStrainDesignation` (StripAndStash.java:628-647). A quoted
/// strain designation after a "str"/"strain" marker ("Aphanizomenon flos-aquae
/// str .'Aph K2'") is kept intact as `ctx.name.phrase` (type=INFORMAL) rather than let leak
/// into the authorship parser or get reinterpreted as a cultivar epithet. The remaining
/// "Genus species str." is left for NameTokens, which resolves the
/// trailing "str" marker to `Rank::Strain` — spot-checked against the Java CLI oracle:
/// `rank=STRAIN, phrase="Aph K2", type=INFORMAL`. Only fires when a plausible name (a
/// capitalised genus) precedes the marker, never on junk.
fn strip_strain_designation(ctx: &mut ParseContext, s: String) -> String {
    if let Ok(Some(caps)) = STRAIN_DESIGNATION.captures(s.as_str()) {
        let whole = caps.get(0).unwrap();
        let prefix = java_trim(&s[..whole.start()]).to_string();
        if !prefix.is_empty() && prefix.chars().next().is_some_and(|c| c.is_uppercase()) {
            ctx.name.type_ = NameType::Informal;
            if INFRASPECIFIC_NAME.is_match(&prefix) {
                ctx.name.phrase = Some(format!("str. {}", java_trim(&caps[2])));
                return prefix;
            }
            ctx.name.phrase = Some(java_trim(&caps[2]).to_string());
            return format!("{prefix} str.");
        }
    }
    // the same with no quotes
    if let Some(caps) = NAMED_STRAIN.captures(&s) {
        let (name, strain) = (&caps[1], &caps[3]);
        if name.ends_with(" str")
            || name.ends_with(" strain")
            || is_indet_species_marker(second_word(name))
            // no species of its own: "Wolbachia endosymbiont strain TRS of Brugia malayi"
            || ORGANISM_LABEL_TAIL.is_match(name)
        {
            return s;
        }
        ctx.name.type_ = NameType::Informal;
        if INFRASPECIFIC_NAME.is_match(name) {
            ctx.name.phrase = Some(caps[2].to_string());
            return name.to_string();
        }
        ctx.name.phrase = Some(strain.to_string());
        return format!("{name} str.");
    }
    s
}

/// A bi- or trinomial with no author (group 1) and its strain (group 2), named (group 3): `Bacillus
/// anthracis str. Ames`, `Escherichia coli strain Nissle 1917`, `Escherichia coli str. K-12 substr.
/// MG1655`, `Pseudomonas syringae pv. tomato str. DC3000`. All that follows the word is the strain, no
/// author: a strain is no taxon and has none (ICNP Principle 2).
static NAMED_STRAIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        &r#"^((?:Candidatus\s+|Ca\.\s+)?\p{Lu}\p{Ll}+\s+\p{Ll}[\p{Ll}\-]+(?:<INFRA>|\s+\p{Ll}{3,}))\s+((?:str|strain)\.?\s+([^\s'".](?:.*\S)?))\s*$"#
            .replace("<INFRA>", INFRASPECIFIC_HEAD),
    )
    .unwrap()
});

/// A name (group 1) and the physiological race of a plant pathogen (group 2), as its host cultivars
/// tell it: `Puccinia graminis f. sp. tritici race 5`, `Fusarium oxysporum f. sp. cubense tropical
/// race 4`, `Xanthomonas campestris pv. vesicatoria race T3`, `Bremia lactucae (race 5)`, or a stem
/// rust's five letters, `race TTKSK`. Never an epithet, which is in lower case (`Zygorhynchus
/// vuilleminii race agamus`).
static PHYSIOLOGICAL_RACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+\s+\p{Ll}[\p{Ll}\-]+(?:\s.*?\S)??)\s+(?:\((RACE)\)|(RACE))$"
            .replace(
                "RACE",
                r"(?:(?:(?:sub)?tropical|physiologic(?:al)?)\s+)?race\s+(?:[A-Z]{0,4}\d[A-Za-z\d.,/\-]*|[A-Z]{1,6})(?:\s+\([A-Z][A-Za-z\d]*\))?",
            )
            .as_str(),
    )
    .unwrap()
});

/// Keeps a race as the phrase of the name it belongs to: like a strain it is no taxon the Code
/// ranks. Its number was lost and the word "race" left unparsed, or taken for an epithet.
fn stash_physiological_race(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = PHYSIOLOGICAL_RACE.captures(&s) else {
        return s;
    };
    if ctx.name.phrase.is_some() || is_indet_species_marker(second_word(&caps[1])) {
        return s;
    }
    let race = caps.get(2).or(caps.get(3)).unwrap().as_str();
    ctx.name.phrase = Some(collapse_whitespace(race));
    ctx.name.type_ = NameType::Informal;
    caps[1].trim_end_matches(',').to_string()
}

/// A name with an infraspecific epithet and no author. Its strain is written in the phrase with the
/// marker, as after a serovar, and the rank stays the name's: the rank STRAIN would take the place
/// of the epithet.
static INFRASPECIFIC_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:Candidatus\s+|Ca\.\s+)?\p{Lu}\p{Ll}+\s+\p{Ll}[\p{Ll}\-]+\s+(?:(?:subsp|ssp|var|pv|bv|biovar|f\.?\s*sp|f|forma)\.?\s+)?\p{Ll}{3,}$",
    )
    .unwrap()
});

// ---- Step 9: stashTrailingStrainCode ----

/// Java TRAILING_STRAIN_CODE (StripAndStash.java:165-169),
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode.
///
/// 5.0.0 divergence: `:` joins `_` and `-` in the code's character class, so a colon-separated
/// identifier is recognised as the strain code it is. `Bacteroides caccae CAG21` already stashed
/// `CAG21` as the phrase, but the far commoner written form `Bacteroides caccae CAG:21` (a
/// co-abundance-gene-group MAG bin) fell through to `strip_published_page` 36 steps later, which
/// split it into the bogus author "CAG" AND the bogus page 21. The pattern is anchored
/// `^Genus species CODE$` and the code must start uppercase and contain a digit, so widening it
/// cannot reach a sanctioning author (`Agaricus campestris L. : Fr.` has dots and spaces the class
/// does not admit).
///
/// Divergence (gbif/name-parser-rust#16): a THIRD alternative admits a code that leads
/// with a digit — `Prunus domestica 6`, `Escherichia coli 18-41`, `Bacteroidetes bacterium 20/6`.
/// Java's two alternatives both require a leading letter, so a digit-leading code fell through
/// this step into the authorship parser, which disposed of it in three silent ways: a 1-2 digit
/// number hit `AuthorshipParser.parseAuthors`' final "unknown token" skip, a 3-4 digit one became
/// a bogus authorship YEAR, and `5a` split into a dropped `5` plus a fabricated author `a`. In
/// every case `state` stayed COMPLETE and `type` SCIENTIFIC with an empty `unparsed`, so the
/// truncated result was byte-identical to a DIFFERENT real taxon and collapsed onto it in any
/// names index — which is how ChecklistBank's ArchisBotany import ended up with a usage parented
/// under its own grandchild (CatalogueOfLife/checklistbank#1725). Routing these through the same
/// phrase/INFORMAL path the uppercase codes already take keeps the code visible in the canonical
/// rendering, so the collision cannot form. The code itself may not end on punctuation, but a
/// single full stop closing the whole string is tolerated (`Prunus domestica 6.`) and left OUT of
/// the captured phrase — it is sentence punctuation, not part of the code, and without the `\.?`
/// that one character was enough to put the name back on the silent-truncation path. The guards
/// below exempt a bare year and a numeral-prefixed epithet. Rust-only too: a qualifier may stand
/// before the epithet ("Gemmula cf. cosmoi NP-2008", "Acalymma nr. blomorum JJG229") and a hyphen
/// before the code's digits, where the code became an author. And a Candidatus name takes a code
/// as any other (`Candidatus Caldatribacterium saccharofermentans OP9-77CS`), as does a code of
/// capitals joined by an underscore (`PW_SP`), which no author has (#84). A slash may stand in the
/// code and a genus in square brackets before it: `Agrobacterium pusense L2/2/1`, `[Eubacterium]
/// rectale M104/1` (#213). Full stops and underscores may stand inside a code too, `Anabaena bergii
/// PMC215.03`, `Escherichia coli STEC_H.I.8`, `Botrylloides cf. lenis SMRC_3.1`, and a word labelling
/// it before it, `Acaulospora colossica spore IB.15` (see [`CODE_LABEL`]): split at the full stop,
/// the code became an author and its last digits were left over.
static TRAILING_STRAIN_CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        &r"^((?:Candidatus\s+)?\[?[\p{Lu}][\p{Ll}]+\]?\s+(?:(?:cf|aff|nr|near)\.?\s+)?[\p{Ll}]+<INFRA>)\s+((?:<LABEL>\s+)?(?:[dr]?RNA[a-zA-Z0-9_\-]*|[\p{Lu}][\p{L}\d:/_.\-]*\d(?:[\p{L}\d_\-:/.]*[\p{L}\d_\-:/])?|[\p{Lu}][\p{Lu}\d]*_[\p{Lu}\d_]*[\p{Lu}\d]|\d(?:[\p{L}\d_:/.\-]*[\p{L}\d])?)(?:\s+substr\.?\s+\S+)?)\.?\s*$"
            .replace("<INFRA>", INFRASPECIFIC_HEAD)
            .replace("<LABEL>", CODE_LABEL),
    )
    .unwrap()
});

/// Words that label a code after a species, kept with it in the phrase: `spore IB.15`, `type A14`,
/// `clone CK051`, `isolate Kol-2`, `ectomycorrhiza V24`. Read as is, the word became an
/// infraspecific epithet and the code its author.
const CODE_LABEL: &str =
    "(?:spore|type|clone|isolate|ectomycorrhiza|morphotype|ecotype|phylotype|genotype|serogroup)";

/// An abbreviated author glued to a year by a full stop, `Mill.1768`: no code, see
/// [`TRAILING_STRAIN_CODE`].
static AUTHOR_DOT_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}[\p{L}.]*\.(?-u:\s?)(?:1[5-9]|20)\d\d$").unwrap());

/// A code glued to the epithet by a full stop, `Halimeda cuneata.Africa.1`: a code after it.
static GLUED_EPITHET_CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)\p{Ll}{3,})\.(\p{Lu}[\p{L}\d._\-]*\d)$").unwrap()
});

/// An infraspecific name a trailing code may follow too, in the head of [`TRAILING_STRAIN_CODE`],
/// [`TRAILING_CULTURE_ACCESSION`], [`TRAILING_ACCESSION`] and [`TRAILING_VOUCHER`]:
/// `Pseudomonas syringae pv. actinidiae ICMP 18807`, `Escherichia coli subsp. coli ATCC 1234`
/// (#174), where the code became an author. Not a serovar, whose own step keeps what follows it
/// (`strip_serovar_serotype`), nor a strain, which is the designation itself.
const INFRASPECIFIC_HEAD: &str =
    r"(?:\s+(?:subsp|ssp|var|pv|bv|biovar|f\.?\s*sp|f|forma)\.?\s+\p{Ll}[\p{Ll}\-]+)?";

/// Replaces Java DIGITS_ONLY (StripAndStash.java:357) as the guard on
/// [`stash_trailing_strain_code`]. Java's `\d+` was provably unreachable there (both of its code
/// alternatives start with a letter, so `code` could never be digits-only) and was ported verbatim
/// anyway as a dead guard; the digit-leading alternative added for #16 makes it reachable, and
/// digits-only is now exactly the shape we DO want to stash (`Acinetobacter baumannii 1237893`).
/// What survives is that guard's stated intent — "never consume a single trailing year" — narrowed
/// to the only shape that can actually BE one: a bare 4-digit `1xxx`/`2xxx`, matching the
/// year test `AuthorshipSplit.hasYearToken` already uses. So `Prunus domestica 1888` keeps
/// `combinationAuthorship.year=1888` exactly as before, while `Actinomycetota bacterium 4327`
/// (not year-shaped) becomes the strain phrase it is.
static TRAILING_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?-u:[12]\d{3})$").unwrap());

/// A taxon, a generic organism label and whatever follows it ("Acidimicrobiales bacterium JGI
/// 01_E13", "Wolbachia endosymbiont of Leptogenys gracilis", "Candidatus Abawacabacteria
/// bacterium"). Group 1 = the taxon, group 2 = the label, group 3 = the tail. Not `archaea`: after
/// a genus that is the Latin epithet "ancient" (`Rinodina archaea`, `Russula archaea R. Heim`), and
/// ChecklistBank has it as a label only in `Asgard archaea`.
static ORGANISM_LABEL_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^((?:Candidatus\s+)?\p{Lu}\p{Ll}+)\s+(\p{Ll}*(?:bacteri(?:um|a)|archae(?:on|ote)|symbionts?))(?:\s+(.+?))?\s*$",
    )
    .unwrap()
});

/// An [`ORGANISM_LABEL_TAIL`] is a provisional name of an unnamed species of the taxon, INFORMAL
/// like `Burkholderia sp. (Gigaspora margarita endosymbiont)`: the label opens the phrase and the
/// tail — a strain code, a host, several words — runs on in it. Java read the tail as authors
/// ("JGI E13", "of Leptogenys gracilis") and the bare label as a species; keeping the label as the
/// epithet made a pseudo-species "Wolbachia endosymbiont" of every Wolbachia endosymbiont of every
/// host.
fn stash_organism_label_tail(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = ORGANISM_LABEL_TAIL.captures(&s) else {
        return s;
    };
    let phrase = match caps.get(3) {
        // an author or an infraspecific name behind it makes the label a real epithet: the diatom
        // "Navicula bacterium Frenguelli", "Allochromatium phaeobacterium Srinivas et al., 2009"
        Some(tail) if LABEL_TAIL_NAME.is_match(tail.as_str()) => return s,
        Some(tail) => format!("{} {}", &caps[2], tail.as_str()),
        // alone, a symbiont, or a bacterium of a Candidatus or higher taxon ("Candidatus
        // Abawacabacteria bacterium", "Acidimicrobiales bacterium"); "Navicula bacterium" is a
        // species
        None if s.ends_with("symbiont")
            || s.ends_with("symbionts")
            || LABEL_HIGHER_ANCHOR.is_match(&s) =>
        {
            caps[2].to_string()
        }
        None => return s,
    };
    ctx.name.type_ = NameType::Informal;
    ctx.name.rank = Rank::Species;
    ctx.name.phrase = Some(phrase);
    caps[1].to_string()
}

/// What makes an organism label a real epithet when it follows: an authorship — a capitalised
/// surname, perhaps with initials, a team, `et al.` and a year, perhaps after a basionym's
/// bracket ("R. Heim 1938", "Riedel and Sanfilippo, 1970", "(Ach.) Arnold") — or an infraspecific
/// epithet, after a rank marker or before an author ("f. cinerascens", "hitomiae Houart & Moe,
/// 2011"). A strain code carries a digit or an underscore, a host follows `of`.
static LABEL_TAIL_NAME: LazyLock<Regex> = LazyLock::new(|| {
    const AUTHOR: &str = r"(?:\p{Lu}\.\s?)*\p{Lu}\p{Ll}[\p{L}'.\-]*(?:(?:,? | & | et | and )(?:\p{Lu}\.\s?)*\p{Lu}[\p{L}'.\-]+)*(?: et al\.?)?(?:,? (?:1[5-9]\d\d|20[0-2]\d))?";
    Regex::new(&format!(
        r"^(?:\(?{AUTHOR}\)?|\({AUTHOR}\) {AUTHOR}|(?:f|fo|forma|var|subvar|subsp|ssp|subf|ab|morph)\.?\s+\p{{Ll}}.*|\p{{Ll}}{{3,}}(?:\s+\(?{AUTHOR}\)?|\s+\({AUTHOR}\) {AUTHOR}))$"
    ))
    .unwrap()
});

/// A Candidatus name or a taxon above the genus, by its ending, before an organism label.
static LABEL_HIGHER_ANCHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Candidatus\s+\p{Lu}\p{Ll}+|\p{Lu}\p{Ll}*(?:ales|aceae|ota|etes|ia|ae|mycetes|phyta))\s").unwrap()
});

/// Java `StripAndStash.stashTrailingStrainCode` (StripAndStash.java:750-768). A trailing
/// strain-code suffix on a binomial ("Candida albicans RNA_CTR0-3", "Armillaria ostoyae
/// RNA1", and since #16 "Prunus domestica 6" / "Escherichia coli 18-41") becomes
/// `ctx.name.phrase` (type=INFORMAL), reducing the working string to "Genus species" —
/// spot-checked against the Java CLI oracle. See [`TRAILING_YEAR`] for what became of
/// Java's `DIGITS_ONLY` guard.
fn stash_trailing_strain_code(ctx: &mut ParseContext, s: String) -> String {
    let unglued = GLUED_EPITHET_CODE.replace(&s, "$1 $2");
    if let Some(caps) = TRAILING_STRAIN_CODE.captures(&unglued) {
        let head = caps.get(1).unwrap().as_str();
        let code = caps.get(2).unwrap().as_str();
        if !TRAILING_YEAR.is_match(code)
            && !AUTHOR_DOT_YEAR.is_match(code)
            && !token::is_numeral_epithet(code)
            && !is_indet_species_marker(second_word(head))
        {
            ctx.name.phrase = Some(code.to_string());
            ctx.name.type_ = NameType::Informal;
            return head.to_string();
        }
    }
    s
}

/// The second whitespace-separated word of a `TRAILING_STRAIN_CODE` head — i.e. the token
/// sitting in the species-epithet slot of the matched "Genus species CODE".
fn second_word(head: &str) -> &str {
    head.split_whitespace().nth(1).unwrap_or("")
}

/// True when the species-epithet slot is really the INDETERMINATE SPECIES MARKER — the bare
/// undotted `sp`/`spec`/`species` that `NameTokens` recognises (`name_tokens.rs:384-386`).
/// "Allium species 1" is an indeterminate Allium numbered 1, not a strain "1" of a species
/// called "species", and NameTokens already builds exactly the right thing for it —
/// `rank=SPECIES`, `phrase="species 1"`, marker kept verbatim (`name_tokens.rs:442`).
/// Without this guard the widened code alternative reaches it first and strips the "1" on
/// its own, dropping the marker and rendering "Allium 1" — caught by the `manuscript_names`
/// golden test. The guard covers all three code alternatives, which also repairs the same
/// latent truncation on the uppercase path ("Allium species AB1" likewise lost its marker,
/// and 55 CLB names of that shape gain theirs back).
///
/// Deliberately NOT extended to the other rank markers (`RankMarkers`' infraspecific /
/// infrageneric maps). `strain`/`str`/`st` sit in the infraspecific map, but nothing
/// downstream handles the bare undotted "Genus strain CODE" — guarding it merely put the
/// code back on the silent-truncation path this change exists to close ("Trachelomonas
/// strain T101" regressed to `SCIENTIFIC specificEpithet="strain"` with T101 gone, found in
/// the CLB corpus diff). Only the markers NameTokens can actually finish belong here.
fn is_indet_species_marker(w: &str) -> bool {
    w.eq_ignore_ascii_case("sp")
        || w.eq_ignore_ascii_case("spp")
        || w.eq_ignore_ascii_case("spec")
        || w.eq_ignore_ascii_case("species")
        || w == "nsp"
}

/// gbif/name-parser-rust#16 (no Java counterpart): an INDETERMINATE INFRAGENERIC OR
/// INFRASPECIFIC name, numbered — `Allium sect 1`, `Allium sect. 1`, `Trachelomonas strain T101`.
/// A rank marker sitting in the epithet slot of "Genus <word> CODE" is not an epithet, so the whole
/// `<marker> CODE` tail is the designation: it becomes the verbatim `phrase` (type INFORMAL) and
/// the working string reduces to the bare genus, so anchor + " " + phrase round-trips the input.
///
/// Every one of these was losing something. `Allium sect 1` dropped the marker and rendered
/// "Allium 1"; the commoner DOTTED spellings `Allium sect. 1` and `Allium subg. 3` dropped the
/// whole tail and came back as a plain SCIENTIFIC "Allium" — the same silent truncation as #16's
/// headline case, just one token longer. `Trachelomonas strain T101` did keep its code, but only
/// by reading "strain" as the species epithet.
///
/// The genus-only reduction is what distinguishes this from [`stash_trailing_strain_code`], which
/// keeps a two-word `Genus species` head; the marker must leave the working string, or NameTokens
/// reads it as an epithet. `sp`/`spec`/`species`/`indet` are excluded — NameTokens owns those
/// (see [`is_indet_species_marker`]) and produces a better-ranked result for them.
///
/// Neither the [`TRAILING_YEAR`] nor the [`TRAILING_NUMERAL_EPITHET`] guard applies here: both
/// exist to protect readings that need an authorship or an epithet slot, and a rank marker in that
/// slot rules out both — there is no author for `Allium sect 1888` to have a publication year, and
/// no epithet position left for a numeral-prefixed word to occupy.
static TRAILING_RANK_MARKER_CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([\p{Lu}][\p{Ll}]+)\s+([\p{Ll}]+)\.?\s+([dr]?RNA[a-zA-Z0-9_\-]*|[\p{Lu}][\p{L}\d:]*\d[\p{L}\d_\-:]*|\d(?:[\p{L}\d_:/.\-]*[\p{L}\d])?)\.?\s*$",
    )
    .unwrap()
});

/// See [`TRAILING_RANK_MARKER_CODE`].
fn stash_trailing_rank_marker_code(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = TRAILING_RANK_MARKER_CODE.captures(&s) else {
        return s;
    };
    let marker = caps.get(2).unwrap();
    if is_indet_species_marker(marker.as_str())
        || !is_rank_marker_word(marker.as_str())
        || super::rank_markers::needs_species_epithet(marker.as_str())
    {
        return s;
    }
    // The phrase is the verbatim source text from the marker to the end of the code, so the
    // original spelling and spacing survive ("sect. 1", "strain T101") and the input round-trips.
    let code_end = caps.get(3).unwrap().end();
    ctx.name.phrase = Some(s[marker.start()..code_end].to_string());
    ctx.name.type_ = NameType::Informal;
    // Only an INFRASPECIFIC marker's rank is applied. An infrageneric one must NOT be: at an
    // infrageneric rank Assemble reads the single remaining name word as the infrageneric
    // EPITHET, so "Allium sect 1" came back as `infragenericEpithet="Allium"` with no genus at
    // all, and rendered "sect. Allium sect 1". Allium is the GENUS here — the section is the
    // unnamed thing, and no field can hold an unnamed one. The marker stays verbatim in the
    // phrase either way, so leaving the rank alone costs nothing and keeps the name parts honest.
    if let Some(rank) = super::rank_markers::match_infraspecific(marker.as_str()) {
        ctx.name.rank = rank;
    }
    caps.get(1).unwrap().as_str().to_string()
}

/// `Uninomial [Word]` — one capitalised word in square brackets after a uninomial, nothing else:
/// WoRMS' `Acanthoecidae [Nudiform]`, `Leptocephalus [Moringuidae]`. Read as an authorship, the word
/// became the author; it is an annotation (a morphotype, the family of a larval form), so it moves to
/// the phrase and the name turns INFORMAL. Square brackets only — `(Müller)` stays a basionym author
/// — and without a year: an anonymous-work author is bracketed too, but cited with its year
/// (`[Hübner], 1806`, ICZN Recommendation 51D).
static BRACKETED_ANNOTATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([\p{Lu}][\p{Ll}]+)(?-u:\s+)(\[[\p{Lu}][\p{L}\-]+\])(?-u:\s*)$").unwrap()
});

/// See [`BRACKETED_ANNOTATION`].
fn stash_bracketed_annotation(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = BRACKETED_ANNOTATION.captures(&s) else {
        return s;
    };
    ctx.name.phrase = Some(caps[2].to_string());
    ctx.name.type_ = NameType::Informal;
    caps[1].to_string()
}

/// A uninomial and the rest of a numbered label of an unnamed group: `Spirochaeta 2`, `Phakellia
/// 508 (Qld Mus.)`, `Barea Subgroup 4`, `Acinetobacter genomosp. 3`, `Nostoc SAG 60.79`,
/// `Acidobacteriaceae (Subgroup 1)`. Group 1 is the uninomial, group 2 where the label begins.
static NUMBERED_UNINOMIAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^((?:Candidatus(?-u:\s+))?\p{Lu}\p{Ll}+)(?-u:\s+)(\S)").unwrap());

/// A capitalised word holding a digit, all that follows a uninomial: an interim code, no author,
/// `Actia Janzen05`, `Eois BioLep24`, `Priscula Dup9`, `Priscula Ven02/80-085` (#213). Or one in lower
/// case after capitals, `Pheidole SS yel01`.
static UNINOMIAL_CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\p{Lu}{2,4}(?-u:\s+)\p{Ll}+\d+|\p{Lu}\p{L}*\d[\p{L}\d_:/.\-]*)$").unwrap()
});

/// A number or a code that leads with a digit, as [`TRAILING_STRAIN_CODE`]'s third alternative.
const LABEL_CODE: &str = r"\d(?:[\p{L}\d_:/.\-]*[\p{L}\d])?";

/// A word that names the kind of group a number designates, or a collection's acronym. Not the
/// lowercase `sp.`, `spp.` or `species`: NameTokens owns those and gives them their rank. Not
/// `clade`: Preflight leaves every clade label OTHER.
const GROUP_WORD: &str = r"(?:(?i:sub-?group|group|cluster|lineage|section|taxon|phenon|phylotype|morphotype|ribotype|genotype|serotype|type|morphospecies|genomospecies|genospecies|genomosp\.?|genosp\.?|gen\.)|Sp\.?|Spp\.?|\p{Lu}{2,}[\p{Lu}\d]*)";

/// The label of a [`NUMBERED_UNINOMIAL`]: a code alone, or after a [`GROUP_WORD`], perhaps followed
/// by a capitalised word or a bracket (a voucher, an author). Group 1 is the group word, group 2
/// the code. A lowercase word after the number is an epithet (`Callidium 2 fasciatum`, `Cerambyx
/// 4 subsp. punctatus`).
static NUMBERED_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(?:({GROUP_WORD})(?-u:\s+))?({LABEL_CODE})(?:(?-u:\s+)[\p{{Lu}}(\[].*)?$"
    ))
    .unwrap()
});

/// A bracketed [`NUMBERED_LABEL`], or a collector and number as [`TRAILING_VOUCHER`] has them after
/// a binomial: `(Subgroup 1)`, `Pig 1`, `Dial 01`. Group 1 is the word, group 2 the number.
static NUMBERED_LABEL_ALONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^\(({GROUP_WORD})(?-u:\s+)({LABEL_CODE})\)$|^((?:\p{{Lu}}\.(?-u:\s?))*\p{{Lu}}[\p{{L}}'\-]+)(?-u:\s+)((?-u:\d{{1,5}})[a-z]?)$"
    ))
    .unwrap()
});

/// A group word that stands for a species: its label is a species of the uninomial's genus.
static SPECIES_GROUP_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?i:morphospecies|genomospecies|genospecies|genomosp\.?|genosp\.?)|Sp\.?|Spp\.?)$",
    )
    .unwrap()
});

/// gbif/name-parser-rust#108: a [`NUMBERED_UNINOMIAL`] is an informal name, the uninomial its
/// anchor and the label its phrase, as `Abies alba 3` and `Bartonella group` already are. The
/// number was dropped (`Spirochaeta 2` → `Spirochaeta`), or it went into the authorship with the
/// word before it (`Barea Subgroup 4` → author `Subgroup`): a complete scientific name that
/// duplicates the real genus. Whatever follows the number joins the phrase, as on a provisional
/// species (`Cantuaria sp. Forster, 1968`), so the embedded and the separate authorship agree. A
/// number that is a plausible year stays the year of an authorship (`Azotobacter 1901`), and a
/// numeral epithet stays an epithet (`Leptura 4pustulata`, `Cerambyx 4-Maculatus`).
fn stash_numbered_uninomial(ctx: &mut ParseContext, s: String) -> String {
    // every label below has a digit, which few names do, while nearly all have the shape
    if !s.contains(char::is_numeric) {
        return s;
    }
    let Some(caps) = NUMBERED_UNINOMIAL.captures(&s) else {
        return s;
    };
    let label = s[caps.get(2).unwrap().start()..].trim_ascii_end();
    if label.contains('\n') {
        return s;
    }
    if UNINOMIAL_CODE.is_match(label) {
        ctx.name.phrase = Some(label.to_string());
        ctx.name.type_ = NameType::Informal;
        return caps[1].to_string();
    }
    let (word, code) = if let Some(l) = NUMBERED_LABEL.captures(label) {
        (l.get(1), l.get(2).unwrap())
    } else if let Some(l) = NUMBERED_LABEL_ALONE.captures(label) {
        (l.get(1).or(l.get(3)), l.get(2).or(l.get(4)).unwrap())
    } else {
        return s;
    };
    let code = code.as_str();
    if !super::assemble::is_unlikely_year(Some(code))
        || token::is_numeral_epithet(code)
        || code.chars().filter(|c| c.is_lowercase()).count() >= 3
    {
        return s;
    }
    if word.is_some_and(|w| SPECIES_GROUP_WORD.is_match(w.as_str())) {
        ctx.name.rank = Rank::Species;
    }
    ctx.name.phrase = Some(label.to_string());
    ctx.name.type_ = NameType::Informal;
    caps[1].to_string()
}

/// Underscore-glued provisional designations from barcoding / survey papers, optionally followed by
/// a bracketed source citation: `Aulocalyx n_sp_NIWA_SO254 [of Dohrmann et al., 2023]`,
/// `Eurythenes sp_DISCOLL_PAP_B`, `Farrea occa n_ssp_NIWA_SO254`. The tokenizer keeps the
/// underscores inside one word, so the designation was read as the epithet and the citation as the
/// authors `of Dohrmann` + `al.`. The designation plus citation become the phrase (INFORMAL), the
/// working string the anchor — a genus, or a `Genus species` head for a subspecies designation.
static UNDERSCORE_DESIGNATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([\p{Lu}][\p{Ll}]+(?:(?-u:\s+)[\p{Ll}]+)?)(?-u:\s+)((?:n_)?(sp|spec|ssp|subsp)_[\p{L}\d_]+(?:(?-u:\s+)\[[^\]]*\])?)(?-u:\s*)$",
    )
    .unwrap()
});
/// A new genus glued onto its family, `Rossellidae_n_gen`, with an optional designation/citation
/// tail (`Rossellidae_n_gen n_sp_NIWA_SO254 [of …]`): the family is the anchor, the rest the phrase.
static GLUED_NEW_GENUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([\p{Lu}][\p{Ll}]+)_(n_gen(?:(?-u:\s+).*)?)$").unwrap());
static NEW_SPECIES_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)(?:n_)?sp(?:ec)?_").unwrap());

/// A genus joined to its epithet by an underscore for the space ("Calopteryx_splendens
/// splendens", "Oxalis_barrelieri ined.?"), which made one genus "Calopteryx_splendens".
static UNDERSCORE_BINOMIAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Lu}\p{Ll}+)_(\p{Ll}{3,})(\s|$)").unwrap());

/// A qualifier in a bracket at the end of the name: `Pleuroflammula ragazziana (cf.)` (#214).
static BRACKETED_QUALIFIER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.*\S)(?-u:\s*)\((cf|aff)\.?\)$").unwrap());
/// A qualifier trailing a name with more than a species epithet: `Canis lupus familiaris cf.`,
/// `Amanita gilbertii Beauseign. cf.`, `Abies alba var. nana cf.` (#214). It was an epithet of a
/// quadrinomial, or part of the author. The groups: the name, its species epithet, the qualifier.
static TRAILING_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?:(?-u:\s+)\(\p{Lu}\p{Ll}+\))?(?-u:\s+)(\p{Ll}[\p{Ll}\-]+)(?-u:\s+)\S.*?)(?-u:\s+)(cf|aff|nr)\.?$").unwrap()
});
/// A qualifier between the species author and an infraspecific epithet: `Protium giganteum Engl.
/// cf. var. giganteum`, `Swartzia flaemingii Raddi cf. flaemingii` (#214). The groups: the name up
/// to the qualifier, its species epithet, the rest, a rank marker, the infraspecific epithet.
static QUALIFIER_AFTER_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(\p{Ll}[\p{Ll}\-]+)(?-u:\s+)[\p{Lu}(].*?)(?-u:\s+)(cf|aff)\.?(?-u:\s+)(((?:var|subsp|ssp|f|fo|forma)\.?(?-u:\s+))?(\p{Ll}[\p{Ll}\-]+).*)$").unwrap()
});
/// `vel aff.` or `vel cf.` behind a name, "this or one close to it": `Garcinia riparia vel aff.`,
/// `Pisonia macrocarpa Miranda vel aff.`, `Dalbergia densa var. australis vel aff.`. The `vel` was
/// read as an epithet or an author. The groups: the name, its species epithet, the qualifier.
static TRAILING_VEL_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(\p{Ll}[\p{Ll}\-]+)(?:(?-u:\s+)\S.*?)?)(?-u:\s+)vel\.?(?-u:\s+)(cf|aff)\.?$").unwrap()
});
/// A second name after a species, its genus written out and its epithet qualified: `Septifer
/// bilocularis Brachidontes cf. variabilis`. No author takes a qualifier. The groups: the species,
/// its epithet, the second name.
static QUALIFIED_SECOND_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(\p{Ll}[\p{Ll}\-]{2,}))(?-u:\s+)(\p{Lu}\p{Ll}{2,}(?-u:\s+)(?:cf|aff|nr)\.?(?-u:\s+)(\p{Ll}[\p{Ll}\-]{2,}))$").unwrap()
});
/// Words in a species epithet's place that take no qualifier behind the name.
const NO_QUALIFIED_EPITHET: &[&str] = &[
    "sp", "spp", "spec", "species", "indet", "cf", "aff", "nr", "near",
];

/// Takes a qualifier out of where it does not belong, for the pipeline to give it to the name's
/// last epithet once that is known, see [`TRAILING_QUALIFIER`] and [`QUALIFIER_AFTER_AUTHOR`]. A
/// lone epithet after the author only with a rank marker or as an autonym: others are mostly second
/// names (`Septifer bilocularis Brachidontes cf. variabilis`), set aside as unparsed, see
/// [`QUALIFIED_SECOND_NAME`]. `vel aff.` is the qualifier as a whole, [`TRAILING_VEL_QUALIFIER`].
fn stash_misplaced_qualifier(ctx: &mut ParseContext, s: String) -> String {
    let s = BRACKETED_QUALIFIER.replace(&s, "$1 $2.").into_owned();
    if let Some(caps) = TRAILING_VEL_QUALIFIER.captures(&s) {
        if !NO_QUALIFIED_EPITHET.contains(&&caps[2]) {
            ctx.pending_qualifier = Some(format!("vel {}.", &caps[3]));
            return caps[1].to_string();
        }
    }
    if let Some(caps) = QUALIFIED_SECOND_NAME.captures(&s) {
        // an autonym after its author is no second name: `Swartzia flaemingii Raddi cf. flaemingii`
        if !NO_QUALIFIED_EPITHET.contains(&&caps[2])
            && !NO_QUALIFIED_EPITHET.contains(&&caps[4])
            && caps[4] != caps[2]
            && super::rank_markers::match_infraspecific(&caps[4]).is_none()
        {
            ctx.set_pending_unparsed(&caps[3]);
            return caps[1].to_string();
        }
    }
    if let Some(caps) = TRAILING_QUALIFIER.captures(&s) {
        let head_end = caps[1]
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_end_matches('.');
        let after_marker = super::rank_markers::match_infraspecific(head_end);
        if !NO_QUALIFIED_EPITHET.contains(&&caps[2]) && head_end != "vel" && after_marker.is_none()
        {
            ctx.pending_qualifier = Some(format!("{}.", &caps[3]));
            return caps[1].to_string();
        }
    }
    if let Some(caps) = QUALIFIER_AFTER_AUTHOR.captures(&s) {
        if !NO_QUALIFIED_EPITHET.contains(&&caps[2])
            && !caps[1].contains('[')
            && (caps.get(5).is_some() || caps[6] == caps[2])
        {
            ctx.pending_qualifier = Some(format!("{}.", &caps[3]));
            // an autonym with no marker is one of no rank we could tell
            let marker = if caps.get(5).is_some() {
                ""
            } else {
                "infrasp. "
            };
            return format!("{} {marker}{}", &caps[1], &caps[4]);
        }
    }
    s
}

/// A rank and an epithet in brackets after an author, and what follows: `Camelina sativa (L.) Crantz
/// (f. annua), f.1`, `Marchantia polymorpha L. var. polymorpha (var. ruderalis)`. A note, mostly of a
/// germplasm collection, on the form or variety the material belongs to; the authors swallowed it.
/// Group 1 the name with its author, group 2 the note.
static BRACKETED_RANK_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)\p{Ll}{3,}(?-u:\s+).*?\p{Lu}.*?\S)(?-u:\s+)(\((?:f|fo|var|subsp|ssp)\.(?-u:\s*)\p{Ll}+\).*)$").unwrap()
});

/// [`BRACKETED_RANK_NOTE`] in a separate authorship: `(L.) Crantz (f. annua), f.1`.
static AUTHORSHIP_BRACKETED_RANK_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*?\p{Lu}.*?\S)(?-u:\s+)(\((?:f|fo|var|subsp|ssp)\.(?-u:\s*)\p{Ll}+\).*)$")
        .unwrap()
});

/// See [`AUTHORSHIP_BRACKETED_RANK_NOTE`].
fn stash_authorship_bracketed_rank_note(ctx: &mut ParseContext, s: String) -> String {
    match AUTHORSHIP_BRACKETED_RANK_NOTE.captures(&s) {
        Some(caps) => set_aside_rank_note(ctx, &caps[1], &caps[2]),
        None => s,
    }
}

/// See [`BRACKETED_RANK_NOTE`]: set aside as unparsed, the name is left PARTIAL.
fn stash_bracketed_rank_note(ctx: &mut ParseContext, s: String) -> String {
    match BRACKETED_RANK_NOTE.captures(&s) {
        Some(caps) => set_aside_rank_note(ctx, &caps[1], &caps[2]),
        None => s,
    }
}

/// A cultivar after a [`BRACKETED_RANK_NOTE`]: `, cv. Annushka`, `, cv.Venera`.
static CULTIVAR_AFTER_RANK_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\([^)]*\))(?-u:\s*),(?-u:\s*)(cv\.(?-u:\s*)\p{Lu}.*)$").unwrap()
});

/// Sets the rank `note` aside as unparsed and returns the `head` before it; a cultivar after the
/// note stays with the name, whose cultivar it is.
fn set_aside_rank_note(ctx: &mut ParseContext, head: &str, note: &str) -> String {
    if let Some(caps) = CULTIVAR_AFTER_RANK_NOTE.captures(note) {
        ctx.set_pending_unparsed(&caps[1]);
        return format!("{head} {}", &caps[2]);
    }
    ctx.set_pending_unparsed(note);
    head.to_string()
}

/// A qualifier trailing a separate authorship: `Vittad. cf.`, `Miranda vel aff.`, as
/// [`TRAILING_QUALIFIER`] and [`TRAILING_VEL_QUALIFIER`] on the name string.
static AUTHORSHIP_TRAILING_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*?\S)(?-u:\s+)\(?(vel\.?(?-u:\s+))?(cf|aff|nr)\.?\)?$").unwrap()
});

/// See [`AUTHORSHIP_TRAILING_QUALIFIER`].
fn stash_authorship_trailing_qualifier(ctx: &mut ParseContext, s: String) -> String {
    match AUTHORSHIP_TRAILING_QUALIFIER.captures(&s) {
        Some(caps) => {
            let vel = if caps.get(2).is_some() { "vel " } else { "" };
            ctx.pending_qualifier = Some(format!("{vel}{}.", &caps[3]));
            caps[1].to_string()
        }
        None => s,
    }
}

/// A year glued to an author, `Tympanuchus cupido (Linnaeus1758)`, `Antennella ritchiei Totton1930`,
/// `(Ellis&Solander1786)`, `T. Marsson1901` (#213): after an epithet, a bracket, a comma, an
/// ampersand or an initial. Not after a uninomial or an indet marker, where it is a trap's number
/// or a code: `Capitonius Malaise1924`, `Hypoderaeum sp. Hubei2014`. Group 1 what stands before the
/// author, 2 the author, 3 the year, 4 what follows.
static GLUED_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"([(\s]\p{Ll}{3,}\s+|[(,&]\s*|\p{Lu}\.\s*)(\p{Lu}\p{Ll}{2,})((?:1[5-9]|20)\d\d)([\s,;)]|$)",
    )
    .unwrap()
});
/// [`GLUED_YEAR`] in a separate authorship, where any word may be an author's.
static GLUED_YEAR_AUTHORSHIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([\s(,&])(\p{Lu}\p{Ll}{2,})((?:1[5-9]|20)\d\d)([\s,;)]|$)").unwrap()
});

/// See [`GLUED_YEAR`].
fn split_glued_year(_ctx: &mut ParseContext, s: String) -> String {
    GLUED_YEAR
        .replace_all(&s, |caps: &crate::rx::Captures| {
            // an isolate's name after an organism label: `Cyanobacteria bacterium Shimoda2014`
            if matches!(
                caps[1].trim_start_matches('(').trim(),
                "bacterium" | "archaeon"
            ) {
                caps[0].to_string()
            } else {
                format!("{}{} {}{}", &caps[1], &caps[2], &caps[3], &caps[4])
            }
        })
        .into_owned()
}

/// See [`GLUED_YEAR_AUTHORSHIP`].
fn split_glued_year_of_authorship(_ctx: &mut ParseContext, s: String) -> String {
    GLUED_YEAR_AUTHORSHIP
        .replace_all(&s, "$1$2 $3$4")
        .into_owned()
}

/// A pipe between two authors, `Panaeolus cyanescens (Berk. | Broome) Sacc.`, `Macrolepiota
/// olivascens Singer | M.M. Moser`, `Jordana| Baquero, 2012` (#219). The two read as one author. Not
/// after the genus (`Rosa| L.`), a lower-case epithet (`Rosa rubiginosa| L. s.l.`) or before a
/// lost letter (`Podpe|3ra`), where the pipe remains a word break.
static PIPE_BETWEEN_AUTHORS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\p{Lu}[\p{L}.\-]*)(?-u:\s*)\|(?-u:\s*)(\p{Lu})").unwrap());

/// See [`PIPE_BETWEEN_AUTHORS`].
fn pipe_to_ampersand(_ctx: &mut ParseContext, s: String) -> String {
    PIPE_BETWEEN_AUTHORS
        .replace_all(&s, |caps: &crate::rx::Captures| {
            if caps.get(0).unwrap().start() == 0 {
                caps[0].to_string()
            } else {
                format!("{} & {}", &caps[1], &caps[2])
            }
        })
        .into_owned()
}

/// A particle glued to the surname after it, `Aphidius tarsalis vanAchterberg 2006`,
/// `(deGeer, 1778)`, `Aguayo & de laTorre 1954` (#218). The whole word was an epithet, or left
/// unparsed. Capitalised as in `LeConte` or `DeVis`, it belongs to the surname.
static GLUED_PARTICLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([\s(,&])(van|von|de|der|den|del|du|di|da|la|le)(\p{Lu}\p{Ll})").unwrap()
});

/// See [`GLUED_PARTICLE`].
fn split_glued_particle(_ctx: &mut ParseContext, s: String) -> String {
    let s = GLUED_PARTICLES.replace_all(&s, "${1}van $2 $3");
    let s = GLUED_D.replace_all(&s, "${1}d'$2");
    GLUED_PARTICLE.replace_all(&s, "$1$2 $3").into_owned()
}

/// Two particles glued to each other and the surname, `vanderHoeven`.
static GLUED_PARTICLES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\s(,&])van(der|den|de)(\p{Lu}\p{Ll})").unwrap());
/// A French `d'` that lost its apostrophe, `dOrbigny, 1850`.
static GLUED_D: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\s(,&])d([AEIOUHÉ]\p{Ll}{2})").unwrap());

/// A note glued to the dot of the abbreviated author before it, `Arenaria ciliata L.s.l.`,
/// `Viola montana L.s.str.`, `Placynthium pulvinatum Øvst.ined`, `Cortinarius suillus Fr.s.s. Lange`
/// (#217). The whole was one author.
static GLUED_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\p{Lu}[\p{L}.\-]*?\.)(s\.(?-u:\s*)(?:l|lat|str|s|ampl)\.?|ined\.?|auct\.?)((?-u:\s)|[,;)]|\p{Lu}|$)")
        .unwrap()
});

/// See [`GLUED_NOTE`].
fn split_glued_note(_ctx: &mut ParseContext, s: String) -> String {
    GLUED_NOTE.replace_all(&s, "$1 $2 $3").into_owned()
}

/// An abbreviated author glued to the species epithet ("Pentapanax angelicifoliusGriseb.",
/// "Caralluma praegracilisOberm."). Only with its abbreviation dot: an undotted capital inside an
/// epithet is mostly a misread letter ("stimuUferum", "trulIaeformis").
static GLUED_ABBREVIATED_AUTHOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Lu}\p{Ll}+\s+\p{Ll}{4,})(\p{Lu}\p{Ll}+\.)(\s|$)").unwrap());

/// Splits an [`UNDERSCORE_BINOMIAL`]; a family's "_gen"/"_genus" placeholder or a "_sp" tag is no
/// epithet and stays.
fn split_underscore_binomial(s: String) -> String {
    match UNDERSCORE_BINOMIAL.captures(&s) {
        Some(caps) if !matches!(&caps[2], "gen" | "genus" | "sp" | "spp" | "ssp" | "subsp") => {
            UNDERSCORE_BINOMIAL.replace(&s, "$1 $2$3").into_owned()
        }
        _ => s,
    }
}

/// See [`UNDERSCORE_DESIGNATION`] and [`GLUED_NEW_GENUS`].
fn stash_underscore_designation(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = GLUED_NEW_GENUS.captures(&s) {
        let tail = java_trim(&caps[2]).to_string();
        ctx.name.rank = if NEW_SPECIES_TAG.is_match(&tail) {
            Rank::Species
        } else {
            Rank::Genus
        };
        ctx.name.phrase = Some(tail);
        ctx.name.type_ = NameType::Informal;
        return caps[1].to_string();
    }
    let Some(caps) = UNDERSCORE_DESIGNATION.captures(&s) else {
        return s;
    };
    ctx.name.rank = if matches!(&caps[3], "sp" | "spec") {
        Rank::Species
    } else {
        Rank::Subspecies
    };
    ctx.name.phrase = Some(caps[2].to_string());
    ctx.name.type_ = NameType::Informal;
    caps[1].to_string()
}

/// A common name in capitals and brackets after a uninomial, `Clitellata (OLIGOCHAETE, LEECH AND
/// BRANCHIOBDELLID)`, `Formicidae (ANTS)`, `Dermestidae (CARPET BEETLES)` (#123): words of capitals,
/// no digit. Group 1 is the bracket.
static SHOUTED_VERNACULAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\(\p{Lu}[\p{Lu} ,&'\-]*\p{Lu}\))$").unwrap());

/// A uninomial and a [`SHOUTED_VERNACULAR`] in the name string. Group 1 is the uninomial, 2 the
/// bracket.
static UNINOMIAL_SHOUTED_VERNACULAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s*)(\(\p{Lu}[\p{Lu} ,&'\-]*\p{Lu}\))(?-u:\s*)$").unwrap()
});

/// The endings of a family-group or higher name, by which a uninomial is above the genus without a
/// rank to say so.
static SUPRAGENERIC_ENDING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:idae|inae|oidea|oideae|aceae|ales|ineae|ptera|poda|phyta|mycetes|phyceae)$")
        .unwrap()
});

/// A [`SHOUTED_VERNACULAR`] is no basionym author (ICZN Art. 51.3 brackets only species-group
/// authors) and no subgenus when the uninomial is above the genus, by its rank or its ending: it is
/// removed with a warning. On a genus a shouted bracket stays, a subgenus (`Tetramorium
/// (XIPHOMYRMEX)`) or an author.
fn is_vernacular_bracket_of(ctx: &ParseContext, uninomial: &str) -> bool {
    match ctx.requested_rank {
        Some(r) if r.not_other_or_unranked() => r.is_suprageneric(),
        _ => SUPRAGENERIC_ENDING.is_match(uninomial),
    }
}

/// See [`UNINOMIAL_SHOUTED_VERNACULAR`].
fn strip_shouted_vernacular(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = UNINOMIAL_SHOUTED_VERNACULAR.captures(&s) else {
        return s;
    };
    if !is_vernacular_bracket_of(ctx, &caps[1]) {
        return s;
    }
    ctx.name
        .add_warning(&format!("{}{}", warnings::REMOVED_PREFIX, &caps[2]));
    caps[1].to_string()
}

/// A separately supplied authorship that is a [`SHOUTED_VERNACULAR`] of a uninomial above the genus
/// (`Clitellata` + `(OLIGOCHAETE, LEECH AND BRANCHIOBDELLID)`): removed with a warning, returns
/// `true`.
pub(crate) fn strip_shouted_vernacular_authorship(
    ctx: &mut ParseContext,
    authorship: &str,
) -> bool {
    let a = java_trim(authorship);
    let Some(uninomial) = ctx.name.uninomial.clone() else {
        return false;
    };
    if !SHOUTED_VERNACULAR.is_match(a) || !is_vernacular_bracket_of(ctx, &uninomial) {
        return false;
    }
    ctx.name
        .add_warning(&format!("{}{a}", warnings::REMOVED_PREFIX));
    true
}

/// A separately supplied authorship that is nothing but a bracketed family-group name
/// (`[Ophichthidae]`, WoRMS' leptocephalus larvae): an annotation, not an author. Unlike in the name
/// string a bare bracketed word is NOT enough here — `[Renier]`, `[Boucek]`, `[Röding]` are common
/// anonymous-work authors in that column — so only the family-group suffixes count.
static BRACKETED_FAMILY_GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[[\p{Lu}][\p{Ll}]+(?:idae|inae|oidea|oideae|aceae)\]$").unwrap()
});

/// Moves a [`BRACKETED_FAMILY_GROUP`] authorship into the name's phrase (INFORMAL) and returns
/// `true`, or leaves `name` alone and returns `false`.
pub(crate) fn stash_bracketed_family_group_authorship(
    authorship: &str,
    name: &mut crate::model::ParsedName,
) -> bool {
    let a = java_trim(authorship);
    if !BRACKETED_FAMILY_GROUP.is_match(a) {
        return false;
    }
    name.phrase = Some(match name.phrase.take() {
        // once: sources repeat it in the name string ("Leptocephalus [Ophichthidae]")
        Some(p) if p.contains(a) => p,
        Some(p) => format!("{p} {a}"),
        None => a.to_string(),
    });
    name.type_ = NameType::Informal;
    true
}

/// A bare undotted infrageneric / infraspecific rank marker (`sect`, `subg`, `var`, `strain`, …).
/// The head's marker slot is matched as `[\p{Ll}]+`, so only these undotted forms reach here.
fn is_rank_marker_word(w: &str) -> bool {
    rank_of_marker(w).is_some()
}

/// Does this word name a rank at all — infrageneric or infraspecific? Only membership matters
/// here; see [`stash_trailing_rank_marker_code`] for why only the infraspecific half of the answer
/// is turned into an actual `rank`.
fn rank_of_marker(w: &str) -> Option<Rank> {
    super::rank_markers::match_infrageneric(w)
        .or_else(|| super::rank_markers::match_infraspecific(w))
}

/// 5.0.0 (no Java counterpart): a curated culture-collection accession TRAILING a binomial
/// ("Aquimarina muelleri DSM 19832", "Bacillus subtilis DSM 10", "Escherichia coli ATCC 11775") is
/// a strain annotation, NOT authorship. Unlike [`TRAILING_STRAIN_CODE`] (whose code group forbids a
/// space, so "DSM 19832" slips through and "DSM" is later swallowed as an author), this matches an
/// `<acronym> <accession>` with the space intact. Group 1 is the binomial, group 2 the whole
/// verbatim accession (acronym included) — stashed on `ctx.name.phrase` (type INFORMAL, binomial
/// core kept so the result stays Parsed), consistent with the other trailing-strain paths and with
/// the standalone `NameType::Identifier` path in `preflight` (shared `culture_collections` list).
static TRAILING_CULTURE_ACCESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^([\p{{Lu}}][\p{{Ll}}]+[ ]+[\p{{Ll}}]+{})[ ]+((?:{}[ ]+)?{}[ :=_\-]*(?:[A-Z]{{1,4}}\-)?[0-9][0-9A-Za-z.:\-]*{})$",
        INFRASPECIFIC_HEAD,
        CODE_LABEL,
        super::culture_collections::acronym_alternation(),
        EQUIVALENT_ACCESSIONS
    ))
    .unwrap()
});

/// The accessions of the same strain in other collections, each after `=`: `DSM 1382 = ATCC
/// 19364`, `DSM 30006 = CIP 81.8`. Read as is, the acronyms became a team of authors.
const EQUIVALENT_ACCESSIONS: &str =
    r"(?:[ ]*=[ ]*[A-Z]{2,}[ :_\-]*(?:[A-Z]{1,4}\-)?[0-9][0-9A-Za-z.:\-]*)*";

/// See [`TRAILING_CULTURE_ACCESSION`].
fn stash_trailing_culture_accession(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = TRAILING_CULTURE_ACCESSION.captures(&s) {
        ctx.name.phrase = Some(caps.get(2).unwrap().as_str().to_string());
        ctx.name.type_ = NameType::Informal;
        return caps.get(1).unwrap().as_str().to_string();
    }
    s
}

/// A specimen, voucher or strain accession after a binomial that is not in the curated list of
/// [`TRAILING_CULTURE_ACCESSION`]: an acronym of capitals and a code with a digit, `RLB 7550`,
/// `IFO 3283`, `SCGC AAA011-E11`, also after a qualifier or on a Candidatus name. Group 1 is the
/// name, group 3 the code.
static TRAILING_ACCESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        &r"^((?:Candidatus\s+)?[\p{Lu}][\p{Ll}]+\s+(?:(?:cf|aff|nr|near)\.?\s+)?[\p{Ll}]+<INFRA>)\s+((?:<LABEL>\s+)?\p{Lu}{2,}[\p{Lu}\d]*\s+([\p{L}\d][\p{L}\d_\-.:/]*)<EQ>)$"
            .replace("<INFRA>", INFRASPECIFIC_HEAD)
            .replace("<LABEL>", CODE_LABEL)
            .replace("<EQ>", EQUIVALENT_ACCESSIONS),
    )
    .unwrap()
});

/// See [`TRAILING_ACCESSION`]. The accession becomes the phrase, as a culture accession does,
/// instead of a title-cased author (`Scgc Aaa011-E11`) and a year `7550` (#84). A code that is a
/// plausible year stays: `SMITH 1900` is an author written in capitals. `Adacnarca species NZOI
/// U602` is left to NameTokens, which keeps the marker in the phrase.
fn stash_trailing_accession(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = TRAILING_ACCESSION.captures(&s) {
        let code = &caps[3];
        if code.contains(|c: char| c.is_ascii_digit())
            && super::assemble::is_unlikely_year(Some(code))
            && !is_indet_species_marker(caps[1].rsplit(char::is_whitespace).next().unwrap_or(""))
            && !is_indet_species_marker(second_word(&caps[1]))
        {
            ctx.name.phrase = Some(caps[2].to_string());
            ctx.name.type_ = NameType::Informal;
            return caps[1].to_string();
        }
    }
    s
}

/// A collector and number after a binomial, perhaps in brackets: `Bezgodov 116`, `(A.R.Chapman
/// 596)`. Group 1 the name, group 2 the voucher, group 3 the number.
static TRAILING_VOUCHER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        &r"^((?:Candidatus\s+)?[\p{Lu}][\p{Ll}]+\s+(?:(?:cf|aff|nr|near)\.?\s+)?[\p{Ll}]+<INFRA>)\s+(\(?(?:\p{Lu}\.\s?)*\p{Lu}[\p{L}'\-]+(?:\s+et\s+al\.)?\s+((?-u:\d{1,5})[a-z]?)\)?)$"
            .replace("<INFRA>", INFRASPECIFIC_HEAD),
    )
    .unwrap()
});

/// A [`TRAILING_VOUCHER`] whose number is no plausible year is the phrase, like an accession: NCBI
/// and the Australian herbaria name specimens so, and the number became the year 116 or 6460
/// (#85).
fn stash_trailing_voucher(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = TRAILING_VOUCHER.captures(&s) {
        if super::assemble::is_unlikely_year(Some(&caps[3])) {
            ctx.name.phrase = Some(caps[2].to_string());
            ctx.name.type_ = NameType::Informal;
            return caps[1].to_string();
        }
    }
    s
}

/// A designation after a species aggregate's `sp.`: `Aegla longirostri complex sp. UFSM ES2`,
/// `Acropora hyacinthus complex sp. A JTL-2012`. Group 1 is the aggregate, group 2 the phrase.
static AGGREGATE_DESIGNATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([\p{Lu}][\p{Ll}]+(?-u:\s+)[\p{Ll}][\p{Ll}\-]+(?-u:\s+)(?i:(?:species(?-u:\s+))?(?:complex|group|agg\.?)))(?-u:\s+)((?i:sp|spp)\.?(?-u:\s+)(.+))$",
    )
    .unwrap()
});

/// A note keyword in an [`AGGREGATE_DESIGNATION`], or the `n.` of `sp. n.`.
static NOTE_IN_DESIGNATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:sensu|auctt?|non|nec|not)\b|^nov?\.?$").unwrap());

/// See [`AGGREGATE_DESIGNATION`]. Everything after the marker designates the provisional species,
/// so the phrase runs to the end, `sp.` included (#84). A tail of one code already came out so;
/// a longer one was read as an author (`E.S.2.Ufsm`) and the marker dropped. An author with a
/// year after the marker stays an authorship, and a taxonomic note is left to the note steps
/// (`complex sp. D sensu Somboon et al. (2020)`).
fn stash_aggregate_designation(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = AGGREGATE_DESIGNATION.captures(&s) {
        if !super::name_tokens::is_author_year(&caps[3]) && !NOTE_IN_DESIGNATION.is_match(&caps[3])
        {
            ctx.name.phrase = Some(caps[2].to_string());
            ctx.name.type_ = NameType::Informal;
            return caps[1].to_string();
        }
    }
    s
}

// ---- Step 10: stripImprintYears ----

/// Java IMPRINT_YEAR_QUOTED (StripAndStash.java:180-181):
/// `\s*[\[\(]\s*"(\d{4}(?:[-–]\d{4})?)"\s*[\]\)]\s*\.?\s*$`, no flags. Has `\s`/`\d`, no
/// `\p{...}`, no unescaped wildcard `.` (only an escaped literal `\.?`) — but it DOES embed
/// a non-ASCII literal (the en dash `\x{2013}`) inside the custom class `[-\x{2013}]`. Java's
/// `UNICODE_CHARACTER_CLASS` flag only governs PREDEFINED shorthand classes (`\d`/`\s`/`\w`/
/// `\b`/POSIX `\p{Alpha}` etc.) — a literal/custom class like `[-\x{2013}]` always matches
/// exactly those code points in Java regardless of the flag, so it must stay OUTSIDE any
/// `(?-u:…)` scoping here too (`regex-syntax` rejects a non-ASCII literal inside a
/// `(?-u:…)` group outright: "Unicode not allowed here" — discovered when this pattern was
/// first run, not anticipated from the flag rule alone). Only the individual `\s`/`\d`
/// atoms are ASCII-scoped; the whole-pattern-wrap this port's rule would otherwise prefer
/// (no `\p{...}`, no unescaped wildcard) does not apply once a non-ASCII custom-class
/// literal is present. Contains a literal `"` -> `r#"…"#` raw string.
static IMPRINT_YEAR_QUOTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?-u:\s*)[\[\(](?-u:\s*)"((?-u:\d{4})(?:[-\x{2013}](?-u:\d{4}))?)"(?-u:\s*)[\]\)](?-u:\s*)\.?(?-u:\s*)$"#).unwrap()
});

/// Java IMPRINT_YEAR_KEYWORD (StripAndStash.java:182-184):
/// `\s*\(\s*(?:imprint|not)\s+(\d{4}(?:[-–]\d{4})?)\s*\)\s*\.?\s*$`,
/// `Pattern.CASE_INSENSITIVE`. Same embedded-non-ASCII-literal situation as
/// `IMPRINT_YEAR_QUOTED` above (the `[-\x{2013}]` en-dash alternative) -> atom-only `\s`/`\d`
/// scoping, `[-\x{2013}]` left outside any `(?-u:…)` group.
static IMPRINT_YEAR_KEYWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\s*)[\[(](?-u:\s*)(?:imprint|not)(?-u:\s+)((?-u:\d{4})(?:[-\x{2013}](?-u:\d{4}))?)(?-u:\s*)[\])](?-u:\s*)\.?(?-u:\s*)$")
        .unwrap()
});

/// An imprint year in quotation marks alone after the year, as ICZN Rec. 22A.2.3 has it too: `Storr,
/// 1970 "1969"`. Group 1 what comes before, group 2 the imprint year. It was a cultivar.
static IMPRINT_YEAR_BARE_QUOTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^(.*(?-u:\b\d{4}\b))(?-u:\s*),?(?-u:\s*)"((?-u:\d{4}))"(?-u:\s*)\.?(?-u:\s*)$"#)
        .unwrap()
});

/// Java IMPRINT_YEAR_ALT (StripAndStash.java:185-186): `\s+&\s+(\d{4})\s*\.?\s*$`, no
/// flags. Has `\s`/`\d`, no `\p{...}`, no unescaped wildcard -> whole-wrap.
static IMPRINT_YEAR_ALT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s+&\s+(\d{4})\s*\.?\s*)$").unwrap());

/// Java `StripAndStash.stripImprintYears` (StripAndStash.java:770-808). By definition the
/// imprint year is a SECONDARY year cited alongside the publication year:
///   `"Storr, 1970 [\"1969\"]"`      -> `pending_imprint_year = "1969"` (quoted, always strips)
///   `"Storr, 1970 (imprint 1969)"`  -> `pending_imprint_year = "1969"` (explicit keyword, always strips)
///   `"Wagener, 1959 & 1961"`        -> `pending_imprint_year = "1961"` (bare "& YYYY", only
///                                      when another 4-digit year appears earlier)
/// All three spot-checked against the Java CLI oracle's `combinationAuthorship.imprintYear`.
/// The three checks run SEQUENTIALLY, each against the (possibly already-shortened) result
/// of the previous one — not all three against the original string.
fn strip_imprint_years(ctx: &mut ParseContext, mut s: String) -> String {
    if let Some(caps) = IMPRINT_YEAR_QUOTED.captures(&s) {
        let whole = caps.get(0).unwrap();
        ctx.set_pending_imprint_year(&caps[1]);
        s = java_trim(&s[..whole.start()]).to_string();
    }
    if let Some(caps) = IMPRINT_YEAR_BARE_QUOTED.captures(&s) {
        ctx.set_pending_imprint_year(&caps[2]);
        s = caps[1].to_string();
    }
    if let Some(caps) = IMPRINT_YEAR_KEYWORD.captures(&s) {
        let whole = caps.get(0).unwrap();
        ctx.set_pending_imprint_year(&caps[1]);
        s = java_trim(&s[..whole.start()]).to_string();
    }
    if let Some(caps) = IMPRINT_YEAR_ALT.captures(&s) {
        let whole = caps.get(0).unwrap();
        if has_earlier_year(&s, whole.start()) {
            ctx.set_pending_imprint_year(&caps[1]);
            s = java_trim(&s[..whole.start()]).to_string();
        }
    }
    s
}

// ---- Step 11: stripNullBetweenEpithets ----

/// An ex-author in square brackets, `Oken, 1817 [ex Cuvier]`, written in round ones like `Oken, 1817
/// (ex Cuvier)`.
static SQUARE_BRACKETED_EX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[(?-u:\s*)(ex\.?(?-u:\s+)\p{Lu}[^\[\]()]*)\]").unwrap());

/// An `ex` citation with a year on both sides: `Vaucher 1803 ex Bornet & Flahault 1888`. Groups 1 and
/// 2 the authors before the `ex` and their year, 3 and 4 those after it.
static EX_WITH_TWO_YEARS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(\p{Lu}[^\d()\[\]]*?)((?-u:\s*),?(?-u:\s*)(?-u:\b(?:1[5-9]|20)\d\d))(?-u:\s*),?(?-u:\s+)ex\.?(?-u:\s+)",
        r"(\p{Lu}[^\d()\[\]]*?)((?-u:\s*),?(?-u:\s*)(?-u:\b(?:1[5-9]|20)\d\d\b))",
    ))
    .unwrap()
});

/// Leaves an `ex` citation one year, that of the authors who published the name; the other became
/// its imprint year. They are the later ones: Bornet and Flahault, 1888, made Vaucher's name of 1803
/// available, whose year is named in a warning. Where the first year is the later one the authors stand the other way round, as
/// bacteriologists cite a revived name, `Palleroni and Holmes 1981 ex Burkholder 1950` (ICNP Rule
/// 33c). Rust-only.
fn settle_ex_citation(ctx: &mut ParseContext, s: String) -> String {
    if !s.contains("ex") {
        return s;
    }
    let s = SQUARE_BRACKETED_EX.replace_all(&s, "($1)").into_owned();
    let Some(caps) = EX_WITH_TWO_YEARS.captures(&s) else {
        return s;
    };
    let whole = caps.get(0).unwrap();
    let year = |g: usize| caps[g].trim_start_matches([',', ' ']).to_string();
    let (first, second) = (year(2), year(4));
    // the genus and epithets before the first author stay where they are
    let author = caps.get(1).unwrap();
    let start = if whole.start() == 0 && s.starts_with(char::is_uppercase) {
        author.start()
            + NAME_BEFORE_AUTHOR
                .find(author.as_str())
                .map_or(0, |m| m.end())
    } else {
        author.start()
    };
    let before = &s[start..author.end()];
    if first > second
        && before.split_whitespace().any(|w| {
            w.starts_with(char::is_lowercase)
                && !matches!(w, "et" | "and" | "al." | "al")
                && !token::is_particle(w)
        })
    {
        // an infraspecific epithet with its species' author
        return s;
    }
    let (kept, dropped) = if first > second {
        (format!("{} ex {before}{}", &caps[3], &caps[2]), second)
    } else {
        (format!("{before} ex {}{}", &caps[3], &caps[4]), first)
    };
    ctx.name
        .add_warning(&format!("{}{dropped}", warnings::REMOVED_PREFIX));
    format!("{}{kept}{}", &s[..start], &s[whole.end()..])
}

/// Genus, subgenus, epithets and rank markers up to the first capital after them.
static NAME_BEFORE_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\p{Lu}[\p{Ll}\-]+(?-u:\s+)(?:\(\p{Lu}[\p{Ll}\-]+\)(?-u:\s+))?(?:\p{Ll}[\p{Ll}\-]*\.?(?-u:\s+))*").unwrap()
});

/// Java NULL_EPITHET_TEST (StripAndStash.java:324-325): `.*[a-z]\s+null\s+[a-z]+.*`, no
/// flags. Has `\s` (x2), no `\p{...}`, unescaped wildcard `.*` bookends -> only `\s`
/// ASCII-scoped. `.matches()` on `.*CORE.*` -> restructured to core-only `is_match`.
static NULL_EPITHET_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[a-z](?-u:\s+)null(?-u:\s+)[a-z]+").unwrap());

/// Java NULL_EPITHET_MID (StripAndStash.java:326-327): `(?<=[a-z])\s+null\s+(?=[a-z])`, no
/// flags (ASCII-only `\s` in Java). Lookbehind AND lookahead (both flanking letters are
/// zero-width, not consumed) -> `fancy_regex`, same adjacency-preserving reasoning as
/// `GREEK_MARKER`/`STAR_MARKER` above (a chain like "a null b null c" needs the shared
/// letter 'b' available to both matches). Same `fancy_regex`-has-no-ASCII-mode constraint
/// as `GREEK_MARKER` -> `\s` spelled out as the literal ASCII whitespace set rather than
/// `(?-u:…)`-scoped.
static NULL_EPITHET_MID: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"(?<=[a-z])[ \t\n\x0B\f\r]+null[ \t\n\x0B\f\r]+(?=[a-z])").unwrap()
});

/// Java `StripAndStash.stripNullBetweenEpithets` (StripAndStash.java:810-821). A bare
/// "null" between two lowercase epithets ("Austrorhynchus pectatus null pectatus") is a
/// data-quality artefact — dropped, flagging doubtful + `NULL_EPITHET` (spot-checked
/// against the Java CLI oracle). A single "null" epithet followed by an author span
/// ("Abies null Hood") is NOT touched here — left for `Assemble::flagBlacklistedEpithets`.
fn strip_null_between_epithets(ctx: &mut ParseContext, s: String) -> String {
    if NULL_EPITHET_TEST.is_match(&s) {
        let s = fancy_replace_all(&NULL_EPITHET_MID, &s, |_| " ".to_string());
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::NULL_EPITHET);
        return s;
    }
    s
}

// ---- Step 12: normaliseHyphens (structural — no Pattern) ----

/// Java `StripAndStash.normaliseHyphens` (StripAndStash.java:823-837). Normalises Unicode
/// hyphen variants (U+2010 HYPHEN, U+2011 NON-BREAKING HYPHEN, U+2012 FIGURE DASH, U+2013 EN
/// DASH, U+2014 EM DASH) to ASCII '-' so downstream tokenisation and canonical output use a
/// consistent character, flagging `HOMOGLYHPS` (spot-checked against the Java CLI oracle:
/// "Aus bus\u{2010}fer Mill." -> `specificEpithet="bus-fer"`, warning "homoglyphs
/// replaced") when anything actually changed.
fn normalise_hyphens(ctx: &mut ParseContext, s: String) -> String {
    let before = s.clone();
    let s = s.replace(
        ['\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}'],
        "-",
    );
    if s != before {
        ctx.name.add_warning(warnings::HOMOGLYHPS);
    }
    // A numeral epithet written with a dot for its hyphen ("Rhynchophorus 13.punctatus Herbst",
    // "Curculio 4.maculatus Villers"), which split into a number and an author.
    let s = DOTTED_NUMERAL_EPITHET.replace_all(&s, "$1$2-$3$4");
    // ...or with a space ("Sphex 2 punctata", "Episyron rufipes 7. maculatus"), which lost the
    // number or the whole epithet
    SPACED_NUMERAL_EPITHET.replace(&s, "$1 $2-$3").into_owned()
}

/// A one- or two-digit number, a dot and a lower-case word: [`normalise_hyphens`].
static DOTTED_NUMERAL_EPITHET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\s)(\d{1,2})\.(\p{Ll}{4,})(\s|$)").unwrap());

/// A one- or two-digit number and a numeral epithet's word, spaced apart, right after the genus
/// (and subgenus) or the species: `Sphex 2 punctata`, `Coccinella 12 guttata`, `Episyron rufipes
/// 7. maculatus`. Only the words such numbers count (spots, bands, teeth, …): a number before any
/// other word is a strain, a virus or a numbered form (`Bovine herpesvirus 5 strain N569`).
/// Rust-only (35 ChecklistBank names): Java dropped the number or the epithet.
static SPACED_NUMERAL_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(\p{Lu}\p{Ll}+(?:(?-u:\s)\(\p{Lu}\p{Ll}+\))?(?:(?-u:\s)\p{Ll}[\p{Ll}-]*)?)",
        r"(?-u:\s)(\d{1,2})\.?(?-u:\s+)",
        r"((?:punctat|maculat|guttat|lineat|notat|fasciat|pustulat|dentat|spinos|striat|signat|",
        r"costat|cinct|vittat|plagiat|sulcat|carinat|tuberculat|radiat|nodos|annulat|ocellat|",
        r"stigmat|cornut|foveolat|marginat|lobat|virgat|mucronat|color)\p{Ll}*)\b",
    ))
    .unwrap()
});

// ---- Step 13: replaceHomoglyphs ----

/// Java `StripAndStash.replaceHomoglyphs` (StripAndStash.java:839-854):
/// ```java
/// if (UnicodeUtils.containsHomoglyphs(s)) {
///   String repl = UnicodeUtils.replaceHomoglyphs(s, false);
///   if (!repl.equals(s)) {
///     ctx.name.addWarning(Warnings.HOMOGLYHPS);
///     s = repl;
///   }
/// }
/// ```
/// Delegates to [`crate::unicode::replace_homoglyphs_in_name`] — Java's `replaceHomoglyphs` (see
/// that module for the table and the words in another script it leaves alone), plus the dotless ı
/// of a genus or epithet — flagging `HOMOGLYHPS` only when the string actually changed.
/// `inclHyphens=false` at this (the table's only) call site: Unicode hyphen variants are
/// already normalised to ASCII by the immediately-preceding `normalise_hyphens` (step 12),
/// per Java's own comment on this method ("Hyphen homoglyphs are intentionally excluded —
/// those are normalised above already"). The `containsHomoglyphs` check is dropped: the
/// replacement returns early on a string without look-alikes anyway.
fn replace_homoglyphs(ctx: &mut ParseContext, s: String) -> String {
    let s = match OCR_ZERO.replace_all(&s, "${1}O${2}${3}") {
        Cow::Owned(repl) => {
            ctx.name.add_warning(warnings::HOMOGLYHPS);
            repl
        }
        Cow::Borrowed(_) => s,
    };
    let repl = crate::unicode::replace_homoglyphs_in_name(&s);
    if repl != s {
        ctx.name.add_warning(warnings::HOMOGLYHPS);
        return repl;
    }
    s
}

/// A zero scanned for the capital O that opens a word of lower-case letters: "Phyllodoce mucosa
/// 0ersted, 1843", "Attelabus 0l.", "Acrobothrium 0lsson 1872". Rust-only: Java dropped the zero
/// and kept "ersted". Codes that carry more digits stay ("Anabaena sp. 0tu39s7", "Shewanella sp.
/// 0m-11").
static OCR_ZERO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[\s(\[,&])0(\p{Ll}+)([\s.,;)\]]|$)").unwrap());

/// A genus with its author glued on by a hyphen, and nothing but the year after it: "Ambrysus-Stål,
/// 1862", "Leptocysta-Stal, 1873", "Vesperides-Coues 1875". Rust-only: Java read one genus
/// "Ambrysus-Stål" with a year and no author. Only on the name string — in an authorship the same
/// shape is a hyphenated surname ("Saint-Hilaire, 1830").
static HYPHEN_GLUED_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)-(\p{Lu}[\p{L}'.]*,?(?-u:\s+)\(?(?-u:\d{4})\)?)$").unwrap()
});

fn split_hyphen_glued_author(_ctx: &mut ParseContext, s: String) -> String {
    let s = HYPHEN_GLUED_AUTHOR.replace(&s, "$1 $2");
    DASH_BEFORE_EPITHET.replace(&s, "$1 $2").into_owned()
}

/// A dash in front of the species epithet: "Abryna -petri Paiva, 1860", "Allotheronia -guttata
/// Ashm." (61 ChecklistBank names). Dropped, as a dash after the epithet ("Abryna petri- Paiva")
/// always was. Rust-only: Java read the epithet as an author ("petri Paiva").
static DASH_BEFORE_EPITHET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)-(\p{Ll})").unwrap());
// ---- Step 14: repairWin1252Artefacts (structural — no Pattern; shared w/ stripAuthorshipMarkers) ----

/// Java `StripAndStash.repairWin1252Artefacts(ParsedName, String)`
/// (StripAndStash.java:856-876). Win-1252 -> UTF-8 transcription artefacts the homoglyph
/// table doesn't cover (e.g. "Plesn¡k" should read as "Plesnik") — maps a small set of
/// high-bit punctuation characters to their Latin look-alikes, flagging `HOMOGLYHPS` when
/// anything changed (spot-checked against the Java CLI oracle: "Aus bus Plesn¡k, 1900" ->
/// `authors=["Plesnik"]`, warning "homoglyphs replaced"). Java's real signature takes
/// `ParsedName` directly (shared with the `stripAuthorshipMarkers` auxiliary-authorship
/// path, ported below as `strip_authorship_markers`) — ported with that same signature here
/// (`_name` suffix) so that call site can reuse it directly, which it does;
/// `repair_win1252_artefacts` below is the uniform `(ctx, s)`-shaped wrapper `run`'s
/// dispatcher needs.
fn repair_win1252_artefacts_name(name: &mut ParsedName, s: String) -> String {
    if s.contains('\u{00A1}')
        || s.contains('\u{00A2}')
        || s.contains('\u{00A3}')
        || s.contains('\u{201A}')
        || s.contains('\u{201E}')
        || s.contains('\u{2030}')
    {
        let before = s.clone();
        let s = s
            .replace('\u{00A1}', "i")
            .replace('\u{00A2}', "c")
            .replace('\u{00A3}', "L")
            .replace('\u{201A}', "e")
            .replace('\u{201E}', "a")
            .replace('\u{2030}', "e");
        if s != before {
            name.add_warning(warnings::HOMOGLYHPS);
        }
        s
    } else {
        s
    }
}

fn repair_win1252_artefacts(ctx: &mut ParseContext, s: String) -> String {
    repair_win1252_artefacts_name(&mut ctx.name, s)
}

/// A letter, a colon and one digit coding its diacritic, as some bryophyte sources write authors
/// (8.6k ChecklistBank authorships): "C. Mu:2ller" (Müller), "A:1ngstro:2m" (Ångström), "The:4riot"
/// (Thériot), "Podpe:3ra" (Podpěra), "Mun:6oz" (Muñoz), "Corbie:9re" (Corbière). Java read the
/// colon as a sanctioning author's. Rust-only.
static COLON_DIACRITIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z]:[123469]").unwrap());

/// Restores the letters [`COLON_DIACRITIC`] codes, flagging `HOMOGLYHPS`. A code followed by
/// another digit ("DOI:10", "names:864424") or one that makes no precomposed letter stays. The
/// first step on either string: coded, a lone author looks like a strain code ("A:1ngstro:2m").
fn repair_colon_diacritics(ctx: &mut ParseContext, s: String) -> String {
    if !COLON_DIACRITIC.is_match(&s) {
        return s;
    }
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for m in COLON_DIACRITIC.find_iter(&s) {
        if s[m.end()..].starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let letter = &m.as_str()[..1];
        let mark = match &m.as_str()[2..] {
            "1" => '\u{030A}',
            "2" => '\u{0308}',
            "3" => '\u{030C}',
            "4" => '\u{0301}',
            "6" => '\u{0303}',
            _ => '\u{0300}',
        };
        let composed: String = format!("{letter}{mark}").nfc().collect();
        if composed.chars().count() == 1 {
            out.push_str(&s[last..m.start()]);
            out.push_str(&composed);
            last = m.end();
        }
    }
    if last == 0 {
        return s;
    }
    out.push_str(&s[last..]);
    ctx.name.add_warning(warnings::HOMOGLYHPS);
    out
}

/// A BOLD BIN (`BOLD:AAF5952`, `BOLD-2016`, canonical `BOLD:2016`) or a UNITE species hypothesis (`SH1957732.10FU`)
/// after a name. On its own it is an IDENTIFIER (see `preflight`). A `BIN` label before the code
/// goes with it, `Bledius BIN BOLD:ACU5439` (#187): it was taken for an author. Brackets around
/// them go too, `Aegialites debilis (BIN BOLD:ADH3884)` (#216), a basionym author `BIN Bold` before.
/// A BIN split by a comma, `Lacanobia nr. subjuncta Bold:Aab, 0925`, is kept as written.
static TRAILING_IDENTIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(.*?[^\s])(?-u:\s+)\(?(?:BIN(?-u:\s+))?(BOLD[:_-][A-Z0-9]+(?:,(?-u:\s*)\d+)?|SH(?-u:\d{6,})\.[0-9A-Z.]+)\)?$").unwrap()
});

/// Sets a trailing BOLD BIN or SH code aside, to be appended to the phrase by Assemble: the
/// designation of a barcode cluster under the taxon it was identified to, `Decapoda sp.
/// BOLD:AAF5952` or `Aus bus BOLD:AAF5952`. Java rejected the whole name as OTHER, named by the
/// code alone, which dropped the taxon (#101); left in place, the code became an author.
fn stash_trailing_identifier(ctx: &mut ParseContext, s: String) -> String {
    match TRAILING_IDENTIFIER.captures(&s) {
        Some(caps) => {
            // Canonical in uppercase, as on its own (#119); a split one as written.
            ctx.trailing_identifier = Some(if caps[2].contains(',') {
                caps[2].to_string()
            } else {
                super::preflight::canonical_identifier(&caps[2])
            });
            caps[1].to_string()
        }
        None => s,
    }
}

/// A particle and a lowercase word after the genus: `Amphoropsis van heurckii`. Group 1 the
/// genus, group 2 the particle, group 3 the word.
static PARTICLE_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)(van|von|de|di|du|da|del|della|des|der|den|la|le)(?-u:\s+)(\p{Ll}[\p{Ll}\-]+)").unwrap()
});

/// An epithet formed from a name with a particle is written as one word, `vanheurckii`; written
/// apart, `Amphoropsis van heurckii`, it was dropped, the species turned into its genus (#91). A
/// particle before a capitalised word is an author's (`Zodarion van Bosmans`), as is a run of
/// particles (`Eutonia van der Wulp`); a rank marker after it is none of an epithet (`Apomecyna
/// van subsp. eyeni`). Left alone, all.
fn join_particle_epithet(s: String) -> String {
    let Some(caps) = PARTICLE_EPITHET.captures(&s) else {
        return s;
    };
    let word = &caps[3];
    let rest = &s[caps.get(0).unwrap().end()..];
    if token::is_particle(word)
        || word == "den"
        || !rest.chars().next().is_none_or(char::is_whitespace)
        || super::rank_markers::match_infraspecific(word).is_some()
        || super::rank_markers::match_infrageneric(word).is_some()
    {
        return s;
    }
    format!("{} {}{word}{rest}", &caps[1], &caps[2])
}

/// An infraspecific marker (group 1 ends with it), a lowercase word, a particle and a lowercase word
/// (groups 2-4), and an author or nothing after them (group 5).
static PARTICLE_PHRASE_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\b(?:var|subvar|subsp|ssp|f|fo|forma)\.?(?-u:\s+))(\p{Ll}{3,})(?-u:\s+)(de|du|des|la|le|di|del|da|della)(?-u:\s+)(\p{Ll}{3,})((?-u:\s+)\p{Lu}.*)?$").unwrap()
});

/// An epithet of words that stand apart is hyphenated (ICN Art. 23.1, 60.11): IPNI's `Anthurium
/// scherzerianum var. ville de gand Hort`, after the town Gand, is `ville-de-gand`; its last two
/// words became the author (#167). Not when the authorship given apart is those two words, an
/// author in lower case: `Knema kunstleri subsp. macrophylla de wilde` + `de wilde`.
fn hyphenate_particle_phrase_epithet(ctx: &ParseContext, s: String) -> String {
    let Some(caps) = PARTICLE_PHRASE_EPITHET.captures(&s) else {
        return s;
    };
    let author = format!("{} {}", &caps[3], &caps[4]);
    let author_apart = ctx
        .authorship_input
        .as_deref()
        .is_some_and(|a| java_trim(a) == author);
    if token::is_particle(&caps[4]) || author_apart {
        return s;
    }
    let rest = caps.get(5).map_or("", |m| m.as_str());
    format!("{}{}-{}-{}{rest}", &caps[1], &caps[2], &caps[3], &caps[4])
}

/// An infrageneric rank marker after the genus and a lowercase epithet after it: `Hygrocybe sect.
/// obtusae`. Group 1 everything before the epithet, group 2 its first letter.
static LOWERCASE_INFRAGENERIC_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(?:(?:sect|subsect|supersect|subgen|subg|subser)\.?|(?:ser|unr)\.)(?-u:\s+))(\p{Ll})([\p{Ll}\-]+)").unwrap()
});

/// An infrageneric epithet is capitalised (ICN Art. 21.2); MycoBank, GRIN and others write some
/// in lower case after their marker, `Hygrocybe sect. obtusae`, and the epithet became a species
/// epithet, the name a species (#89). After an explicit marker in lower case it is capitalised —
/// `Pocockia Ser. ex DC.` is by Seringe, and an undotted `ser` may be an epithet (`Serina ser`) —
/// unless it is a rank marker or `nov.` itself.
fn capitalise_infrageneric_epithet(s: String) -> String {
    let Some(caps) = LOWERCASE_INFRAGENERIC_EPITHET.captures(&s) else {
        return s;
    };
    let first = caps.get(2).unwrap();
    let word = format!("{}{}", &caps[2], &caps[3]);
    if word.starts_with("nov")
        || super::rank_markers::match_infraspecific(&word).is_some()
        || super::rank_markers::match_infrageneric(&word).is_some()
    {
        return s;
    }
    format!(
        "{}{}{}",
        &caps[1],
        first.as_str().to_uppercase(),
        &s[first.end()..]
    )
}

/// A Greek letter numbering an infraspecific taxon after the species epithet, perhaps after a rank
/// marker: `β hydrophilus`, `[beta] salina`, `(epsilon)viridis`, `var. .(gamma)parallela`. Group 1
/// the binomial, group 2 a rank marker, group 3 the first letter of the epithet.
static GREEK_LETTER_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)[\p{Ll}\-]+)((?-u:\s+)(?:var|subvar|subsp|ssp|f|forma)\.)?(?-u:\s*)\.?(?:[\[(](?:alpha|beta|gamma|delta|epsilon|zeta|eta|theta|iota|kappa|lambda|mu|nu|xi|omicron|pi|rho|sigma|tau|upsilon|phi|chi|psi|omega)[\])]\.?|[α-ω](?:\.|(?-u:\s)))(?-u:\s*)(\p{Ll})").unwrap()
});

/// Old works number the varieties of a species with Greek letters, `Agaricus stipatus β
/// hydrophilus`, which Index Nominum Algarum writes `[beta]`; the epithet was dropped and the name
/// became its species (#90). After a rank marker the letter is a mere label and goes; alone it
/// gives no rank, the name is an unranked infraspecific one. A letter glued to the epithet,
/// `var. δmicrophylla`, is left as it was.
fn normalise_greek_letter_marker(s: String) -> String {
    if s.contains('\u{DF}') && ESZETT_EPITHET.is_match(&s) {
        return ESZETT_EPITHET.replace(&s, "${1}β${2}").into_owned();
    }
    let Some(caps) = GREEK_LETTER_MARKER.captures(&s) else {
        return s;
    };
    let epithet = caps.get(3).unwrap().start();
    let marker = caps.get(2).map_or(" infrasp.", |m| m.as_str());
    format!("{}{marker} {}", &caps[1], &s[epithet..])
}

/// A hybrid sign after a lone genus: `Eriochroma ×`, the nothogenus.
static TRAILING_HYBRID_SIGN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s*)×(?:(?-u:\s+)(\p{Lu}.*))?$").unwrap());

/// `n.aff.`, a new species near the epithet that follows: `Hoploseius n.aff.tenuis`.
static NEW_AFF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)n\.(?-u:\s*)(aff|cf)\.(?-u:\s*)").unwrap()
});

/// A dotted lowercase word between an epithet and the next: `margaritaceus va. distincta`. Group 1
/// what comes before the epithet, group 2 the epithet and the space after it, group 3 the word,
/// group 4 the epithet after it, group 5 what follows that: not a dot, which makes it a note's
/// abbreviation (`ss. auct.`).
static DOTTED_WORD_BETWEEN_EPITHETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|(?-u:\s))((?:\p{Ll}[\p{Ll}\-]+|\p{Lu}[\p{L}.\-]*|\S*\))(?-u:\s+))([a-z]{2,})\.(?-u:\s*)(\p{Ll}[\p{Ll}\-]+)([^.\p{L}\-]|$)").unwrap()
});

/// A misspelt infraspecific marker is the marker it is one letter off
/// ([`super::rank_markers::match_misspelt_infraspecific`]): `Aulacodiscus margaritaceus va.
/// distincta` (Index Nominum Algarum), `Unio kungurensis varr. chlebnikowi`, `Campanula balcanica
/// subfo. umbrosa`. The word became the epithet and the epithet an author, or, with the authorship
/// given separately, was lost (#115). Only followed by a dot, and between two epithets or after a
/// species author, `Youngia japonica (L.) DC. subp. japonica` (#215). Rust-only.
fn correct_misspelt_rank_marker(s: String) -> String {
    if !s.contains('.') {
        return s;
    }
    match DOTTED_WORD_BETWEEN_EPITHETS.replace_all(&s, |c: &crate::rx::Captures| {
        // an epithet after it, not a connector or note: "Hieracium recensitum ford. ex Boreau"
        let epithet = &c[4];
        let marker = super::rank_markers::match_misspelt_infraspecific(&c[3]).filter(|_| {
            epithet.chars().count() > 2
                && !matches!(
                    epithet,
                    "non" | "nec" | "not" | "sensu" | "auct" | "auctt" | "auctorum" | "emend"
                )
        });
        match marker {
            Some(marker) => format!("{}{}{marker}. {epithet}{}", &c[1], &c[2], &c[5]),
            None => c[0].to_string(),
        }
    }) {
        Cow::Borrowed(_) => s,
        Cow::Owned(fixed) => fixed,
    }
}

/// Two rare shapes (#105): a hybrid sign after the genus, `Eriochroma ×` (WCVP), is the
/// nothogenus `× Eriochroma`, not a nothospecies; and `n.aff.tenuis` is `aff. tenuis`, the `n.`
/// of a new species having made `n` the epithet.
fn normalise_minor_shapes(s: String) -> String {
    if let Some(caps) = TRAILING_HYBRID_SIGN.captures(&s) {
        // an author after it, "Eriochroma × J.M.H.Shaw", not a second genus of a formula
        match caps.get(2).map(|m| m.as_str()) {
            None => return format!("× {}", &caps[1]),
            Some(author) if author.contains(|c: char| c == '.' || c.is_ascii_digit()) => {
                return format!("× {} {author}", &caps[1]);
            }
            Some(_) => {}
        }
    }
    if s.contains("n.") {
        if let Some(caps) = NEW_AFF.captures(&s) {
            let whole = caps.get(0).unwrap();
            return format!("{} {}. {}", &caps[1], &caps[2], &s[whole.end()..]);
        }
    }
    s
}

/// A superspecies marker between the genus and the epithet: `Eosembia supersp. thoracica`. Or,
/// in lower case, the species group of the epithet (#263): `Rana gr. esculenta`, `Aus grp. bus`,
/// `Lutzomyia groupe davisi`. Not `ex gr.`, the qualifier "out of the group of".
static SUPERSPECIES_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)(?:(?i:supersp|superspecies)\.?|gr\.?|grp\.?|groupe)(?-u:\s+)(\p{Ll})").unwrap()
});

/// The Orthoptera, Embioptera and Plecoptera species files write a superspecies with the marker
/// `supersp.` before its epithet; the marker became the epithet and every superspecies of a
/// genus the same name `Eosembia supersp` (#87). The marker goes and the name is a species
/// aggregate, the rank a superspecies takes in the model.
fn strip_superspecies_marker(ctx: &mut ParseContext, s: String) -> String {
    match SUPERSPECIES_MARKER.captures(&s) {
        Some(caps) => {
            ctx.aggregate = true;
            let epithet = caps.get(2).unwrap().start();
            format!("{} {}", &caps[1], &s[epithet..])
        }
        None => s,
    }
}

/// An aggregate marker in brackets after the species epithet (#263): `Galium aparine (agg.)`,
/// `Rosa canina (Groupe)`, `Latridius minutus (grp) (L.)`. Group 1 the binomial, group 2 the
/// marker, group 3 what follows. `agg.`, `coll.` and `gr.` only in lower case: `(Agg.)` is
/// Aggeenko, `(Coll.)` Collins, `(Gr.)` Gray.
static BRACKETED_AGGREGATE_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(?:\(\p{Lu}\p{Ll}+\)(?-u:\s+))?\p{Ll}[\p{Ll}\-]+)(?-u:\s*)\((agg\.?|coll\.?|gr\.|cplx\.?|(?i:aggr\.?|grp\.?|group|complex|groupe|gruppe))\)(?-u:\s*)(.*)$").unwrap()
});

/// See [`BRACKETED_AGGREGATE_MARKER`]. The marker goes and the name is a species aggregate. It was
/// read as the basionym author `Groupe`, or left unparsed. `(Groupe)` and `(Gruppe)` only at the
/// end: before another author they could be Axel Gruppe's.
fn strip_bracketed_aggregate_marker(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = BRACKETED_AGGREGATE_MARKER.captures(&s) {
        let tail = &caps[3];
        let marker = &caps[2];
        if tail.is_empty()
            || !(marker.eq_ignore_ascii_case("groupe") || marker.eq_ignore_ascii_case("gruppe"))
        {
            ctx.aggregate = true;
            return if tail.is_empty() {
                caps[1].to_string()
            } else {
                format!("{} {tail}", &caps[1])
            };
        }
    }
    s
}

/// An infrageneric rank marker and its epithet in brackets after the genus: `Achatinella (sect.
/// Auriculella)`, `Balanus (section Ortho-Balanus)`, with the citation of the infrageneric name
/// inside as the Prokaryotic Code has it (Rule 10c), `Acetobacter (subgen. Gluconoacetobacter
/// Yamada and Kondo 1985) liquefaciens`. Group 1 the genus, group 2 the marker, group 3 the epithet,
/// group 4 the citation.
static BRACKETED_INFRAGENERIC_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)\((?-u:\s*)((?i:section|subsection|series|subseries|subgenus|sect|subsect|supersect|subgen|subg|ser|subser|div))\.?(?-u:\s+)(\p{Lu}\p{Ll}+(?:-\p{L}[\p{Ll}\-]*)*)(?:(?-u:\s+)(\p{Lu}[^()]*?))?(?-u:\s*)\)").unwrap()
});

/// ZooBank and others put the marker of an infrageneric name inside its brackets, `Achatinella
/// (sect. Auriculella) Pfeiffer 1854`; the epithet was lost and the bracket read as a basionym
/// author `sect.Auriculella` (#88). Without the brackets the marker is read as it always is; a
/// word written out is abbreviated, `(section Ortho-Balanus)`, and noted as zoologists' usage
/// (#171). A citation in the brackets is the author of the infrageneric name: of a species in it,
/// a subgenus author has no place in the name and is dropped with a warning; on its own it is the
/// name's authorship.
fn unbracket_infrageneric_marker(ctx: &mut ParseContext, s: String) -> String {
    match BRACKETED_INFRAGENERIC_MARKER.captures(&s) {
        Some(caps) => {
            let rest = &s[caps.get(0).unwrap().end()..];
            let marker = match caps[2].to_lowercase().as_str() {
                "section" => "sect",
                "subsection" => "subsect",
                "series" => "ser",
                "subseries" => "subser",
                "subgenus" => "subgen",
                _ => &caps[2],
            }
            .to_string();
            ctx.bracketed_infrageneric_marker = true;
            ctx.written_out_infrageneric_marker = marker.len() < caps[2].len();
            match caps.get(4) {
                Some(citation) if rest.trim_start().starts_with(char::is_lowercase) => {
                    ctx.name.add_warning(&format!(
                        "{}{}",
                        warnings::REMOVED_PREFIX,
                        citation.as_str()
                    ));
                    format!("{} {marker}. {}{rest}", &caps[1], &caps[3])
                }
                Some(citation) => {
                    format!(
                        "{} {marker}. {} {}{rest}",
                        &caps[1],
                        &caps[3],
                        citation.as_str()
                    )
                }
                None => format!("{} {marker}. {}{rest}", &caps[1], &caps[3]),
            }
        }
        None => s,
    }
}

/// `[unranked]`, `(unranked)` or a bare `unranked` after the genus (group 1) or a species epithet
/// (group 2) of a name.
static UNRANKED_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^((?-i:\p{Lu}\p{Ll}+)|(?-i:\p{Lu}\p{Ll}+(?-u:\s+)\p{Ll}[\p{Ll}\-]+))(?-u:\s+)(?:\[unranked\]|\(unranked\)|unranked)(?-u:\s+)").unwrap()
});

/// IPNI, Euro+Med and Tropicos mark a name without a rank `[unranked]`, `Hieracium [unranked]
/// Verbasciformia` or `Aetheorhiza bulbosa [unranked] montana (Willk.) Gand.`; the epithet went
/// into the authorship (#98). After the genus and before a capitalised epithet it is the marker
/// `unr.` of an unranked infrageneric name, after a species epithet and before a lowercase one the
/// `infrasp.` of an unranked infraspecific name. Other shapes are left as they are.
fn normalise_unranked_marker(s: String) -> String {
    if !s.contains("nranked") {
        return s;
    }
    let Some(caps) = UNRANKED_MARKER.captures(&s) else {
        return s;
    };
    let rest = &s[caps.get(0).unwrap().end()..];
    let infraspecific = caps[1].contains(char::is_whitespace);
    // a lowercase epithet after the genus is an infrageneric one all the same, capitalised by
    // `capitalise_infrageneric_epithet`
    let marker = match rest.chars().next() {
        Some(c) if infraspecific && c.is_lowercase() => "infrasp.",
        Some(c) if !infraspecific && c.is_alphabetic() => "unr.",
        _ => return s,
    };
    format!("{} {marker} {rest}", &caps[1])
}

/// A genus (group 1), the word `stirps` and a capitalised epithet after it (group 2), and what
/// follows (group 3).
static STIRPS_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)stirps\.?(?-u:\s+)(\p{Lu}\p{Ll}+)(.*)$").unwrap()
});

/// What makes the capitalised word after `stirps` the first author of the species `stirps`: a
/// comma, a second author or a year after it (`Astraea stirps Laws, 1932`, `Ctenophthalmus stirps
/// Beaucournu et Orhan, 1983`).
static AUTHOR_CONTINUES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:,|(?-u:\s+)(?:&|et(?-u:\s)|(?-u:\d{4})))").unwrap());

/// Bidaud et al.'s *Atlas des Cortinaires*, as MycoBank has it, groups the species of a section in
/// a stirps with a capitalised epithet: `Cortinarius stirps Balteatus (Bidaud, Moënne-Loccoz &
/// Reumaux) Bidaud, Moënne-Loccoz & Reumaux`. The model has no stirps rank, so it is an unranked
/// infrageneric name, the `unr.` it is rewritten to (#93). `stirps` was read as the species epithet
/// and the epithet glued to the first author. A lowercase epithet after a species is de Candolle's
/// infraspecific stirps (`Brassica oleracea stirps caulorapa DC.`), and `stirps` before an
/// authorship a species epithet (`Astraea stirps Laws, 1932`); both are left alone.
fn normalise_stirps_marker(s: String) -> String {
    match STIRPS_MARKER.captures(&s) {
        Some(caps) if !AUTHOR_CONTINUES.is_match(&caps[3]) => {
            let rest = &s[caps.get(2).unwrap().start()..];
            format!("{} unr. {rest}", &caps[1])
        }
        _ => s,
    }
}

/// An infraspecific rank with a capital before an epithet: `mexicana Var. interrupta`, `robur Forma
/// fastigiata`. Not `F.`, `M.`, `V.` and the like, which are initials.
static CAPITALISED_INFRASPECIFIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\s)(Subsp|Subspecies|Ssp|Var|Varietas|Variety|Subvar|Forma)(?:\.(?-u:\s*)|(?-u:\s+))\p{Ll}[\p{Ll}\-]{2}",
    )
    .unwrap()
});

/// An infrageneric rank with a capital after the genus, its author or its subgenus, before an
/// epithet: `Rosa Sect. Caninae`, `Anopheles (Cellia) Series Pyretophorus`. Not `Ser.`, the botanist
/// Seringe.
static CAPITALISED_INFRAGENERIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Lu}\p{Ll}+(?-u:\s+)(?:\(\p{Lu}\p{Ll}+\)(?-u:\s+)|\p{Lu}[\p{Ll}.]*(?-u:\s+))?(Subg|Subgen|Subgenus|Sect|Sectio|Section|Subsect|Subsectio|Subsection|Series|Subser|Subseries)(?:\.(?-u:\s*)|(?-u:\s+))\p{Lu}\p{Ll}{2}",
    )
    .unwrap()
});

/// A name all in capitals up to a rank or qualifier (group 2), with its species epithet if any
/// (group 1), and the epithet after the rank (group 3): `QUERCUS ROBUR SUBSP. ROBUR`, `CAREX CF.
/// FLAVA`.
static SHOUTED_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\p{Lu}{2,}(?-u:\s+)(?:\(\p{Lu}+\)(?-u:\s+))?(?:(\p{Lu}{3,})(?-u:\s))?(?:[^\p{Ll}]*?(?-u:\s))??(SUBSP|SSP|VAR|SUBVAR|FORMA|CF|AFF)(?:\.(?-u:\s*)|(?-u:\s+))(\p{Lu}{3,})(?:(?-u:\s)|$)",
    )
    .unwrap()
});

/// The marker of an unnamed species in capitals: `CAREX SP.`, `CAREX SP. 3`.
static SHOUTED_SP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}{2,}(?-u:\s+)(SPP?)\.?(?:(?-u:\s*\d)|$)").unwrap());

/// A rank or qualifier with a capital is put in lower case: read as an author it cut the name off at
/// the species, `Quercus robur L. Var. fastigiata Lam.` with the author `L.Var.`
fn lower_capitalised_rank(mut s: String) -> String {
    // the same number of bytes: these are ASCII letters, the epithet after them any
    let lower = |s: &mut String, m: std::ops::Range<usize>| {
        s.replace_range(m.clone(), &s[m].to_ascii_lowercase());
    };
    while let Some(m) = CAPITALISED_INFRASPECIFIC
        .captures(&s)
        .map(|c| c.get(1).unwrap().range())
    {
        lower(&mut s, m);
    }
    while let Some(m) = CAPITALISED_INFRAGENERIC
        .captures(&s)
        .map(|c| c.get(1).unwrap().range())
    {
        lower(&mut s, m);
    }
    if let Some(caps) = SHOUTED_MARKER.captures(&s) {
        // from the end, the length of an epithet may change
        let parts: Vec<_> = [3, 2, 1]
            .iter()
            .filter_map(|&g| caps.get(g).map(|m| m.range()))
            .collect();
        for part in parts {
            let lowered = s[part.clone()].to_lowercase();
            s.replace_range(part, &lowered);
        }
    }
    if let Some(m) = SHOUTED_SP.captures(&s).map(|c| c.get(1).unwrap().range()) {
        lower(&mut s, m);
    }
    s
}

/// An infrageneric taxon after the genus (group 1), given by its marker or in brackets (group 2),
/// perhaps with an author, before a second marker with an epithet (group 3).
static TWO_INFRAGENERIC_RANKS: LazyLock<Regex> = LazyLock::new(|| {
    const MARKER: &str = r"(?:notho|n)?(?:subg|subgen|subgenus|supersect|sect|sectio|section|subsect|subsectio|subsection|superser|ser|series|subser|subseries)(?:\.(?-u:\s*)|(?-u:\s+))";
    Regex::new(&format!(
        r"^(\p{{Lu}}\p{{Ll}}+(?-u:\s+)(?:\p{{Lu}}[\p{{Ll}}.]*(?-u:\s+))?)(\((?:{MARKER})?\p{{Lu}}\p{{Ll}}{{2,}}\)|{MARKER}\p{{Lu}}[\p{{Ll}}\-]{{2,}}(?:(?-u:\s*)(?:\([^()]*\)|\p{{Lu}}[\p{{L}}.'\-]*|&|et|ex|f\.|,|\d{{4}}))*?)(?-u:\s+)({MARKER}\p{{Lu}}[\p{{Ll}}\-]{{2,}})"
    ))
    .unwrap()
});

/// Of several infrageneric ranks the lowest names the taxon, those above it are its classification
/// (ICN Art. 21.1): `Carex subg. Vignea sect. Ovales Kunth` is `Carex sect. Ovales`. The others are
/// dropped with a warning, as the middle epithet of a quadrinomial is. The second marker became the
/// species epithet `sect`.
fn keep_lowest_infrageneric(ctx: &mut ParseContext, mut s: String) -> String {
    while let Some(caps) = TWO_INFRAGENERIC_RANKS.captures(&s) {
        // the epithet `ser` and its author: "Helophorus (Lihelophorus) ser Zaitzev, 1908"
        if AUTHOR_CONTINUES.is_match(&s[caps.get(3).unwrap().end()..]) {
            break;
        }
        let dropped = caps[2].trim_start_matches('(').trim_end_matches(')');
        // the bracket of a basionym author stays: "subg. Phaca (L.) Bunge"
        let dropped = if caps[2].starts_with('(') {
            dropped
        } else {
            &caps[2]
        };
        ctx.name
            .add_warning(&format!("{}{dropped}", warnings::REMOVED_PREFIX));
        let range = caps.get(2).unwrap().start()..caps.get(3).unwrap().start();
        s.replace_range(range, "");
    }
    s
}

/// The marker of an apomictic taxon or a microspecies: its prefix (group 1), the plain rank marker
/// behind it (group 2), which is `sp.` or `species` (group 3) or an infraspecific one, and what
/// follows (group 4): the first letters of an epithet, or the `nov.` of a new taxon.
static APOMICT_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s)(agamo|micro)((sp|species)|ssp|subsp|subspecies|var|varietas|variety|subvar|f|fo|form|forma)(?:\.(?-u:\s*)|(?-u:\s+)|$)(nov(?-u:\b)|\p{Ll}{3})?")
        .unwrap()
});

/// `Rubus fruticosus agamovar. graecensis` is a variety, and `Rubus agamosp. A` an undetermined
/// species as `Rubus sp. A` is: the marker is read like the plain one, and a warning tells that the
/// taxon is apomictic. Before an epithet `agamosp.` stays: after the genus [`strip_species_rank`]
/// drops it, and within a species it is the marker of an infraspecific name of unknown rank. So does
/// `microsp.`, with its own warning; without an epithet it is one itself, `Athelia microsp. (P.
/// Karst.) Gilb.` for `microspora`.
fn strip_apomict_prefix(name: &mut ParsedName, mut s: String) -> String {
    let mut from = 0;
    while let Some(caps) = APOMICT_MARKER.captures_at(&s, from) {
        let prefix = caps.get(1).unwrap().range();
        let agamo = &caps[1] == "agamo";
        let species = caps.get(3).is_some();
        let nova = caps.get(4).is_some_and(|m| m.as_str() == "nov");
        let epithet = caps.get(4).is_some() && !nova;
        from = prefix.end;
        if !agamo && !(species && (epithet || nova)) {
            continue;
        }
        name.add_warning(if agamo {
            warnings::AGAMO_MARKER
        } else {
            warnings::MICROSPECIES_MARKER
        });
        if !(species && epithet) {
            from = prefix.start;
            s.replace_range(prefix, "");
        }
    }
    s
}

/// A genus, perhaps with a subgenus or a section (group 1), and before the species epithet the rank
/// of a nothospecies, a klepton, an agamospecies or a microspecies (group 2).
static SPECIES_RANK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(?:\(\p{Lu}\p{Ll}+\)(?-u:\s+)|(?:subgen|subg|sect|subsect|ser)\.(?-u:\s*)\p{Lu}\p{Ll}+(?-u:\s+))?)(nothosp|nothospecies|kl|klepton|agamosp|agamospecies|microsp|microspecies)(?:\.(?-u:\s*)|(?-u:\s+))\p{Ll}{3}")
        .unwrap()
});

/// `Mentha nothosp. smithiana` (ICN Rec. 5A.1) is `Mentha × smithiana`, and `Pelophylax kl.
/// esculentus` the species of that name: a klepton is a zoological species-group taxon named by a
/// binomen. The marker became the epithet and the epithet the author. So are the agamospecies and the
/// microspecies of apomictic plants, `Taraxacum agamosp. alatum`: species as the Code knows them.
fn strip_species_rank(ctx: &mut ParseContext, mut s: String) -> String {
    let Some(caps) = SPECIES_RANK.captures(&s) else {
        return s;
    };
    // the note on a new one, "Mentha nothosp. nov.", as in `strip_nom_note`
    let epithet = &s[caps.get(0).unwrap().end() - 3..];
    if epithet.starts_with("nov") && !epithet[3..].starts_with(char::is_alphabetic) {
        return s;
    }
    let hybrid = caps[2].starts_with("notho");
    let klepton = caps[2].starts_with("kl");
    let marker = caps.get(2).unwrap().range();
    let end = caps.get(0).unwrap().end()
        - s[marker.end..caps.get(0).unwrap().end()]
            .trim_start_matches(['.', ' '])
            .len();
    if klepton && ctx.name.code.is_none() {
        ctx.name.code = Some(NomCode::Zoological);
    }
    s.replace_range(marker.start..end, if hybrid { "× " } else { "" });
    s
}

/// A genus (group 1), a capitalised word (group 2) with its dot, and a capitalised epithet after it
/// (group 3), and what follows (group 4).
static CAPITALISED_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+))(\p{Lu}\p{Ll}+)(\.?(?-u:\s+)\p{Lu}\p{Ll}+)(.*)$").unwrap()
});

/// A made-up rank written with a capital, `Veronica Gruppe Pellidosperma`, `Cerasus Grex
/// Typocerasus Koehne`, is put in lower case, so it is read as the marker and not as an author
/// (#167). Not before an author with a comma, a second author or a year: `Monedula Gruppe
/// Taschenberg, 1870` is a species author.
fn lower_capitalised_marker(s: String) -> String {
    match CAPITALISED_MARKER.captures(&s) {
        Some(caps)
            if super::rank_markers::is_made_up_rank(&caps[2])
                && !AUTHOR_CONTINUES.is_match(&caps[4]) =>
        {
            format!(
                "{}{}{}{}",
                &caps[1],
                caps[2].to_lowercase(),
                &caps[3],
                &caps[4]
            )
        }
        _ => s,
    }
}

/// A genus, perhaps a qualifier (group 2), and a capitalised word (group 3) after it, perhaps with
/// a capitalised part after a hyphen (`Sancti-Vincenti`), and what follows (group 4). Group 1 is
/// all before the word.
static GENUS_CAPITALISED_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+(?-u:\s+)((?:cf|aff|nr)\.?(?-u:\s+))?)(\p{Lu}[\p{Ll}\-]+(?:\p{Lu}[\p{Ll}\-]*)?)(?:(?-u:\s+)(.+))?$",
    )
    .unwrap()
});

/// An ending only a Latin epithet has, not a surname: `Johnsonii`, `Caricæ`, `Bahiensis`. Not the
/// family-group endings, `African Crioceridae` is no species.
static LATIN_EPITHET_ENDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:ii|ae|æ|orum|arum|ensis|oides|formis)$").unwrap());
static FAMILY_GROUP_ENDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:idae|inae|aceae|oideae|ineae|oidea)$").unwrap());

/// A Latin compound epithet of a saint or a new land, capitalised in both parts: `Sancti-Vincenti`,
/// `Novae-Hollandiae` (#157). Not `Santa-Rita`, a surname.
static LATIN_COMPOUND_EPITHET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:Sancti|Sanctae|Novae|Novi)-\p{L}+$").unwrap());

/// An abbreviated author, perhaps in a team or after a bracketed one: `Boiss.`, `(L.) DC.`, `Hook. &
/// Arn.`
static ABBREVIATED_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\(\p{Lu}[\p{L}'\-]*\.\)(?-u:\s*))?\p{Lu}[\p{L}'\-]*\.(?:(?-u:\s*)(?:&|et|ex)(?-u:\s*)\p{Lu}[\p{L}'\-]*\.?)*$").unwrap()
});

/// An author with a year, perhaps in brackets: `Linnæus, 1758`, `(Agassiz, 1843)`.
static AUTHOR_WITH_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\(?\p{Lu}[\p{L}'.\- ]*,?(?-u:\s*)(?:1[789]\d\d|20[0-2]\d)\)?$").unwrap()
});

/// Linnaeus and his contemporaries capitalised some species epithets, `Ovis Aries Linnæus, 1758`,
/// `Hyla Everetti` + `Boulenger, 1897`, and ZooBank keeps them so; the epithet became the start of
/// an author "Aries Linnæus" (#99). The Code puts it in lower case (ICZN Art. 28), so does this
/// step, with a warning, when the word must be the epithet: under a rank hint at species or
/// below, an authorship following; when the authorship comes separately, repeating what follows the word or not starting
/// with it; or when it ends as only a Latin epithet does, nothing or an author with a year after
/// it. A
/// genus with a surname of two words, `Homalaspis Milne Edwards, 1863`, has none of these. After a
/// qualifier an authorship following is evidence too (#233): `Phrynopus cf. Barlenae`, `Teucrium
/// cf. Cyprium Boiss.` A word with none stays the genus compared with: `Onthophagus cf. Aphodius`.
fn lower_capitalised_epithet(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = GENUS_CAPITALISED_WORD.captures(&s) else {
        return s;
    };
    let word = &caps[3];
    let tail = caps.get(4).map(|m| m.as_str());
    let qualified = caps.get(2).is_some();
    // nor does a rank written out open a species: "Family Palmae", "Tribe Poeae"
    if caps[1].trim_end() == "Candidatus"
        || token::is_particle(&word.to_lowercase())
        || supra_rank_marker(&caps[1].trim_end().to_lowercase()).is_some()
    {
        return s;
    }
    let letters = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let column = ctx
        .authorship_input
        .as_deref()
        .map(|a| java_trim(without_authorship_placeholder(a)))
        // begun as an authorship, not as `<Unspecified Agent>`
        .filter(|a| a.starts_with(|c: char| c.is_alphabetic() || c == '(' || c == '['));
    // alone after the genus it may be the author of an indet species ("Lepidoptera Hooker")
    let hinted = tail.is_some() && ctx.requested_rank.is_some_and(|r| r.is_species_or_below());
    let by_column = match (column, tail) {
        (Some(column), None) => !letters(column).starts_with(&letters(word)),
        (Some(column), Some(tail)) => letters(column) == letters(tail),
        (None, _) => false,
    };
    let compound = LATIN_COMPOUND_EPITHET.is_match(word);
    let by_ending = (compound
        || (LATIN_EPITHET_ENDING.is_match(word) && !FAMILY_GROUP_ENDING.is_match(word)))
        && tail.is_none_or(|t| AUTHOR_WITH_YEAR.is_match(t));
    // After a qualifier the word is mostly a genus or higher taxon compared with, so a rank hint
    // tells nothing, nor does an author with a year, mostly the anchor genus' (`Dicranoplia cf.
    // Anomala` + `Reitter 1903`); an abbreviated author does (`Teucrium cf. Cyprium Boiss.`).
    let evidence = if qualified {
        // never a family-group name compared with: `Attacapa cf. Noctuidae`
        !FAMILY_GROUP_ENDING.is_match(word)
            && (by_ending
                || tail.is_some_and(|t| ABBREVIATED_AUTHOR.is_match(t))
                || (tail.is_none() && column.is_some_and(|c| ABBREVIATED_AUTHOR.is_match(c))))
    } else {
        hinted || by_column || by_ending
    };
    if !evidence {
        return s;
    }
    ctx.name.add_warning(warnings::CAPITALISED_EPITHET);
    let mut chars = word.chars();
    // every part of a compound: "Sancti-Vincenti" -> "sancti-vincenti", "Wood-Masoni" -> "wood-masoni"
    let lowered: String = if word.contains('-') {
        word.to_lowercase()
    } else {
        chars
            .next()
            .into_iter()
            .flat_map(char::to_lowercase)
            .chain(chars)
            .collect()
    };
    match tail {
        Some(tail) => format!("{}{lowered} {tail}", &caps[1]),
        None => format!("{}{lowered}", &caps[1]),
    }
}

/// A capitalised word after an infraspecific rank marker. Group 1 is what stands before it, group 2 the
/// word, group 3 what follows.
static CAPITALISED_INFRA_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+(?-u:\s+)(?:\(\p{Lu}\p{Ll}+\)(?-u:\s+))?\p{Ll}[\p{Ll}\-]+(?-u:\s)(?:.*(?-u:\s))?(?:subsp|ssp|var|subvar|f|forma)\.?(?-u:\s+))(\p{Lu}[\p{Ll}\-]{3,})(?:(?-u:\s+)(\S.*))?$",
    )
    .unwrap()
});

/// An ending of Latin adjectives and genitives, which a surname or a place may have too.
static LATIN_ENDING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:us|a|um|is|e|i|ae|ens)$").unwrap());

/// An authorship with a basionym author, no collector with a number: `(Retz.) Durand et Schinz`.
static RECOMBINATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\(\p{Lu}[^()\d]*\)(?-u:\s*)\p{Lu}[^()\d]*$").unwrap());

/// Botanists capitalised epithets after persons and genera, `Imperata cylindrica (Linn.) Beauv. var.
/// Koenigii (Retz.) Durand et Schinz` (ICN Art. 60 Rec. 60F). The word was the author or, before a
/// bracket, the phrase of an unnamed taxon, `Acacia mutabilis subsp. Young River (G.F. Craig 2052)`.
/// It is the epithet when it ends as only an epithet does and an author or nothing follows, or when it
/// has a Latin ending and an authorship with a basionym author follows or comes separately.
fn lower_capitalised_infraspecific_epithet(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = CAPITALISED_INFRA_EPITHET.captures(&s) else {
        return s;
    };
    let word = &caps[2];
    // NameTokens knows an autonym by its species epithet
    let lowered = word.to_lowercase();
    if caps[1].split_whitespace().any(|w| w == lowered) {
        return s;
    }
    let tail = caps.get(3).map(|m| java_trim(m.as_str()));
    let column = ctx.authorship_input.as_deref().map(java_trim);
    let only_an_epithet = LATIN_EPITHET_ENDING.is_match(word)
        && tail.is_none_or(|t| {
            ABBREVIATED_AUTHOR.is_match(t)
                || AUTHOR_WITH_YEAR.is_match(t)
                || RECOMBINATION.is_match(t)
        });
    let recombined = LATIN_ENDING.is_match(word)
        && match tail {
            Some(tail) => RECOMBINATION.is_match(tail),
            None => column.is_some_and(|c| RECOMBINATION.is_match(c)),
        };
    if !only_an_epithet && !recombined {
        return s;
    }
    ctx.name.add_warning(warnings::CAPITALISED_EPITHET);
    let tail = tail.map_or(String::new(), |t| format!(" {t}"));
    format!("{}{lowered}{tail}", &caps[1])
}

/// The epithet repeated in capitals at the start of the authorship, `Paramormyrops gabonensis
/// GABONENSIS TAVERNE, …`, `Loigolactobacillus binensis` + `BINENSIS 2020` (#123): no author but a
/// copy of the epithet some sources put into the authorship. It is removed, named in a warning.
/// The word's letters up to a separator are compared, `AFFINIS,1848` counts.
fn strip_repeated_shouted_epithet(ctx: &mut ParseContext, s: String) -> String {
    let mut words = s
        .split_whitespace()
        .map(|w| (w.as_ptr() as usize - s.as_ptr() as usize, w));
    let Some((_, genus)) = words.next() else {
        return s;
    };
    if !genus.starts_with(|c: char| c.is_uppercase()) {
        return s;
    }
    let mut prev: Option<&str> = None;
    for (start, word) in words {
        if let Some(len) = prev.and_then(|epithet| repeated_epithet_len(word, epithet)) {
            ctx.name
                .add_warning(&format!("{}{}", warnings::REMOVED_PREFIX, &word[..len]));
            return format!(
                "{} {}",
                s[..start].trim_end(),
                s[start + len..].trim_start()
            )
            .trim_end()
            .to_string();
        }
        // the authorship begins, not with the epithet
        if word.starts_with(|c: char| c.is_uppercase()) {
            break;
        }
        prev = Some(word).filter(|w| w.chars().all(|c| c.is_lowercase() || c == '-'));
    }
    s
}

/// An open-nomenclature qualifier opening a separately supplied authorship, "nr. Mayr, 1870",
/// "cf. (Emery, 1895)", also as "sp. nr." or alone, "spec.nr. Damen", "[sp.nr.]" (#131): it qualifies
/// the name's last epithet, as on the name string ("Camponotus vicinus nr. Mayr, 1870"). Group 1
/// the qualifier, group 2 the authorship after it.
static AUTHORSHIP_LEADING_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\[(]?(?-u:\s*)(?:(?:n\.(?-u:\s*))?(?:sp|spec)\.?(?-u:\s*))?(?i:(cf|aff|nr))\.?(?-u:\s*)[\])]?(?:(?-u:\s+)((?:\p{Lu}|\().*)|(?-u:\s*))$").unwrap()
});

/// See [`AUTHORSHIP_LEADING_QUALIFIER`].
pub(crate) fn strip_authorship_leading_qualifier(
    authorship: &str,
    name: &mut ParsedName,
) -> String {
    let authorship = java_trim(authorship);
    let Some(caps) = AUTHORSHIP_LEADING_QUALIFIER.captures(authorship) else {
        return authorship.to_string();
    };
    let part = if name.infraspecific_epithet.is_some() {
        NamePart::Infraspecific
    } else if name.specific_epithet.is_some() {
        NamePart::Specific
    } else {
        return authorship.to_string();
    };
    name.set_epithet_qualifier(part, &format!("{}.", caps[1].to_ascii_lowercase()));
    name.type_ = NameType::Informal;
    caps.get(2)
        .map_or_else(String::new, |rest| java_trim(rest.as_str()).to_string())
}

/// [`strip_repeated_shouted_epithet`] for a separately supplied authorship: its first word
/// repeats the name's last epithet.
pub(crate) fn strip_authorship_repeated_epithet(authorship: &str, name: &mut ParsedName) -> String {
    let epithet = name
        .infraspecific_epithet
        .as_deref()
        .or(name.specific_epithet.as_deref());
    let authorship = java_trim(authorship);
    match epithet.and_then(|e| repeated_epithet_len(authorship, e)) {
        Some(len) => {
            name.add_warning(&format!(
                "{}{}",
                warnings::REMOVED_PREFIX,
                &authorship[..len]
            ));
            java_trim(&authorship[len..]).to_string()
        }
        None => authorship.to_string(),
    }
}

/// The byte length of the capital word opening `word` when it is `epithet` in capitals and ends
/// there, at a space or at a separator: `GABONENSIS`, `GABONENSIS TAVERNE`, `AFFINIS,1848`.
fn repeated_epithet_len(word: &str, epithet: &str) -> Option<usize> {
    let len = word
        .find(|c: char| !(c.is_alphabetic() || c == '-'))
        .unwrap_or(word.len());
    let (head, rest) = word.split_at(len);
    (epithet.chars().count() >= 3
        && head.chars().all(|c| c.is_uppercase() || c == '-')
        && head.to_lowercase() == epithet
        && (rest.is_empty() || rest.starts_with(|c: char| c.is_whitespace() || ",;(".contains(c))))
    .then_some(len)
}

// ---- Step 15: normaliseDoubleUnderscores ----

/// Java DOUBLE_UNDERSCORE (StripAndStash.java:328): `_{2,}`, no flags, no shorthand atoms
/// at all -> nothing to scope, ported verbatim.
static DOUBLE_UNDERSCORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"_{2,}").unwrap());

/// Java `StripAndStash.normaliseDoubleUnderscores` (StripAndStash.java:878-885). Runs of 2+
/// underscores between letters ("Pseudocercospora__dendrobii") collapse to a single space
/// (spot-checked against the Java CLI oracle: parses clean as genus=Pseudocercospora,
/// specificEpithet=dendrobii, no warning — Java's method itself never calls `addWarning`).
fn normalise_double_underscores(_ctx: &mut ParseContext, s: String) -> String {
    if s.contains("__") {
        java_trim(&DOUBLE_UNDERSCORE.replace_all(&s, " ")).to_string()
    } else {
        s
    }
}

// ---- Step 16: stashTrailingOtuCode ----

/// Java TRAILING_OTU_CODE (StripAndStash.java:187-188): `\s+([A-Z0-9]{3,}_\d{3,})$`, no
/// flags. Has `\s`/`\d` (the `[A-Z0-9]` range is explicit, unaffected either way) -> whole
/// pattern ASCII-scoped (`$` left outside the wrap, per convention).
static TRAILING_OTU_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s+([A-Z0-9]{3,}_\d{3,}))$").unwrap());

/// Java `StripAndStash.stashTrailingOtuCode` (StripAndStash.java:887-898). Strips a
/// trailing OTU-code identifier ("Oxalis barrelieri XXZ_21243") into
/// `ctx.pending_unparsed` (first-writer-wins) so the name portion still parses normally —
/// spot-checked against the Java CLI oracle (`unparsed="XXZ_21243"`).
fn stash_trailing_otu_code(ctx: &mut ParseContext, s: String) -> String {
    if s.contains(' ') && ctx.pending_unparsed.is_none() {
        if let Some(caps) = TRAILING_OTU_CODE.captures(&s) {
            let code = caps.get(1).unwrap().as_str().to_string();
            let whole = caps.get(0).unwrap();
            let prefix = java_trim(&s[..whole.start()]).to_string();
            ctx.set_pending_unparsed(&code);
            // Mark it a specimen tag, not an unparsable remainder: Assemble folds it back onto
            // the phrase if the name turns out to be an indet informal. The `is_none()` guard
            // above means this write always took, so the flag cannot mislabel someone else's.
            ctx.pending_unparsed_trailing_tag = true;
            return prefix;
        }
    }
    s
}

// ---- Step 17: stripSerovarSerotype ----

/// Java SEROVAR_TEST (StripAndStash.java:349-350): `.*\b(?:serotype|serovar)\b.*`,
/// `Pattern.CASE_INSENSITIVE`. Has `\b` (x2), unescaped wildcard `.*` bookends -> only `\b`
/// ASCII-scoped. `.matches()` on `.*CORE.*` -> restructured to core-only `is_match`.
static SEROVAR_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(?:serotype|serovar)(?-u:\b)").unwrap());

/// Java SEROVAR_PAREN (StripAndStash.java:189-191):
/// `\s*\(\s*(?:serotype|serovar)\s+[^)]+\)\s*\.?\s*$`, `Pattern.CASE_INSENSITIVE`. Has `\s`
/// (ASCII-scoped individually) and a custom negated class `[^)]` — NOT a predefined
/// shorthand class, so Java's `UNICODE_CHARACTER_CLASS`/ASCII distinction never applies to
/// it at all (it always matches "any code point but `)`" in Java, flag or no flag) and it
/// must stay OUTSIDE any `(?-u:…)` scoping. (`[^)]` inside `(?-u:…)` also happens to be
/// independently rejected by `regex-syntax` — "pattern can match invalid UTF-8", since a
/// negated class in byte/ASCII mode could match a lone continuation byte of a multi-byte
/// UTF-8 sequence — discovered when this pattern was first run, not anticipated from the
/// flag rule alone; leaving `[^)]` unscoped, as Java semantics require anyway, sidesteps
/// that too.) So: atom-only `\s` scoping, not the whole-pattern-wrap this port's rule would
/// otherwise prefer for a `\p{...}`-free, wildcard-free pattern.
static SEROVAR_PAREN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\s*)\((?-u:\s*)(?:serotype|serovar)(?-u:\s+)[^)]+\)(?-u:\s*)\.?(?-u:\s*)$",
    )
    .unwrap()
});

/// Java SEROVAR_BARE (StripAndStash.java:192-194):
/// `\s+(?:serotype|serovar)\s+\S+(?:\s+(?:str\.?|strain)\s+\S+)?\s*\.?\s*$`,
/// `Pattern.CASE_INSENSITIVE`. Has `\s` (ASCII-scoped individually) and `\S`, the NEGATION
/// of the predefined `\s` shorthand. Unlike positive `\s`/`\d`/`\w`, a negated predefined
/// class (`\S`/`\D`/`\W`) genuinely can't be `(?-u:…)`-scoped in the `regex` crate at all —
/// same "matches invalid UTF-8" rejection as a negated custom class (see `SEROVAR_PAREN`
/// above). Fix: spell out Java's ASCII `\S` as its literal definition, NEGATED as an
/// ordinary (Unicode-default-scope) custom class — `[^\t\n\x0B\f\r ]` — which is exactly
/// "any code point that isn't one of these 6 ASCII whitespace chars", identical to what
/// Java's ASCII `\S` matches over full Unicode text; no `(?-u:…)` needed or wanted for it.
static SEROVAR_BARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\s+)(?:serotype|serovar)(?-u:\s+)[^\t\n\x0B\f\r ]+(?:(?-u:\s+)(?:str\.?|strain)(?-u:\s+)[^\t\n\x0B\f\r ]+)?(?-u:\s*)\.?(?-u:\s*)$",
    )
    .unwrap()
});

/// A binomial or a genus (group 1), perhaps a subspecies (group 2), the serovar or serotype marker,
/// perhaps in brackets (group 3), the marker itself (group 4), the serovar (group 5) and what
/// follows (group 6): "Salmonella enterica subsp. enterica serovar Typhimurium str. JCM 1652",
/// "Actinobacillus pleuropneumoniae serotype 1", "Leptospira interrogans (serovar Pomona)",
/// "Salmonella ser. Typhimurium". The marker may be the abbreviation `ser.` ([`ser_is_serovar`]).
static SEROVAR_OF_BINOMIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+)?)((?-u:\s+)(?:subsp|ssp)\.?(?-u:\s+)[^\s()]+)?(?-u:\s+)(\(?)(?i:(serovar|serotype|ser\.?))(?-u:\s+)([^\s()]+)(?:(?-u:\s+)([^()]+?))?\)?(?-u:\s*)\.?(?-u:\s*)$",
    )
    .unwrap()
});

/// The abbreviated marker `ser.`, which a serovar shares with the botanical series.
static SER_ABBREVIATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\s)\(?ser\.?(?-u:\s)").unwrap());

/// `ser.` marks a serovar, not a series, in Salmonella, by far the largest genus of serovars,
/// and under a bacterial code: "Salmonella enterica ser. Typhimurium", "Salmonella ser.
/// Typhimurium" (Brenner et al. 2000, Salmonella nomenclature, J. Clin. Microbiol. 38: 2465). A
/// series elsewhere: "Carex ser. Acutae", "Aspergillus herbariorum ser. minor".
fn ser_is_serovar(ctx: &ParseContext, name: &str) -> bool {
    ctx.requested_code == Some(NomCode::Bacterial)
        || name.split_whitespace().next() == Some("Salmonella")
}

/// The name of a serovar, a word of three letters or more (`Typhimurium`, `kurstaki`), not a
/// number, an antigenic formula or a letter (`1`, `4,12:z:1,7`, `b`).
static SEROVAR_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{L}[\p{Ll}\-]{2,}$").unwrap());

/// A word in the place of a serovar's name that says it has none: `serovar Untypable`, `serovar
/// Rough`.
static NO_SEROVAR_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:(?:un|non-?)type?able|rough)$").unwrap());

/// #81: a serovar of a binomial or of a genus is kept, with the rank SEROVAR. A named one is the infraspecific
/// epithet, set by Pipeline once the binomial is parsed ([`ParseContext::pending_serovar`]); a
/// numbered one or an antigenic formula is the phrase, as a numbered variety's number is, and the
/// name INFORMAL. A strain after it joins the phrase. A subspecies before it has to go, as the model
/// has one infraspecific slot, with the warnings of any other quadrinomial. Returns `None` for
/// any other shape.
fn stash_serovar_of_binomial(ctx: &mut ParseContext, s: &str) -> Option<String> {
    let caps = SEROVAR_OF_BINOMIAL.captures(s)?;
    let abbreviated = caps[4].trim_end_matches('.').eq_ignore_ascii_case("ser");
    if abbreviated && !ser_is_serovar(ctx, s) {
        return None;
    }
    let bracketed = !caps[3].is_empty();
    if bracketed != s.trim_end().trim_end_matches('.').ends_with(')') {
        return None;
    }
    let serovar = &caps[5];
    let rest = caps.get(6).map(|m| java_trim(m.as_str()));
    if SEROVAR_NAME.is_match(serovar) && !NO_SEROVAR_NAME.is_match(serovar) {
        ctx.pending_serovar = Some(serovar.to_string());
        if let Some(rest) = rest {
            ctx.name.phrase = Some(rest.to_string());
            ctx.name.type_ = NameType::Informal;
        }
    } else {
        ctx.name.phrase = Some(match rest {
            Some(rest) => format!("{serovar} {rest}"),
            None => serovar.to_string(),
        });
        ctx.name.type_ = NameType::Informal;
    }
    if let Some(subspecies) = caps.get(2) {
        ctx.name.add_warning(&format!(
            "{}{}",
            warnings::REMOVED_PREFIX,
            java_trim(subspecies.as_str())
        ));
        ctx.name.add_warning(warnings::QUADRINOMIAL);
    }
    ctx.name.rank = Rank::Serovar;
    Some(caps[1].to_string())
}

/// Java `StripAndStash.stripSerovarSerotype` (StripAndStash.java:900-921). Bacterial
/// serovar/serotype/strain annotations on a binomial are sub-species-level epidemiological
/// designators, not formal taxonomic ranks — stripped silently so the underlying binomial
/// parses cleanly, e.g. "Leptospira interrogans serovar Fugis" -> "Leptospira interrogans",
/// "Aggregatibacter actinomycetemcomitans serotype d str. SA508" ->
/// "Aggregatibacter actinomycetemcomitans" (both spot-checked against the Java CLI oracle:
/// clean binomials, no warnings). `SEROVAR_PAREN` and `SEROVAR_BARE` both run in sequence
/// (not else-if), the second against the (possibly already-shortened) result of the first.
///
/// Rust-only: a serovar of a binomial is kept ([`stash_serovar_of_binomial`]); in any other shape
/// what is removed is named in a warning, `Removed: serovar 4` — Java dropped it silently, leaving
/// nothing to tell the serovars of one species apart (#81).
fn strip_serovar_serotype(ctx: &mut ParseContext, mut s: String) -> String {
    if SEROVAR_TEST.is_match(&s) || (SER_ABBREVIATION.is_match(&s) && ser_is_serovar(ctx, &s)) {
        if let Some(binomial) = stash_serovar_of_binomial(ctx, &s) {
            return binomial;
        }
        let mut strip = |re: &Regex, s: String| match re.find(&s) {
            Some(m) => {
                let removed = java_trim(m.as_str()).trim_end_matches('.').trim_end();
                ctx.name
                    .add_warning(&format!("{}{removed}", warnings::REMOVED_PREFIX));
                java_trim(&s[..m.start()]).to_string()
            }
            None => s,
        };
        s = strip(&SEROVAR_PAREN, s);
        s = strip(&SEROVAR_BARE, s);
    }
    s
}

/// A binomial or a genus (group 1) and the antigenic formula of a serotype, perhaps after its
/// pathotype, an O antigen (or two) and after a colon its K and H antigens or their absence, with
/// what follows (group 2): "Escherichia coli O157:H7 str. K7140", "Escherichia coli O145:NM str.
/// 12E70", "Escherichia coli O10:K5(L):H4", "Escherichia coli STEC O174:H2 str. 02-04446".
static ANTIGENIC_FORMULA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+)?)(?-u:\s+)((?:[A-Z][A-Za-z]{1,3}EC(?-u:\s+))?(?:[A-Z]\d+/)?O\d+[a-z]*(?:/O\d+[a-z]*)*:[^\s]+(?:(?-u:\s+).+)?)$",
    )
    .unwrap()
});

/// A strain marker in what follows an antigenic formula.
static STRAIN_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^|(?-u:\s))(?:str|strain)(?:\.|(?-u:\s))").unwrap());

/// The antigenic formula of a serotype after a binomial and the strain after it are the phrase,
/// as a numbered serotype is ([`stash_serovar_of_binomial`]): their colons are no sanctioning
/// author's, `O157` no author. With a strain marker the rank is the strain's. Rust-only.
fn stash_antigenic_formula(ctx: &mut ParseContext, s: String) -> String {
    if !s.contains(':') {
        return s;
    }
    let Some(caps) = ANTIGENIC_FORMULA.captures(&s) else {
        return s;
    };
    let phrase = java_trim(&caps[2]).to_string();
    if STRAIN_MARKER.is_match(&phrase) {
        ctx.name.rank = Rank::Strain;
    }
    ctx.name.phrase = Some(phrase);
    ctx.name.type_ = NameType::Informal;
    caps[1].to_string()
}

// ---- Step 18: stripAngleBracketAuthorship ----

/// Java ANGLE_BRACKET_AUTHORSHIP (StripAndStash.java:195-197):
/// `\s+<\s*(\p{Lu}[^>]*\s[^>]*)>\s*$`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep default
/// Unicode, ported verbatim.
static ANGLE_BRACKET_AUTHORSHIP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+<\s*(\p{Lu}[^>]*\s[^>]*)>\s*$").unwrap());

/// Java `StripAndStash.stripAngleBracketAuthorship` (StripAndStash.java:923-938). An
/// angle-bracketed authorship placeholder ("Doradidae <Unspecified Agent>") — the
/// bracketed text starts with a capital and contains spaces (i.e. isn't an HTML tag) — is
/// stripped, flagging `AUTHORSHIP_REMOVED` + `UNUSUAL_CHARACTERS` and marking doubtful so
/// callers know the authorship couldn't be parsed (spot-checked against the Java CLI
/// oracle: `uninomial="Doradidae"`, `doubtful=true`,
/// `warnings=["authorship placeholder removed","unusual characters"]`).
fn strip_angle_bracket_authorship(ctx: &mut ParseContext, s: String) -> String {
    if s.contains('<') {
        if let Some(m) = ANGLE_BRACKET_AUTHORSHIP.find(&s) {
            ctx.name.add_warning(warnings::AUTHORSHIP_REMOVED);
            ctx.name.add_warning(warnings::UNUSUAL_CHARACTERS);
            ctx.name.doubtful = true;
            return java_trim(&s[..m.start()]).to_string();
        }
    }
    s
}

// ---- Step 19: stripHtml ----

/// Java HTML_TAG (StripAndStash.java:329): `<[^>]+>`, no flags, no shorthand atoms at all
/// -> nothing to scope, ported verbatim.
static HTML_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").unwrap());

/// Java MULTI_SPACE (StripAndStash.java:289): `\s{2,}`, no flags. Has `\s`, no `\p{...}`
/// -> whole-wrap.
static MULTI_SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\s{2,})").unwrap());

/// An `&amp;` entity broken by a space or missing its semicolon ("K.C.Lu & amp; Y.H.Tseng",
/// "& amp  Y.H.Tseng"), which a plain entity decode misses.
static BROKEN_AMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&(?-u:\s*)amp(?-u:\b);?").unwrap());

/// An accented-letter entity ("&eacute;", "&uuml;", "&Oslash;"), also without its semicolon as
/// sources often write it ("Fern&aacutendez", "P.J&oslashrg."), and a numeric one ("&#246;",
/// "&#x000FB;", "&#039;").
static LETTER_ENTITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"&(?:([A-Za-z])(acute|grave|circ|uml|tilde|ring|cedil|slash|caron)",
        r"|(szlig|aelig|AElig|oelig|OElig|eth|ETH|thorn|THORN|quot|apos)",
        r"|#([0-9]{1,6})|#[xX]([0-9A-Fa-f]{1,6}));?"
    ))
    .unwrap()
});

/// Decodes the entities [`LETTER_ENTITY`] matches; an unknown or invalid one stays as it is.
fn decode_letter_entities(s: &str) -> std::borrow::Cow<'_, str> {
    LETTER_ENTITY.replace_all(s, |c: &crate::rx::Captures| {
        let decoded = if let (Some(letter), Some(mark)) = (c.get(1), c.get(2)) {
            let base = letter.as_str().chars().next().unwrap_or(' ');
            match (base, mark.as_str()) {
                ('o', "slash") => Some('ø'),
                ('O', "slash") => Some('Ø'),
                (_, mark) => {
                    let combining = match mark {
                        "acute" => '\u{301}',
                        "grave" => '\u{300}',
                        "circ" => '\u{302}',
                        "uml" => '\u{308}',
                        "tilde" => '\u{303}',
                        "ring" => '\u{30A}',
                        "cedil" => '\u{327}',
                        "caron" => '\u{30C}',
                        _ => '\0',
                    };
                    unicode_normalization::char::compose(base, combining)
                }
            }
        } else if let Some(name) = c.get(3) {
            match name.as_str() {
                "szlig" => Some('ß'),
                "aelig" => Some('æ'),
                "AElig" => Some('Æ'),
                "oelig" => Some('œ'),
                "OElig" => Some('Œ'),
                "eth" => Some('ð'),
                "ETH" => Some('Ð'),
                "thorn" => Some('þ'),
                "THORN" => Some('Þ'),
                "quot" => Some('"'),
                _ => Some('\''),
            }
        } else {
            let code = match (c.get(4), c.get(5)) {
                (Some(dec), _) => dec.as_str().parse::<u32>().ok(),
                (_, Some(hex)) => u32::from_str_radix(hex.as_str(), 16).ok(),
                _ => None,
            };
            code.and_then(char::from_u32).filter(|ch| !ch.is_control())
        };
        decoded.map_or_else(|| c[0].to_string(), String::from)
    })
}

/// The tags of text formatting.
static FORMATTING_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)</?(?:i|em|b|strong|u|sup|sub|small|span|font|p|br|div|a)(?:\s[^<>]*)?/?>")
        .unwrap()
});

/// Takes formatting tags and the extinct dagger off before the string is classified. Preflight reads
/// it from its first letter to its last, so `<i>Abies</i> incertae sedis` and `†Allosaurus indet.`
/// were rejected as placeholders, and `<i>Cisticola</i> unnamed` was the species "unnamed". Other
/// brackets, `<Unspecified Agent>`, stay for [`strip_angle_bracket_authorship`]. Rust-only.
pub(crate) fn strip_markup(ctx: &mut ParseContext) {
    if ctx.working.contains('<') && FORMATTING_TAG.is_match(&ctx.working) {
        let plain = FORMATTING_TAG.replace_all(&ctx.working, "").into_owned();
        ctx.working = java_trim(&MULTI_SPACE.replace_all(&plain, " ")).to_string();
        ctx.name.add_warning(warnings::XML_TAGS);
    }
    let working = std::mem::take(&mut ctx.working);
    ctx.working = strip_extinct_dagger(ctx, working);
}

/// An undetermined taxon labelled twice, `Chironomus sp. indet.`, `Carabus auratus ssp. indet.`.
/// Group 1 the name with the rank marker, group 2 what follows.
static INDET_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s).*?(?-u:\b)(?:sp|spp|spec|ssp|subsp|var|gen)\.?)(?-u:\s+)(?:indet|undet)(?:\.|(?-u:\b))((?-u:\s).*)?$").unwrap()
});

/// `Chironomus sp. indet.` says no more than `Chironomus sp.` and is read as that: it was rejected as
/// a placeholder, and the genus was lost. Rust-only.
pub(crate) fn shorten_indet_label(s: String) -> String {
    if !s.contains("det") {
        return s;
    }
    match INDET_LABEL.captures(&s) {
        Some(caps) => format!("{}{}", &caps[1], caps.get(2).map_or("", |m| m.as_str())),
        None => s,
    }
}

/// Java `StripAndStash.stripHtml` (StripAndStash.java:940-961). Strips HTML tags (keeping
/// their text content, so "<i>sensu</i> Fabricius, 1780" becomes "sensu Fabricius, 1780"
/// and is picked up as a taxonomic note by the normal note handling downstream) and decodes
/// 4 basic HTML entities, flagging `XML_TAGS`/`HTML_ENTITIES` respectively when either
/// actually fired (both spot-checked against the Java CLI oracle). The final
/// whitespace-cleanup (collapse runs to one space + trim) always runs whenever the outer
/// `<`/`&` guard is true, even when neither replacement changed anything.
fn strip_html(ctx: &mut ParseContext, s: String) -> String {
    if s.contains('<') || s.contains('&') {
        let before_tags = s.clone();
        let mut s = HTML_TAG.replace_all(&s, "").into_owned();
        if s != before_tags {
            ctx.name.add_warning(warnings::XML_TAGS);
        }
        let before_entities = s.clone();
        s = BROKEN_AMP.replace_all(&s, "&").into_owned();
        s = decode_letter_entities(&s)
            .into_owned()
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&nbsp;", " ");
        if s != before_entities {
            ctx.name.add_warning(warnings::HTML_ENTITIES);
        }
        return java_trim(&MULTI_SPACE.replace_all(&s, " ")).to_string();
    }
    s
}

// ---------------------------------------------------------------------------------
// Batch 2 (steps 20-30): candidatus, cultivar Group/grex/quoted, extinct, t.infr.,
// doubtful-genus brackets, sic/corrig, synonym bracket, bracketed + bare nom-note.
// Ported (Phase 1 Slice 2, batch 2b). This batch introduced the first `Rank` variants
// beyond the Unranked/Species/Subspecies trio that existed at the time (`model::enums::Rank`
// is now the full 117-constant enumeration — see its own doc comment) — `rank`/`code` are
// shared (B) fields also written by the downstream stages, so they're not part of THIS
// slice's gate, but are set here faithfully anyway since those stages consume them.
// ---------------------------------------------------------------------------------

/// Java WHITESPACE (StripAndStash.java:288): `\s+`, no flags. Has `\s`, no `\p{...}` ->
/// whole-wrap. Distinct from batch 1's `MULTI_SPACE` (`\s{2,}`, only 2+ runs collapse) —
/// this pattern ALSO normalises a single non-space whitespace char (tab, newline, …) to a
/// plain space, which `MULTI_SPACE` alone would leave untouched. Shared by
/// `strip_extinct_dagger` (step 24), `strip_sic_and_corrig` (step 27, both the
/// SIC_WITH_COMMENT inner-squish — replacement `""`, not `" "` — and the CORRIG collapse),
/// and `normalise_nom_note` (steps 29/30).
static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\s+)").unwrap());

/// Java's repeated `WHITESPACE.matcher(x).replaceAll(" ").trim()` idiom: collapse every
/// run of (ASCII) whitespace to a single space, then `java_trim`.
fn collapse_whitespace(s: &str) -> String {
    java_trim(&WHITESPACE.replace_all(s, " ")).to_string()
}

// ---- Step 20: stripCandidatus ----

/// Java CANDIDATUS_PREFIX (StripAndStash.java:198-199): `^["']?(?:Candidatus|Ca\.)\s+`,
/// `Pattern.CASE_INSENSITIVE`. Has `\s`, no `\p{...}`, no unescaped wildcard (only an
/// escaped `\.`) -> whole pattern ASCII-scoped (leading `^` left outside the wrap, same
/// convention as leaving a trailing `$` outside — anchors aren't `u`-sensitive either way).
static CANDIDATUS_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^(?-u:["']?(?:Candidatus|Ca\.)\s+)"#).unwrap());

/// A Candidatus name in quotes, the style of the IJSEM, with anything behind it: `'Candidatus
/// Liberibacter asiaticus' Jagoueix et al. 1994`.
static QUOTED_CANDIDATUS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^["'“”„‘’]((?:Candidatus|Ca\.)\s[^"“”„‘’]*?[\p{L}.])["'“”‘’](\s|,|$)"#).unwrap()
});

/// Drops both quotes of a [`QUOTED_CANDIDATUS`]. Java dropped the opening one only, and the other
/// went to the author, `'Jagoueix`, or kept a strain or `sp.` behind it from being seen.
fn unquote_candidatus(s: String) -> String {
    QUOTED_CANDIDATUS.replace(&s, "$1$2").into_owned()
}

/// Java `StripAndStash.stripCandidatus` (StripAndStash.java:963-973). A leading
/// "Candidatus "/"Ca. " prefix (optionally quoted, e.g. `"Candidatus Something`) marks a
/// provisional bacterial taxon name under the *Candidatus* category: stashes
/// `candidatus = true` and `code = BACTERIAL`, and strips the prefix — plus a trailing
/// quote character, if one is present, regardless of whether it matches the leading quote
/// (Java doesn't check for a match, just presence; ported literally) — from the working
/// string.
fn strip_candidatus(ctx: &mut ParseContext, s: String) -> String {
    if let Some(m) = CANDIDATUS_PREFIX.find(&s) {
        ctx.name.candidatus = true;
        ctx.name.code = Some(NomCode::Bacterial);
        let mut rest = s[m.end()..].to_string();
        if rest.ends_with('"') || rest.ends_with('\'') {
            rest.pop();
        }
        return rest;
    }
    s
}

// ---- Step 21: normaliseHortExPlaceholder ----

/// Java CV_EX (StripAndStash.java:332): `\bcv\.(?=\s+ex\s+)`, no flags (ASCII `\s`/`\b` in
/// Java). Trailing lookahead (not consumed, so the following " ex " text survives
/// untouched for a possible later match too) -> `fancy_regex`. `fancy_regex` has no ASCII
/// mode at all -> `\s` spelled out as the literal ASCII whitespace set; `\b` is left as
/// `fancy_regex`'s only option (Unicode word-boundary), the same forced, vanishingly-rare
/// divergence documented at `STRAIN_DESIGNATION` in batch 1.
static CV_EX: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"\bcv\.(?=[ \t\n\x0B\f\r]+ex[ \t\n\x0B\f\r]+)").unwrap());

/// Java HORT_EX (StripAndStash.java:308): `\bHort\.(?=\s+ex\s+)`, no flags — note the
/// literal capital "Hort" (NOT case-insensitive). Same fancy_regex/ASCII-whitespace
/// reasoning as `CV_EX`. Shared with `stripAuthorshipMarkers` (ported below as
/// `strip_authorship_markers`).
static HORT_EX: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"\bHort\.(?=[ \t\n\x0B\f\r]+ex[ \t\n\x0B\f\r]+)").unwrap());

/// Java HORTUS_EX (StripAndStash.java:309): `\bhortus[a]?\b(?=\s+ex\s+)`, no flags. Same
/// fancy_regex/ASCII-whitespace reasoning as `CV_EX`. Shared with `stripAuthorshipMarkers`
/// (ported below as `strip_authorship_markers`).
static HORTUS_EX: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"\bhortus[a]?\b(?=[ \t\n\x0B\f\r]+ex[ \t\n\x0B\f\r]+)").unwrap()
});

/// Java HT_MARKER (StripAndStash.java:333): `\bht\.`, no flags. Rust-only: the undotted "ht" as
/// a word of its own, "Adiantum sanctae ht" (#139), not the "ht" of a code ("ht-BGNA3").
static HT_MARKER: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"\bht\.|(?<=\s)ht(?=$|[\s;,])").unwrap());

/// Java `StripAndStash.normaliseHortExPlaceholder` (StripAndStash.java:975-988).
/// Working-string-only (no `ctx.name` mutation, no warnings): normalises every spelling
/// of the horticultural "ex" placeholder author — "cv. ex", "Hort. ex", "hortus(a) ex",
/// and the bare "ht." abbreviation — to the canonical lower-case "hort.", so the
/// downstream authorship parser recognises one consistent marker regardless of which
/// variant the source data used. Four SEQUENTIAL replacements, each against the
/// (possibly already-rewritten) result of the previous one.
fn normalise_hort_ex_placeholder(_ctx: &mut ParseContext, s: String) -> String {
    let s = fancy_replace_all(&CV_EX, &s, |_| "hort.".to_string());
    let s = fancy_replace_all(&HORT_EX, &s, |_| "hort.".to_string());
    let s = fancy_replace_all(&HORTUS_EX, &s, |_| "hort.".to_string());
    fancy_replace_all(&HT_MARKER, &s, |_| "hort.".to_string())
}

/// "manuscript" spelled out is the "ms" mark of a manuscript name, "Grove manuscript in Rattray,
/// 1890" (65 ChecklistBank names, #139): written as "ms" so every rule about the mark applies.
static MANUSCRIPT_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)manuscript(?-u:\b)").unwrap());

fn normalise_manuscript_word(_ctx: &mut ParseContext, s: String) -> String {
    MANUSCRIPT_WORD.replace_all(&s, "ms").into_owned()
}

/// A manuscript mark between the epithet and its author, "Enoplolindenius castronus ms Leclercq"
/// (#139): the author's manuscript name, the mark goes behind the author. Group 1 the name, 2 the
/// mark, 3 the authorship.
static MANUSCRIPT_BEFORE_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+(?:(?-u:\s+)\(\p{Lu}\p{Ll}+\))?(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+)+)(?-u:\s+)(ms\.?)(?-u:\s+)(\p{Lu}.*)$",
    )
    .unwrap()
});

/// [`MANUSCRIPT_BEFORE_AUTHOR`] opening a separately supplied authorship, "ms Leclercq".
static LEADING_MANUSCRIPT_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?-u:\s*)(ms\.?)(?-u:\s+)(\p{Lu}.*)$").unwrap());

fn move_leading_manuscript_marker(_ctx: &mut ParseContext, s: String) -> String {
    LEADING_MANUSCRIPT_MARKER
        .replace(&s, "${2} ${1}")
        .into_owned()
}

/// A manuscript mark in a bracket of its own after the author, "Valenciennes (MS) in Perrier,
/// 1869", "Plummer (ms.) , 1926" (#128): the bracket only sets the mark apart, which then reads as
/// one written without it ("Valenciennes MS in Perrier" is Valenciennes ex Perrier). Java read "MS"
/// as the initials of "M.S.Valenciennes". A bracketed "(ined.)" is filed as a note already. Group 1
/// the mark.
static BRACKETED_MANUSCRIPT_MARK_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*)\((?-u:\s*)((?:MS|Ms|ms|MSC|msc|unpubl|in(?-u:\s+)(?:litt(?:eris)?|prep(?:aration)?|sched(?:is)?|coll|herb|hort)|i\.(?-u:\s?)l)\.?)(?-u:\s*)\)")
        .unwrap()
});

/// "i.l." (in litteris) glued to the abbreviated author before it, "(Cheesm.i.l.)" (#150).
static GLUED_IN_LITTERIS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\p{Ll}\.)(i\.(?-u:\s?)l\.)").unwrap());

/// See [`BRACKETED_MANUSCRIPT_MARK_ONLY`] and [`GLUED_IN_LITTERIS`].
fn unbracket_manuscript_marker(_ctx: &mut ParseContext, s: String) -> String {
    let s = BRACKETED_MANUSCRIPT_MARK_ONLY.replace_all(&s, " ${1}");
    GLUED_IN_LITTERIS.replace_all(&s, "${1} ${2}").into_owned()
}

/// A "sine ref." (without reference) and its kin after an author, "(T.Anderson ex C.B.Clarke &
/// sine ref.) Bremek.", "(A. Gray, sine ref.) Wherry", "Elenkin, sine typo" (#149): how the name
/// was published, no author. Group 1 the note.
static SINE_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*[,&]?\s+|,)(sine(?-u:\s+)(?:ref|descr|diagn|typo?|loc|anno)(?-u:\b)\.?)")
        .unwrap()
});

/// Moves a [`SINE_NOTE`] into the nomenclatural note, once: sources repeat it in the separate
/// authorship.
fn strip_sine_note(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = SINE_NOTE.captures(&s) else {
        return s;
    };
    let note = collapse_whitespace(&caps[1]);
    if !ctx
        .name
        .nomenclatural_note
        .as_deref()
        .is_some_and(|existing| contains_words(existing, &note))
    {
        ctx.name.add_nomenclatural_note(&note);
    }
    let whole = caps.get(0).unwrap();
    format!("{}{}", &s[..whole.start()], &s[whole.end()..])
}

fn move_manuscript_marker_behind_author(s: String) -> String {
    MANUSCRIPT_BEFORE_AUTHOR
        .replace(&s, "${1} ${3} ${2}")
        .into_owned()
}

/// A Cultivar Group abbreviated or in brackets at the end: `(Queen Gp)`, `Queen Gp.`, `(Capitata
/// Group)`. Group 1 the group's epithet.
static CULTIVAR_GROUP_SPELLING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s+)(?:\((\p{Lu}\p{L}+(?:(?-u:\s+)\p{Lu}\p{L}+)*)(?-u:\s+)(?:Gp\.?|Group)\)|(\p{Lu}\p{L}+(?:(?-u:\s+)\p{Lu}\p{L}+)*)(?-u:\s+)Gp\.?)(?-u:\s*)$").unwrap()
});

/// A cultivar marker misspelt before a capitalised epithet: the plural `cvs.` (`Helianthus
/// tuberosus L., cvs. Baryshivskyi`), `cv.s.` and `cv. s.`, a doubled dot (`cv. . Sprengeri`) or no
/// space (`cv.Tigrovyi`). Group 1 the epithet's first letter.
static CULTIVAR_MARKER_SPELLING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s)(?:cvs\.?|cv\.(?-u:\s*)s\.|cv\.(?:(?-u:\s*)\.)+|cv\.)(?-u:\s*)(\p{Lu})")
        .unwrap()
});

/// A Cultivar Group in lower case behind a species, its marker after it in brackets or not
/// (`Oryza sativa (japonica cultivar-group)`, `Oryza sativa tropical japonica cultivar-group`) or
/// in front of it (`Cucumis sativus cv.-gr. pickling cucumber`). Group 1 the species, group 2 or 3
/// the group's epithet.
static LOWERCASE_CULTIVAR_GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)\p{Ll}[\p{Ll}\-]+)(?-u:\s+)(?:\(?(\p{Ll}+(?:(?-u:\s+)\p{Ll}+)*)(?-u:\s+)cultivar-group\)?|cv\.?-gr\.?(?-u:\s+)(\p{Ll}+(?:(?-u:\s+)\p{Ll}+)*))(?-u:\s*)$").unwrap()
});

/// A Cultivar Group with its marker in front, right after the species or an infraspecific name:
/// `Triticum aestivum group Aestivum L.` (#263 comment). Group 1 the name, group 2 the group's
/// epithet, capitalised words of letters only, group 3 the authorship, if any: an abbreviation or
/// a bracket. An author with a year (`group Shavrin 2019`), a code (`group Sff1`) or a phrase
/// running on in lower case (`group Nusa Tenggara Barat species`) does not match.
static GROUP_BEFORE_CULTIVAR_GROUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)\p{Ll}[\p{Ll}\-]+(?:(?-u:\s+)(?:subsp|ssp|var|convar)\.?(?-u:\s+)\p{Ll}[\p{Ll}\-]+)?)(?-u:\s+)[Gg]roup(?-u:\s+)(\p{Lu}\p{Ll}{2,}(?:(?-u:\s+)\p{Lu}\p{Ll}{2,})*)(?:(?-u:\s+)((?:\p{Lu}[\p{L}'\-]*\.|\().*))?(?-u:\s*)$").unwrap()
});

/// A cultivar epithet in lower case after its marker, of one or more words: `cv. tahiti`, `cv.
/// oreja de burro`. Group 1 the epithet.
static LOWERCASE_CULTIVAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:cv|cultivar)\.?(?-u:\s+)(\p{Ll}[\p{Ll}\-]+(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]*)*)")
        .unwrap()
});

/// A cultivar epithet written the ICNCP way, each word capitalised but for the little ones that
/// join them: `oreja de burro` -> `Oreja de Burro`.
fn cultivar_case(epithet: &str) -> String {
    epithet
        .split_whitespace()
        .enumerate()
        .map(|(i, w)| {
            let joining = matches!(
                w,
                "de" | "del"
                    | "des"
                    | "du"
                    | "da"
                    | "di"
                    | "la"
                    | "le"
                    | "les"
                    | "of"
                    | "the"
                    | "and"
                    | "van"
                    | "von"
                    | "y"
            );
            if i > 0 && joining {
                w.to_string()
            } else {
                let mut c = w.chars();
                c.next()
                    .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// TAXREF and older sources write a cultivar epithet in lower case, `Vanilla planifolia cv.
/// tahiti`, and a Cultivar Group abbreviated in brackets, `Ananas comosus (Queen Gp)`: the first
/// made `cv` the infraspecific epithet, the second a basionym author `Queen Gp` (#92). Both are
/// written the ICNCP way here, `cv. 'Tahiti'` and `Queen Group`, for the cultivar steps to read.
/// So are an unquoted capitalised epithet (`cv. Orfei`), a misspelt marker (`cvs.`, `cv.Orfei`) and
/// a Cultivar Group in lower case (`Oryza sativa (japonica cultivar-group)`, #118).
fn normalise_cultivar_spelling(_ctx: &mut ParseContext, s: String) -> String {
    let s = CULTIVAR_MARKER_SPELLING
        .replace_all(&s, " cv. $1")
        .into_owned();
    // `Triticum aestivum group Aestivum L.` -> `Triticum aestivum L. Aestivum Group`; not after the
    // word `species` (`Penstemon species group Bridgesiani`)
    let s = match GROUP_BEFORE_CULTIVAR_GROUP.captures(&s) {
        Some(caps) if !caps[1].ends_with(" species") => {
            let authorship = caps.get(3).map_or("", |m| java_trim(m.as_str()));
            if authorship.is_empty() {
                format!("{} {} Group", &caps[1], &caps[2])
            } else {
                format!("{} {authorship} {} Group", &caps[1], &caps[2])
            }
        }
        _ => s,
    };
    let s = match LOWERCASE_CULTIVAR_GROUP.captures(&s) {
        Some(caps) => {
            let group = caps.get(2).or(caps.get(3)).unwrap().as_str();
            format!("{} {} Group", &caps[1], cultivar_case(group))
        }
        None => s,
    };
    let s = match CULTIVAR_GROUP_SPELLING.captures(&s) {
        Some(caps) => {
            let group = caps.get(1).or(caps.get(2)).unwrap().as_str();
            format!("{} {group} Group", &s[..caps.get(0).unwrap().start()])
        }
        None => s,
    };
    let plain = |epithet: &str| {
        !epithet
            .split_whitespace()
            .any(|w| matches!(w, "ex" | "et" | "in" | "group"))
    };
    // only where the cultivar steps can take it: at the end, or before a plain or bracketed author;
    // an author's particle stays with the author ("cv. alba de Vries")
    let s = match LOWERCASE_CULTIVAR.captures(&s) {
        Some(caps) if plain(&caps[1]) => {
            let from = caps.get(1).unwrap().start();
            let mut words: Vec<(usize, &str)> = caps[1]
                .split_whitespace()
                .map(|w| (w.as_ptr() as usize - caps[1].as_ptr() as usize + from, w))
                .collect();
            while words.len() > 1 && words.last().is_some_and(|(_, w)| token::is_particle(w)) {
                words.pop();
            }
            let epithet = words.iter().map(|(_, w)| *w).collect::<Vec<_>>().join(" ");
            let after = words.last().map_or(from, |(at, w)| at + w.len());
            let rest = s[caps.get(1).unwrap().end()..].trim_start();
            if rest.is_empty() || rest.starts_with(|c: char| c.is_uppercase() || c == '(') {
                let whole = caps.get(0).unwrap();
                format!(
                    "{}cv. '{}'{}",
                    &s[..whole.start()],
                    cultivar_case(&epithet),
                    &s[after..]
                )
            } else {
                s
            }
        }
        _ => s,
    };
    if let Some(caps) = UNQUOTED_CULTIVAR.captures(&s) {
        if plain(&caps[1]) {
            let start = caps.get(0).unwrap().start();
            return format!("{} cv. '{}'", s[..start].trim_end_matches(','), &caps[1]);
        }
    }
    match UNQUOTED_CULTIVAR_BEFORE_AUTHOR.captures(&s) {
        Some(caps) if plain(&caps[1]) => {
            let start = caps.get(0).unwrap().start();
            format!(
                "{} cv. '{}'{}",
                s[..start].trim_end_matches(','),
                &caps[1],
                &caps[2]
            )
        }
        _ => s,
    }
}

/// A capitalised cultivar epithet without its quotes, to the end of the name: `Abies alba cv.
/// Orfei`, `Alcea rosea L., cv. Nigra`, `Triticum dicoccum cv. Large White Emmer`, `Saccharum
/// hybrid cultivar CP 96-1252`. Only words, so no author with an abbreviation dot, a bracket or an
/// ampersand is taken in, and no apostrophe, which the quoted cultivar could not hold. Group 1 the
/// epithet.
static UNQUOTED_CULTIVAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s+)(?:cv\.?|cultivar)(?-u:\s+)(\p{Lu}[\p{L}\p{N}\-]*(?:(?-u:\s+)[\p{L}\p{N}][\p{L}\p{N}\-]*)*)(?-u:\s*)$").unwrap()
});

/// An [`UNQUOTED_CULTIVAR`] followed by its author, who begins with initials: `Bambusa textilis cv.
/// Maculata L. C. Chia`, `Abutilon megapotamicum cv. Variegatum A.St.-Hil. & Naudin`. The first
/// initial ends the epithet. So do the botanists' one-word abbreviations of Linnaeus and de
/// Candolle, `L.` and `DC.`: `Abies alba cv. Orfei L.`, and a bracketed author: `Weigela praecox cv.
/// Floreal (Lemoine) L.H.Bailey`. Group 1 the epithet, group 2 the author.
static UNQUOTED_CULTIVAR_BEFORE_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s+)(?:cv\.?|cultivar)(?-u:\s+)(\p{Lu}[\p{L}\p{N}\-]*(?:(?-u:\s+)[\p{L}\p{N}][\p{L}\p{N}\-]*)*?)((?-u:\s+)(?:\p{Lu}\.(?-u:\s*)(?:\p{Lu}\.(?-u:\s*))*\p{Lu}\p{Ll}.*|(?:L|DC)\.(?:(?-u:\s).*)?|\((?-u:\s*)\p{L}.*))$").unwrap()
});

/// A cultivar marker with no epithet at the end of the name: `Acacia latifolia cv.`, `Rosa hybrid
/// cultivar`, `Rosa Hollandica, cv.`. Group 1 a `hybrid` in front of it.
static BARE_CULTIVAR_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r",?((?-u:\s+)hybrid)?(?-u:\s+)(?:cv\.?|cultivar)(?-u:\s*)$").unwrap()
});

/// A [`BARE_CULTIVAR_MARKER`] says the name is a cultivar whose epithet is not given: it is dropped
/// and stands in for a CULTIVAR rank the caller did not give, so the name becomes an indetermined
/// cultivar, like `Abies alba var.` is an indetermined variety. It was read as the epithet `cv` or
/// `cultivar`, or as an author (#118).
fn strip_bare_cultivar_marker(ctx: &mut ParseContext, s: String) -> String {
    if ctx.name.cultivar_epithet.is_some() {
        return s;
    }
    let Some(caps) = BARE_CULTIVAR_MARKER.captures(&s) else {
        return s;
    };
    // after an indet marker it is part of the phrase: `Rosa sp. cultivar`
    let mut end = caps.get(0).unwrap().start();
    if matches!(
        s[..end].split_whitespace().last(),
        Some("sp." | "sp" | "spp." | "spp")
    ) {
        return s;
    }
    // `hybrid` stands in for the species epithet unless there is one: `Rosa hybrid cultivar` is
    // read like `Rosa hybrid 'Peace'`, `Aspidistra mushaensis hybrid cultivar` as Aspidistra
    // mushaensis
    if let Some(hybrid) = caps.get(1) {
        let before = s[..hybrid.start()].trim();
        let before = before
            .strip_prefix("x ")
            .or_else(|| before.strip_prefix('×'))
            .unwrap_or(before)
            .trim();
        if !before.contains(char::is_whitespace) {
            end = hybrid.end();
        }
    }
    if ctx.requested_rank.is_none() {
        ctx.requested_rank = Some(Rank::Cultivar);
    }
    ctx.name.code = Some(NomCode::Cultivars);
    java_trim(&s[..end]).to_string()
}

// ---- Step 22: stripCultivarGroupGrex ----

/// Java CULTIVAR_GROUP_GREX (StripAndStash.java:200-202),
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode, ported verbatim.
static CULTIVAR_GROUP_GREX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\s+({GROUP_EPITHET})\s+(Group|grex|gx)\s*$")).unwrap());

/// The epithet of a Cultivar Group or grex: capitalised words, and the little ones that join them,
/// `Darkest of All`.
const GROUP_EPITHET: &str =
    r"\p{Lu}\p{L}+(?:\s+(?:(?:of|the|de|du|des|la|le|and)\s+){0,2}\p{Lu}\p{L}+)*";

/// A Cultivar Group or grex, in brackets or not, before the epithet of a cultivar or a Group that
/// belongs to it: `Dracaena fragrans (Deremensis Group) 'Christianne'` (ICNCP Art. 15.3),
/// `Cymbidium Alexanderi gx 'Westonbirt'` (Art. 16.1). Group 1 the Group or grex.
static GROUP_BEFORE_CULTIVAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\s+(?:\(\s*({GROUP_EPITHET}\s+(?:Group|Gp\.?|grex|gx))\s*\)|({GROUP_EPITHET}\s+(?:Group|Gp\.?|grex|gx)))$"
    ))
    .unwrap()
});

/// Takes a [`GROUP_BEFORE_CULTIVAR`] off the end of `name`. There is one cultivar epithet, and the
/// cultivar is the name; its Group was the author of the species.
fn drop_group_of_cultivar(ctx: &mut ParseContext, name: String) -> String {
    let Some(caps) = GROUP_BEFORE_CULTIVAR.captures(&name) else {
        return name;
    };
    let group = caps.get(1).or(caps.get(2)).unwrap().as_str();
    ctx.name
        .add_warning(&format!("{}{group}", warnings::REMOVED_PREFIX));
    name[..caps.get(0).unwrap().start()].to_string()
}

/// The start of a note or an annotation behind a cultivar or Group: `(nom. nud.)`, `auct.`, `hort.`,
/// `[sic]`, `in press`, `ined.`, `†`, `non Mill.`
const NOTE_AFTER_CULTIVAR: &str = concat!(
    r"(?:\s*[,;])?\s+(?:[(\[]\s*)?(?:(?:nom|nomen|comb|orth|auctt?|hort|ined|sensu|non|nec|sic|corrig|unpubl|unpublished)",
    r"(?:[.\s)\]].*)?|in\s+press\b.*|s\.\s?(?:l|str|s)\..*|†.*)$"
);

/// A Cultivar Group or grex before a note, see [`NOTE_AFTER_CULTIVAR`]. Group 1 the name up to the
/// marker, group 2 the note.
static CULTIVAR_GROUP_WITH_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(.*\s{GROUP_EPITHET}\s+(?:Group|grex|gx))({NOTE_AFTER_CULTIVAR})"
    ))
    .unwrap()
});

/// A quoted cultivar epithet before a note, see [`NOTE_AFTER_CULTIVAR`]. Group 1 the name with the
/// epithet, group 2 the note.
static CULTIVAR_WITH_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"^(\p{{Lu}}.*?\s(?:'\p{{Lu}}[^'"]*'|"\p{{Lu}}[^'"]*"))({NOTE_AFTER_CULTIVAR})"#
    ))
    .unwrap()
});

/// A name (group 1) and its author (group 2), a basionym's bracket included.
static NAME_AND_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\p{Lu}\p{Ll}+(?:\s+(?:[×x]\s?)?\p{Ll}[\p{Ll}\-]+)*)\s+(\(?\s*\p{Lu}[^\s\p{Lu}]*[\p{Ll}.].*)$",
    )
    .unwrap()
});

/// The author in front of a cultivar epithet taken off is the species': the step at the end of the
/// parse that says so for `Rosa alba L. 'Rosea'` looks for the epithet at the end of the name.
fn stash_species_author(ctx: &mut ParseContext, name: String) -> String {
    match NAME_AND_AUTHOR.captures(&name) {
        Some(caps) if ctx.name.cultivar_epithet.is_some() => {
            ctx.pending_specific_author = Some(java_trim(&caps[2]).to_string());
            caps[1].to_string()
        }
        _ => name,
    }
}

/// A Cultivar Group before a bracketed author, `Brassica oleracea Capitata Group (L.) DC.` Group 1
/// the name, group 2 the Group, group 3 the authorship.
static CULTIVAR_GROUP_BEFORE_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^(\p{{Lu}}\p{{Ll}}+\s+\p{{Ll}}[\p{{Ll}}\-]+)\s+({GROUP_EPITHET}\s+Group)\s+(\(\s*\p{{Lu}}[^()]*\)(?:\s*\p{{Lu}}.*)?)$"
    ))
    .unwrap()
});

/// Java `StripAndStash.stripCultivarGroupGrex` (StripAndStash.java:990-1002). A trailing
/// "... CapWord(s) (Group|grex|gx)" names a Cultivar Group or grex rather than a single
/// cultivar: the capitalised epithet sequence becomes `cultivarEpithet`, `code` is pinned
/// to CULTIVARS, and `rank` to CULTIVAR_GROUP for the exact (case-sensitive) literal
/// "Group" or GREX for either "grex" or "gx" — matching Java's `"Group".equals(...)`
/// ternary, which folds every OTHER alternative the pattern can capture to GREX.
fn strip_cultivar_group_grex(ctx: &mut ParseContext, s: String) -> String {
    // the note goes on to its own step
    if let Some(caps) = CULTIVAR_GROUP_WITH_NOTE.captures(&s) {
        let (name, note) = (caps[1].to_string(), caps[2].to_string());
        let name = strip_cultivar_group_grex(ctx, name);
        return stash_species_author(ctx, name) + &note;
    }
    let s = match CULTIVAR_GROUP_BEFORE_BRACKET.captures(&s) {
        Some(caps) => format!("{} {} {}", &caps[1], &caps[3], &caps[2]),
        None => s,
    };
    if let Some(caps) = CULTIVAR_GROUP_GREX.captures(&s) {
        ctx.name.cultivar_epithet = Some(java_trim(caps.get(1).unwrap().as_str()).to_string());
        ctx.name.code = Some(NomCode::Cultivars);
        ctx.name.rank = if caps.get(2).unwrap().as_str() == "Group" {
            Rank::CultivarGroup
        } else {
            Rank::Grex
        };
        let name = java_trim(&s[..caps.get(0).unwrap().start()]).to_string();
        return drop_group_of_cultivar(ctx, name);
    }
    s
}

// ---- Step 23: stripQuotedCultivar ----

/// Java QUOTED_CULTIVAR_END (StripAndStash.java:203-204):
/// `\s+(cv\.?\s+)?(['"])([^'"]+)\2\s*$`, no flags (ASCII `\s` in Java). BACKREFERENCE
/// (`\2`, the closing quote must match the opening one) -> `fancy_regex`. `[^'"]` is a
/// NEGATED custom class; Java's `UNICODE_CHARACTER_CLASS` flag never governs a
/// literal/custom class anyway, and `fancy_regex` (always Unicode text, no byte/ASCII
/// mode) has no analogous "matches invalid UTF-8" restriction to worry about here either
/// way. `fancy_regex` has no ASCII mode for `\s` -> spelled out as the literal ASCII
/// whitespace set. Group 1 = optional "cv. " prefix, group 2 = quote char, group 3 =
/// cultivar epithet content. A comma may be left behind it, of an authorship in its own column.
static QUOTED_CULTIVAR_END: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r#"[ \t\n\x0B\f\r]+(cv\.?[ \t\n\x0B\f\r]+)?(['"])((?:[^'"]|(?<=\p{L})'(?=\p{L}|['" \t\n\x0B\f\r]))+)\2[ \t\n\x0B\f\r]*,?$"#)
        .unwrap()
});

/// Java RANK_MARKER_SUFFIX (StripAndStash.java:336-337):
/// `.*\b(?:sp|spec|subsp|ssp|var|form|f)\.?$`, no flags, called via `.matches()`.
/// RESTRUCTURED: under `.matches()` the leading `.*` imposes no real constraint (it can
/// always stretch to cover whatever precedes the `$`-anchored suffix), so an unanchored
/// `is_match` on the suffix alone is existence-equivalent — the same class of
/// restructuring as the `.*CORE.*` -> `CORE` cases elsewhere in this file, just one-sided.
/// Has `\b`, no `\p{...}`, and (after dropping the leading `.*`) no remaining unescaped
/// wildcard -> whole-wrap (`$` left outside per convention).
static RANK_MARKER_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b(?:sp|spec|subsp|ssp|var|form|f)\.?)$").unwrap());

/// Java QUOTED_CULTIVAR_MID (StripAndStash.java:205-207):
/// `\s+(?:cv\.?\s+)?(['"])([^'"]+)\1(\s+[\p{Lu}].*)$`, `Pattern.UNICODE_CHARACTER_CLASS`
/// -> keep default Unicode `\s` (fancy_regex's own default, so no ASCII spelling-out
/// needed here, unlike `QUOTED_CULTIVAR_END`). BACKREFERENCE (`\1`) -> `fancy_regex`.
/// Group 1 = quote char, group 2 = cultivar epithet content, group 3 = the trailing
/// author span (kept verbatim for splicing back onto the name part). Rust-only: the author may
/// start with a particle behind a capitalised epithet ("Acer saccharinum L. cv. 'Asplenifolium' de
/// Bie"), groups 4 to 6 then; a quoted lower-case word before one is no cultivar (`Haplochromis
/// "black" van Oijen, 1982`, a fish). Behind an explicit `cv.` it may be a bracketed basionym
/// author (`Cyathea cooperi cv. 'Highland Lace' (Hook. ex F.Muell.) Domin`), groups 7 to 9, and
/// behind a capitalised epithet in single quotes one with the author of the combination: `Weigela
/// praecox 'Floreal' (Lemoine) L.H.Bailey`, groups 10 to 12.
static QUOTED_CULTIVAR_MID: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(concat!(
        r#"\s+(?:cv\.?\s+)?(['"])((?:[^'"]|(?<=\p{L})'(?=\p{L}|['"]))+)\1(\s+[\p{Lu}].*)$"#,
        r#"|\s+(?:cv\.?\s+)?(['"])(\p{Lu}(?:[^'"]|(?<=\p{L})'(?=\p{L}|['"]))*)\4(\s+(?:(?:de|den|der|van|von|du|da|dos|la|le|ten|ter|zu|zur)\s+){1,2}[\p{Lu}].*)$"#,
        r#"|\s+cv\.?\s+(['"])((?:[^'"]|(?<=\p{L})'(?=\p{L}|['"]))+)\7(\s+\(.*)$"#,
        r#"|\s+(')(\p{Lu}(?:[^'"]|(?<=\p{L})'(?=\p{L}|'))*)\10(\s+\(\s*\p{Lu}[^()]*\)\s*\p{Lu}.*)$"#,
    ))
    .unwrap()
});

/// Java AUTHOR_START (StripAndStash.java:283-285):
/// `^([\p{Lu}][\p{Ll}]+(?:\s+[\p{Ll}]+)?)\s+([\p{Lu}][\p{L}.]+.*)$`,
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode, ported verbatim (no
/// backreference, no lookaround -> plain `regex` crate). Rust-only: the epithet may carry a
/// hybrid sign ("Symphoricarpos x chenaultii Rehder cv. 'Erect' Door. ex Koppeschaar").
static AUTHOR_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([\p{Lu}][\p{Ll}]+(?:\s+(?:[×x]\s?)?[\p{Ll}]+)?)\s+([\p{Lu}][\p{L}.]+.*)$")
        .unwrap()
});

/// Java `StripAndStash.findAuthorStart` (StripAndStash.java:1650-1657): the byte offset of
/// group 2 (the author span) within a "Genus[ species] Author..." prefix, or `None` when
/// the prefix doesn't have that shape (Java: `int`, -1 sentinel). The pattern's own `^…$`
/// anchors make `.captures()` here equivalent to Java's `.matches()`. Shared, in Java
/// itself, by TWO call sites: `stripQuotedCultivar` (this batch, 2b, StripAndStash.java:
/// 1035) and `stashPhraseName` (step 55, batch 2e, StripAndStash.java:1609) — ported once
/// here and reused by both, matching Java's own one-method-two-callers shape.
fn find_author_start(prefix: &str) -> Option<usize> {
    AUTHOR_START
        .captures(prefix)
        .map(|caps| caps.get(2).unwrap().start())
}

/// Java QUOTED_CULTIVAR_OPEN (StripAndStash.java:217-219):
/// `\s+(cv\.?\s+)?(['"])(\p{Ll}[\p{Ll} ]*)\s*$`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode. No backreference (this is the UNCLOSED-quote fallback: content runs to
/// end of string, no closing quote required) and no lookaround -> plain `regex` crate.
/// Group 1 = optional "cv. " prefix, group 2 = quote char, group 3 = epithet content
/// (lowercase letters/spaces only, so this never swallows a capitalised or
/// punctuation-carrying apostrophe-author).
static QUOTED_CULTIVAR_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\s+(cv\.?\s+)?(['"])(\p{Ll}[\p{Ll} ]*)\s*$"#).unwrap());

/// Java TRAILING_CV (StripAndStash.java:334): `\s+cv\.?\s*$`, no flags. Has `\s` (x2), no
/// `\p{...}`, no unescaped wildcard -> whole-wrap (`$` left outside).
static TRAILING_CV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\s+cv\.?\s*)$").unwrap());

/// Java CV_MARKER (StripAndStash.java:335): `\s+cv\.?(?=\s|$)`, no flags (ASCII `\s`).
/// Trailing lookahead (boundary not consumed) -> `fancy_regex`, ASCII whitespace spelled
/// out (no ASCII mode in `fancy_regex`).
static CV_MARKER: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"[ \t\n\x0B\f\r]+cv\.?(?=[ \t\n\x0B\f\r]|$)").unwrap());

/// An upper-case "CF"/"AFF" qualifier after the genus or an epithet, before an epithet or the end:
/// "Diodora dorsata CF", "Diodora CF dorsata". Group 1 = the name before it, 2 = the qualifier, 3 =
/// what follows.
static SHOUTED_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?:\s+\p{Ll}+)?\s+)(CF|AFF)\.?(\s+\p{Ll}.*|\s*)$").unwrap()
});

/// `c.f.` written with two dots for cf., in lower case before an epithet: `Dracaena c.f.
/// afromontana Mildbr` (#246). The `c` became the epithet. Or `conf.` and `cfr.`, which the Latin
/// "confer" is abbreviated to as well: `Quercus conf. robur` was a convariety. Not the initials of an author: `C.F.
/// Liang`.
static SPELT_OUT_CF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|(?-u:\s))(?:c\.(?-u:\s?)f\.|conf\.|cfr\.?)((?-u:\s+)\p{Ll})").unwrap()
});

/// See [`SPELT_OUT_CF`].
fn normalise_spelt_out_markers(s: String) -> String {
    SPELT_OUT_CF.replace_all(&s, "${1}cf.${2}").into_owned()
}

/// Lower-cases a [`SHOUTED_QUALIFIER`], which was read as an author "Cf" — not after an indet marker,
/// where it is a strain code ("Bacillus sp. CF"), nor among authors' initials ("Dubois, CF 1839").
fn lower_shouted_qualifier(s: String) -> String {
    match SHOUTED_QUALIFIER.captures(&s) {
        Some(c)
            if !c[1]
                .split_whitespace()
                .any(|w| matches!(w, "sp" | "spp" | "spec")) =>
        {
            format!("{}{}.{}", &c[1], c[2].to_lowercase(), &c[3])
        }
        _ => s,
    }
}

/// An infraspecific rank marker with "n." (nova) before its epithet: "Acidalia remutaria ab. n.
/// undularia", "Abies alba var. n. alpina". Group 1 = the marker, group 2 = the epithet.
static RANK_NOVA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s(ab|var|f|forma|subsp|ssp|morpha)\.\s+n\.\s+(\p{Ll}{3,})(\s|$)").unwrap()
});

/// Moves a [`RANK_NOVA`]'s "n." into the nomenclatural note as "ab. n."; Java read "n" as the
/// epithet and the real one as an author.
fn strip_rank_nova(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = RANK_NOVA.captures(&s) else {
        return s;
    };
    ctx.name
        .add_nomenclatural_note(&format!("{}. n.", &caps[1]));
    RANK_NOVA.replace(&s, " $1. $2$3").into_owned()
}

/// A double-quoted author between the epithet and the authorship (`Verpericola megasoma "Dall"
/// Pils.`, `Vespa anglica "Leach" Sm., 1843`, `Limea bengalensis "Stuardo, 1968" Huber, 2010`):
/// group 1 = the name, group 2 = the quoted author, group 3 = its year, group 4 = the authorship.
static QUOTED_ATTRIBUTED_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^(\p{Lu}\p{Ll}+(?:\s+\(\p{Lu}\p{Ll}+\))?\s+\p{Ll}[\p{Ll}-]+(?:\s+\p{Ll}[\p{Ll}-]+)?)\s+"+(\p{Lu}[\p{L}.'\-]*(?:\s\p{Lu}[\p{L}.'\-]*)?)(,?\s+\d{4})?"\s+(\p{Lu}.*)$"#,
    )
    .unwrap()
});

/// The [`QUOTED_ATTRIBUTED_AUTHOR`] is the author of the manuscript name, the one after it
/// published it, as malacologists write it — no cultivar, which Java made it ("a land snail").
/// Rewritten as the "Dall MS, Pils." that the authorship parser reads as the ex citation of a
/// manuscript name. Its own year goes; the name's is the publishing author's. Not after an indet
/// marker ('Phytophthora species "Tokoroa" McAlonan' is a provisional name).
fn strip_quoted_attributed_author(s: String) -> String {
    let Some(caps) = QUOTED_ATTRIBUTED_AUTHOR.captures(&s) else {
        return s;
    };
    let last = caps[1].split_whitespace().last().unwrap_or_default();
    if matches!(last, "sp" | "spp" | "species" | "spec") {
        return s;
    }
    format!("{} {} MS, {}", &caps[1], &caps[2], &caps[4])
}

/// [`QUOTED_ATTRIBUTED_AUTHOR`] leading a separately supplied authorship (`"Dall" Pils.`).
static AUTHORSHIP_QUOTED_ATTRIBUTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^"+(\p{Lu}[\p{L}.'\-]*(?:\s\p{Lu}[\p{L}.'\-]*)?)(?:,?\s+\d{4})?"\s+(\p{Lu}.*)$"#)
        .unwrap()
});

/// Java `StripAndStash.stripQuotedCultivar` (StripAndStash.java:1004-1068). A quoted
/// cultivar epithet — " 'Name'" / " \"Name\"", optionally preceded by an explicit "cv."
/// marker — becomes `cultivarEpithet` (`code = CULTIVARS`, `rank = CULTIVAR`). Three
/// shapes, tried in order (an `if`/else-if/else-if chain in Java; ported here as
/// sequential checks with early returns for the first two):
///   1. **At end of input** (`QUOTED_CULTIVAR_END`): "Acer campestre 'Elsrijk'" ->
///      cultivarEpithet "Elsrijk". Skipped when the quote is immediately preceded by a
///      bare rank marker with no explicit "cv." (`RANK_MARKER_SUFFIX` on the trimmed
///      preceding text) — that shape is a phrase name, not a cultivar.
///   2. **Mid-string, followed by an author span** (`QUOTED_CULTIVAR_MID`, tried only
///      when shape 1 didn't apply): "Acer campestre L. cv. 'Elsrijk' Broerse" ->
///      cultivarEpithet "Elsrijk", author "Broerse". Any species author preceding the
///      epithet is split off via `find_author_start` and stashed as
///      `ctx.pending_specific_author` (e.g. the "L." above) rather than left attached to
///      the binomial.
///   3. **Unclosed trailing quote** (`QUOTED_CULTIVAR_OPEN`, tried only when shapes 1 and
///      2 didn't apply): " 'albino" (opening quote, no closing one — common in
///      aquarium/horticultural trade lists), same rank-marker-prefix guard as shape 1.
///
/// All three spot-checked against the Java CLI oracle's `cultivarEpithet`/`rank`/`code`/
/// `specificAuthorship` output shape.
/// A quoted epithet followed by a note of a new or unpublished species, bracketed, its bracket left
/// open, or bare: `Lepidobolus 'quadratus' (sp. nov. ined.`, `Lepidobolus 'quadratus' ms.` (#231).
/// Groups: the genus, the epithet, the note.
static QUOTED_MANUSCRIPT_EPITHET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^(\p{Lu}\p{Ll}+)(?-u:\s+)['‘’"]([\p{Ll}\-]+)['‘’"](?-u:\s+)\(?((?i:(?:sp|spec)\.?(?-u:\s*)nov\.?(?:,?(?-u:\s*)ined\.?)?|ined\.?|mss?\.?|msc\.?))\)?(?-u:\s*)$"#,
    )
    .unwrap()
});

/// Rust-only: the quotes of an epithet that is not yet published, see [`QUOTED_MANUSCRIPT_EPITHET`],
/// mark a manuscript name, no cultivar: `Lepidobolus 'quadratus' (sp. nov. ined.` reads as
/// `Lepidobolus quadratus sp. nov. ined.`, the species `quadratus` with that note and the
/// manuscript flag. The quoted word with the note became an author ("'quadratus' sp.nov.").
fn unquote_manuscript_epithet(s: String) -> String {
    match QUOTED_MANUSCRIPT_EPITHET.captures(&s) {
        Some(caps) => format!("{} {} {}", &caps[1], &caps[2], &caps[3]),
        None => s,
    }
}

/// A cultivar given twice, once as the epithet of a variety: `Sedum spectabile Boreau var.
/// 'Herbstfreude' 'Herbstfreude'`. Group 1 is the species, groups 2 and 3 the epithets.
static CULTIVAR_TWICE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\S)(?-u:\s+)(?:subsp|ssp|var|f|cv)\.?(?-u:\s+)('.+')(?-u:\s+)('.+')$").unwrap()
});

fn same_letters(a: &str, b: &str) -> bool {
    a.chars()
        .filter(|c| c.is_alphanumeric())
        .eq(b.chars().filter(|c| c.is_alphanumeric()))
}

fn strip_quoted_cultivar(ctx: &mut ParseContext, mut s: String) -> String {
    // or three times: "Rudbeckia laciniata L. subsp. 'Herbstsonne' var. 'Herbstsonne' 'Herbstsonne'"
    while let Some(once) = CULTIVAR_TWICE
        .captures(&s)
        .filter(|caps| same_letters(&caps[2], &caps[3]))
        .map(|caps| format!("{} {}", &caps[1], &caps[3]))
    {
        s = once;
    }
    // the note goes on to its own step; without this the cultivar was read as an author
    if let Some(caps) = CULTIVAR_WITH_NOTE.captures(&s) {
        let (name, note) = (caps[1].to_string(), caps[2].to_string());
        let name = strip_quoted_cultivar(ctx, name);
        return stash_species_author(ctx, name) + &note;
    }
    let cm = QUOTED_CULTIVAR_END.captures(&s).ok().flatten();
    let cm_found = cm.is_some();
    let has_cv_marker = cm.as_ref().is_some_and(|c| c.get(1).is_some());
    let preceding = cm
        .as_ref()
        .map(|c| java_trim(&s[..c.get(0).unwrap().start()]).to_string());
    let is_rank_marker_prefix = !has_cv_marker
        && preceding
            .as_deref()
            .is_some_and(|p| RANK_MARKER_SUFFIX.is_match(p));
    if cm_found && !is_rank_marker_prefix {
        let caps = cm.unwrap();
        let match_start = caps.get(0).unwrap().start();
        let epithet = java_trim(caps.get(3).unwrap().as_str()).to_string();
        ctx.name.cultivar_epithet = Some(epithet);
        ctx.name.code = Some(NomCode::Cultivars);
        ctx.name.rank = Rank::Cultivar;
        s = java_trim(&s[..match_start]).to_string();
        s = java_trim(&TRAILING_CV.replace_all(&s, "")).to_string();
        return drop_group_of_cultivar(ctx, s);
    }

    if let Some(caps) = QUOTED_CULTIVAR_MID.captures(&s).ok().flatten() {
        let match_start = caps.get(0).unwrap().start();
        let group = |k: usize| {
            (0..4)
                .find_map(|alternative| caps.get(k + 3 * alternative))
                .unwrap()
                .as_str()
        };
        let epithet = java_trim(group(2)).to_string();
        let tail = group(3).to_string();
        let prefix = drop_group_of_cultivar(ctx, java_trim(&s[..match_start]).to_string());
        ctx.name.cultivar_epithet = Some(epithet);
        ctx.name.code = Some(NomCode::Cultivars);
        ctx.name.rank = Rank::Cultivar;
        let name_part = match find_author_start(&prefix) {
            Some(author_start) if author_start > 0 => {
                ctx.pending_specific_author = Some(java_trim(&prefix[author_start..]).to_string());
                java_trim(&prefix[..author_start]).to_string()
            }
            _ => prefix,
        };
        s = java_trim(&format!("{name_part}{tail}")).to_string();
        s = java_trim(&fancy_replace_all(&CV_MARKER, &s, |_| String::new())).to_string();
        return s;
    }

    if let Some(caps) = QUOTED_CULTIVAR_OPEN.captures(&s) {
        let has_cv = caps.get(1).is_some();
        let match_start = caps.get(0).unwrap().start();
        let epithet = java_trim(caps.get(3).unwrap().as_str()).to_string();
        let preceding_open = java_trim(&s[..match_start]).to_string();
        let is_rank_prefix = !has_cv && RANK_MARKER_SUFFIX.is_match(&preceding_open);
        if !is_rank_prefix {
            ctx.name.cultivar_epithet = Some(epithet);
            ctx.name.code = Some(NomCode::Cultivars);
            ctx.name.rank = Rank::Cultivar;
            s = java_trim(&s[..match_start]).to_string();
            s = java_trim(&TRAILING_CV.replace_all(&s, "")).to_string();
        }
    }
    s
}

// ---- Step 24: stripExtinctDagger ----

/// Java DAGGER (StripAndStash.java:330): `[†✝]`, no flags. A custom class holding
/// non-ASCII literals — Java's `UNICODE_CHARACTER_CLASS` flag never governs a
/// literal/custom class anyway (only predefined shorthand classes), and a non-ASCII
/// literal inside a `regex` crate `(?-u:…)` group is a hard parse error regardless (see
/// `IMPRINT_YEAR_QUOTED` in batch 1) — no shorthand atoms to scope here either, so this
/// ports verbatim with no scoping at all.
static DAGGER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[†✝]").unwrap());

/// Java `StripAndStash.stripExtinctDagger` (StripAndStash.java:1070-1077). An extinction
/// dagger ("†" or "✝") anywhere in the string — possibly more than one — marks the taxon
/// extinct; ALL occurrences are stripped (replaced by a space, then whitespace
/// collapsed+trimmed, so e.g. "Foo †bar" doesn't leave a glued "Foobar").
fn strip_extinct_dagger(ctx: &mut ParseContext, s: String) -> String {
    if s.contains('†') || s.contains('✝') {
        ctx.name.extinct = true;
        let no_dagger = DAGGER.replace_all(&s, " ");
        return collapse_whitespace(&no_dagger);
    }
    s
}

// ---- Step 25: stripTinfrMarker ----

/// Java TINFR_MARKER (StripAndStash.java:331): `\b[tT]\.?\s*infr\.?\s+`, no flags. Has
/// `\b`/`\s` (x2), no `\p{...}`, no unescaped wildcard (dots are escaped) -> whole-wrap.
static TINFR_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b[tT]\.?\s*infr\.?\s+)").unwrap());

/// Java `StripAndStash.stripTinfrMarker` (StripAndStash.java:1079-1087). The Hieracium
/// "t.infr." infraspecific-epithet notation (e.g. "Hieracium alpinum t.infr. foobarum")
/// is stripped so downstream tokenisation sees a plain space-separated word run instead
/// of the marker — spot-checked against the Java CLI oracle: with a genus+species BEFORE
/// the marker, the trailing word is later read as a rankless `INFRASPECIFIC_NAME`
/// epithet ("Hieracium alpinum t.infr. foobarum" -> infraspecificEpithet "foobarum");
/// with only a bare genus before it, the trailing word instead reads as an ordinary
/// specific epithet ("Hieracium t.infr. foobarum" -> specificEpithet "foobarum") — this
/// step itself does neither classification, it only removes the marker text.
fn strip_tinfr_marker(_ctx: &mut ParseContext, s: String) -> String {
    if s.contains("infr") {
        return TINFR_MARKER.replace_all(&s, "").into_owned();
    }
    s
}

// ---- Step 26: stripDoubtfulGenusBrackets ----

/// Java DOUBTFUL_GENUS_BRACKET (StripAndStash.java:220-222):
/// `^\[\s*([\p{Lu}][\p{L}\-]+)\s*\](\s|$)`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode, ported verbatim.
static DOUBTFUL_GENUS_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[\s*([\p{Lu}][\p{L}\-]+)\s*\](\s|$)").unwrap());

/// Java `StripAndStash.stripDoubtfulGenusBrackets` (StripAndStash.java:1089-1099). A
/// leading bracketed genus ("[Acontia] chia ..." or just "[Dexia]") marks the genus
/// assignment as doubtful — the source questions whether the specimen truly belongs to
/// that genus. Drops the brackets (keeping the genus text and the single separator
/// char/end-of-string that followed them), flags doubtful + `DOUBTFUL_GENUS`.
fn strip_doubtful_genus_brackets(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = DOUBTFUL_GENUS_BRACKET.captures(&s) {
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::DOUBTFUL_GENUS);
        let whole = caps.get(0).unwrap();
        let g1 = caps.get(1).unwrap().as_str();
        let g2 = caps.get(2).unwrap().as_str();
        return java_trim(&format!("{g1}{g2}{}", &s[whole.end()..])).to_string();
    }
    s
}

// ---- Step 27: stripSicAndCorrig ----

/// Java SIC_WITH_COMMENT (StripAndStash.java:32-33): `\s*[\(\[]\s*sic\s*,([^)\]]+)[\)\]]`,
/// no flags. `[^)\]]` is a NEGATED custom class -> must stay OUTSIDE any `(?-u:…)` (a
/// negated class in byte/ASCII mode could match a stray continuation byte of a multi-byte
/// UTF-8 sequence, rejected by `regex-syntax` as "pattern can match invalid UTF-8" — the
/// `SEROVAR_PAREN` precedent from batch 1) -> atom-only `\s` scoping, not the whole-wrap
/// this port's rule would otherwise prefer. No backreference, no lookaround -> plain
/// `regex` crate.
static SIC_WITH_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s*)[(\[](?-u:\s*)sic(?-u:\s*)[,;]([^)\]]+)[)\]]").unwrap());

/// Java SIC (StripAndStash.java:29-30): `\s*[\(\[]\s*sic\s*!?\s*[)\]]`, no flags. Has `\s`
/// (x4), no `\p{...}`, no unescaped wildcard, and the custom classes `[(\[]`/`[)\]]` are
/// POSITIVE (list specific ASCII literals, not negated) so they're safe inside a
/// `(?-u:…)` group (unlike `SIC_WITH_COMMENT`'s negated class above) -> whole-pattern
/// ASCII-scope. Rust-only: a dot after "sic" ("[sic.]"), and a bare "sic." closing the string
/// after a year or an abbreviated author ("AANDRES, 1881 sic.", not "subsp. sic") — group 1 keeps
/// what it follows.
static SIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\s*[(\[]\s*sic\.?\s*!?\s*[)\]])|(\d|\p{Lu}\p{L}*\.)(?-u:\s*)sic\.?!?(?-u:\s*)$",
    )
    .unwrap()
});

/// Java CORRIG (StripAndStash.java:35-36):
/// `\s*[\(\[]\s*corrig\.?\s*[\)\]]|(?<=\s)corrig\.?(?=\s|$)`, no flags. The bracketed
/// alternative alone needs no lookaround, but it's OR'd with a bare alternative using
/// BOTH a lookbehind and a lookahead -> the whole pattern needs `fancy_regex`. No ASCII
/// mode in `fancy_regex` -> `\s` spelled out as the literal ASCII whitespace set. Same
/// pattern text as the Phase 0 spike (`regexes::CORRIG_FANCY`) that first identified the
/// call-site harness below — re-defined here (rather than imported) to stay
/// self-contained like every other pattern in this file, and because `regexes::SIC`/
/// `CORRIG` are NOT ASCII-scoped per this port's flag rule (they predate it), so reusing
/// them directly would introduce a `\s`-scope divergence from Java.
/// Rust-only: before a comma too ("Smith corrig., 1900"), and glued to the next author
/// ("corrig.Yoon et al. 2001").
static CORRIG: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r"[ \t\n\x0B\f\r]*[(\[][ \t\n\x0B\f\r]*corrig\.?[ \t\n\x0B\f\r]*[)\]]|(?<=[ \t\n\x0B\f\r])corrig\.?(?=[ \t\n\x0B\f\r,]|$)|(?<=[ \t\n\x0B\f\r])corrig\.(?=\p{Lu})",
    )
    .unwrap()
});

/// `s` without the [`SIC`] match, keeping the year digit or dot a trailing bare "sic." follows.
fn remove_sic(s: &str, caps: &crate::rx::Captures<'_>) -> String {
    let whole = caps.get(0).unwrap();
    let kept = caps.get(1).map_or("", |m| m.as_str());
    format!("{}{kept}{}", &s[..whole.start()], &s[whole.end()..])
}

/// Java `StripAndStash.stripSicAndCorrig` (StripAndStash.java:1101-1124). Three
/// SEQUENTIAL checks (not else-if — each runs against the possibly-already-updated `s`,
/// and a later one can overwrite an earlier one's flag if the input somehow carries both):
///   1. `[sic, comment]` / `(sic, comment)` -> `originalSpelling = true`; the inner
///      comment (trimmed, then had ALL internal whitespace removed — not just collapsed —
///      matching Java's `WHITESPACE.replaceAll("")`, replacement `""` not `" "`) is
///      parked in `ctx.pending_unparsed` as `"(sic,<comment>)"`.
///   2. Plain `[sic]` / `(sic)` / `[sic!]` (no inner comma) -> `originalSpelling = true`.
///   3. `corrig.` / `(corrig.)` / `[corrig.]` -> `originalSpelling = false`. Applied with
///      the Java call-site harness (StripAndStash.java:1117-1121, and its twin
///      `stripAuthorshipMarkers` call at line 432): a LEADING-SPACE PAD before matching
///      (so a leading/standalone "corrig." is stripped too — `CORRIG`'s bare alternative
///      needs an actual preceding whitespace char, which the pad supplies at position 0),
///      then a whitespace-collapse + trim after removing every match — the exact lesson
///      `regexes::strip_corrig_fancy` documents at length (Phase 0).
fn strip_sic_and_corrig(ctx: &mut ParseContext, mut s: String) -> String {
    // the comment is a note: "[sic; apparently Giao, Tuoc, Dung, …]" (#105). Java made it an
    // unparsed rest with its spaces squished out, and took `;` for no separator at all.
    if let Some(caps) = SIC_WITH_COMMENT.captures(&s) {
        ctx.name.original_spelling = Some(true);
        ctx.name
            .add_taxonomic_note(&collapse_whitespace(caps.get(1).unwrap().as_str()));
        let whole = caps.get(0).unwrap();
        let (start, end) = (whole.start(), whole.end());
        s = format!("{}{}", &s[..start], &s[end..]);
    }
    if let Some(caps) = SIC.captures(&s) {
        ctx.name.original_spelling = Some(true);
        s = remove_sic(&s, &caps);
    }
    let padded = format!(" {s}");
    if let Ok(Some(_)) = CORRIG.find(&padded) {
        ctx.name.original_spelling = Some(false);
        let stripped = fancy_replace_all(&CORRIG, &padded, |_| String::new());
        s = collapse_whitespace(&stripped);
    }
    s
}

// ---- Step 28: stashSynonymBracket ----

/// Java SYNONYM_BRACKET (StripAndStash.java:117-118): `\s*\[\s*=\s*[^\]]+\]\s*\.?\s*$`, no
/// flags. `[^\]]` is a negated custom class -> must stay outside `(?-u:…)` (same reasoning
/// as `SIC_WITH_COMMENT`) -> atom-only `\s` scoping.
static SYNONYM_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*)\[(?-u:\s*)=(?-u:\s*)[^\]]+\](?-u:\s*)\.?(?-u:\s*)$").unwrap()
});

/// Java `StripAndStash.stashSynonymBracket` (StripAndStash.java:1126-1138). A trailing
/// synonymy reference in square brackets ("[= Grislea L. 1753]") is parked verbatim (with
/// surrounding whitespace trimmed) as `ctx.pending_unparsed` — first-writer-wins, so an
/// earlier strip step's stash (e.g. a trailing OTU code) takes precedence — flags
/// doubtful, and strips both the bracket AND any now-trailing comma(s) left dangling
/// before it (a `while` loop: Java strips one comma, re-trims, and repeats, UNLIKE
/// `strip_bracketed_nom_note`'s single `if`).
fn stash_synonym_bracket(ctx: &mut ParseContext, s: String) -> String {
    if let Some(m) = SYNONYM_BRACKET.find(&s) {
        let tail = java_trim(&s[m.start()..]).to_string();
        ctx.set_pending_unparsed(&tail);
        ctx.name.doubtful = true;
        let mut kept = java_trim(&s[..m.start()]).to_string();
        while kept.ends_with(',') {
            kept.pop();
            kept = java_trim(&kept).to_string();
        }
        return kept;
    }
    // Rust-only: a bracket holding "=" anywhere, round or square, is the same kind of note, an
    // accepted or synonymous name (#241): `Pleurosorus (= Asplenium) rutifolius (R.Br.) Fee`,
    // `Tillandsia schreiteri Lillo & Castellanos (=T.sphaerocephala Baker?)`. It was read as the
    // subgenus, an author or an epithet. Set aside the same way, the rest parsed. After an indet
    // marker it belongs to the phrase of the unnamed species: `Euodia sp. (= RFK/3921)`,
    // `Dichanthelium species 12 (=chrysopsidifolium)`.
    let notes: Vec<_> = EQUALS_BRACKET
        .find_iter(&s)
        .filter(|m| {
            !s[..m.start()].split_whitespace().any(|w| {
                matches!(
                    w.trim_end_matches('.').to_lowercase().as_str(),
                    "sp" | "spp" | "spec" | "species"
                )
            })
        })
        .collect();
    if notes.is_empty() {
        return s;
    }
    let text: Vec<&str> = notes.iter().map(|m| java_trim(m.as_str())).collect();
    ctx.set_pending_unparsed(&text.join(" "));
    ctx.name.doubtful = true;
    let mut kept = String::with_capacity(s.len());
    let mut last = 0;
    for m in &notes {
        kept.push_str(&s[last..m.start()]);
        kept.push(' ');
        last = m.end();
    }
    kept.push_str(&s[last..]);
    let mut kept = collapse_whitespace(&kept);
    while kept.ends_with(',') {
        kept.pop();
        kept = java_trim(&kept).to_string();
    }
    kept
}

/// A round or square bracket holding "=", see [`stash_synonym_bracket`].
static EQUALS_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s*)[(\[][^()\[\]]*=[^()\[\]]*[)\]]").unwrap());

// ---- Shared helper: normaliseNomNote (used by steps 29 and 30) ----

/// The "and" of a note in all its spellings, and the first letter after it (group 1). Java
/// (ET_WORD, AND_WORD and SPACE_AROUND_AMP, StripAndStash.java:290-294) made each an "&".
static NOTE_AND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*)(?:&|(?-u:\b)(?:et|and)(?-u:\b))(?-u:\s*)(\p{Ll})?").unwrap()
});

/// Java SPACE_AROUND_DOT (StripAndStash.java:292): `\s*\.\s*`, no flags. Whole-wrap (the
/// `\.` is an escaped literal, not an unescaped wildcard).
static SPACE_AROUND_DOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\s*\.\s*)").unwrap());

/// Java DOT_BEFORE_ALNUM (StripAndStash.java:293): `\.(?=[\p{L}\d])`, no flags. Trailing
/// lookahead (not consumed, so the letter/digit that follows the period survives
/// untouched, allowing a following period elsewhere to independently reuse the same
/// adjacency reasoning as `GREEK_MARKER` in batch 1) -> `fancy_regex`. `\d` is ASCII-only
/// in Java here (no `UNICODE_CHARACTER_CLASS`) -> spelled out as `[0-9]` (`fancy_regex`
/// has no ASCII mode); `\p{L}` always Unicode.
static DOT_BEFORE_ALNUM: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"\.(?=[\p{L}(\[]|(?<!\d\.)\d)").unwrap());

/// Java `FULL_WORD_NOM_NOTES` (StripAndStash.java:406-407): `Set.of("correct", "error")`, and "forma nova"
/// — suffix words that are complete English/Latin forms; a nomenclatural note ending in
/// one of these (lower-cased) does NOT get a trailing dot appended.
const FULL_WORD_NOM_NOTES: &[&str] = &["correct", "error", "nova", "novum", "novus"];

/// A note ending in the article of the Code it rests on: `nom. inval., Art. 36.1`.
static ARTICLE_CITED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(?:arts?\.|arts)(?-u:\s*)\d[^a-z]*$").unwrap());

/// Java `StripAndStash.normaliseNomNote` (StripAndStash.java:373-402). Canonical form for
/// nomenclatural notes, shared by `strip_bracketed_nom_note` (step 29) and
/// `strip_nom_note` (step 30): collapse whitespace, write the connective between two words of the
/// note in Latin as they are, "nom. et typ. cons." (Java: "&"), and that between two authors or
/// articles as "&", ensure a single space follows every interior period. Abbreviated notes ("nom. nud.", "Spec nov") get a closing dot if missing;
/// spelled-out "nomen …" forms have any trailing dot(s) stripped instead (sentence
/// punctuation, not part of the abbreviation); a note ending in a complete word
/// (`FULL_WORD_NOM_NOTES`) is left without an added dot either way.
fn normalise_nom_note(raw: &str) -> String {
    let mut s = collapse_whitespace(raw).replace("., ined", ". ined");
    s = SPACE_AROUND_DOT.replace_all(&s, ".").into_owned();
    s = fancy_replace_all(&DOT_BEFORE_ALNUM, &s, |_| ". ".to_string());
    s = NOTE_AND
        .replace_all(&s, |caps: &regex::Captures| match caps.get(1) {
            Some(word) => format!(" et {}", word.as_str()),
            None => " & ".to_string(),
        })
        .into_owned();
    s = java_trim(&MULTI_SPACE.replace_all(&s, " ")).to_string();
    if s.len() >= 5 && s.as_bytes()[..5].eq_ignore_ascii_case(b"nomen") {
        while s.ends_with('.') {
            s.pop();
        }
        return java_trim(&s).to_string();
    }
    if !s.is_empty() && !s.ends_with(['.', ')']) && !ARTICLE_CITED.is_match(&s) {
        let last_word = match s.rfind(' ') {
            Some(idx) => &s[idx + 1..],
            None => s.as_str(),
        };
        if !FULL_WORD_NOM_NOTES.contains(&last_word.to_lowercase().as_str()) {
            s.push('.');
        }
    }
    s
}

// ---- Step 29: stripBracketedNomNote ----

/// A bracketed, quoted lower-case word ending the name after its epithet or author: the spelling
/// the name was published or also cited in (`Heterosperma depressa Griseb. ("depressum")`,
/// `Xerochlorella olmiae ('olmae')`). Group 1 = the name before it, group 2 = the quoted word.
static QUOTED_SPELLING_VARIANT: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r#"^(\S+\s+.*?(?:\p{Ll}{2}|\.|\p{Lu}\p{Ll}*))\s*\(\s*((['"])\p{Ll}[\p{Ll}-]+\3)\s*\)\s*$"#,
    )
    .unwrap()
});

/// [`QUOTED_SPELLING_VARIANT`] in a separately supplied authorship, behind its author or alone
/// (`Griseb. ("depressum")`, `('olmae')`).
static AUTHORSHIP_QUOTED_SPELLING: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r#"^(.*?)\s*\(\s*((['"])\p{Ll}[\p{Ll}-]+\3)\s*\)\s*$"#).unwrap()
});

/// Moves a [`QUOTED_SPELLING_VARIANT`] into the nomenclatural note, quotes kept; Java read it as
/// part of the author ("Griseb.depressum"). Not after an indet marker ("Peltigera sp.
/// ('boreorufescens')"), which makes it the provisional name's phrase.
fn strip_quoted_spelling_variant(ctx: &mut ParseContext, s: String) -> String {
    let Ok(Some(caps)) = QUOTED_SPELLING_VARIANT.captures(&s) else {
        return s;
    };
    let before = caps.get(1).unwrap().as_str();
    let last = before.split_whitespace().last().unwrap_or_default();
    if matches!(last, "sp." | "spp." | "sp" | "spp" | "cf." | "aff.") {
        return s;
    }
    ctx.name
        .add_nomenclatural_note(caps.get(2).unwrap().as_str());
    java_trim(before).to_string()
}

/// Ranks and other words a nova or status note is made of, without their dot. The rank of a hybrid has
/// the prefix notho- (ICN Art. H.3.1): `nothosp. nov.`
const NOTE_WORD: &str = "(?:nothom|nothomorph|(?:notho)?(?:comb|stat|status|nom|gen|subgen|subg|sp|spec|subsp|subspec|ssp|var|subvar|form|forma|fam|subfam|superfam|trib|subtrib|ord|sect|subsect|ser))";

/// One or more notes at the end of the name, a list with commas or not (group 1), perhaps in
/// brackets: `subsp. nov.`, `stat. rev.`, `stat. et comb. nov.`, `n. comb.`, `gen. nov., sp. nov.`,
/// `nom. illeg., nom. superfl.`, `f. nov.`
static STATUS_NOTES: LazyLock<Regex> = LazyLock::new(|| {
    const NEW: &str = r"(?:(?i:nova|novum|novus|nov|revived|revivisc|rev)|n)";
    let dot = r"(?:\.(?-u:\s*)|(?-u:\s+))";
    let unit = format!(
        concat!(
            r"(?:(?:(?i:{W})|(?:notho)?f\.){dot}(?:(?:et|&|and)(?-u:\s+)(?:(?i:{W})|(?:notho)?f\.){dot})*{NEW}(?-u:\b)\.?",
            r"|(?:nov|n)\.(?-u:\s*)(?:{W})(?-u:\b)\.?",
            r"|(?:nom|nomen|orth|typ)(?:{dot}(?:et(?-u:\s+)(?:nom|orth|typ){dot})?[a-z]{{3,}}\.?))",
        ),
        W = NOTE_WORD,
        dot = dot,
        NEW = NEW,
    );
    Regex::new(&format!(
        r"(?:^|(?-u:[\s,;]+))[\[(]?({unit}(?:(?-u:\s*[,;]\s*|\s+(?:et|&|and)\s+|\s+){unit})*)[\])]?(?-u:\s*)$"
    ))
    .unwrap()
});

/// What [`NOM_NOTE`] does not know, or only one at a time: any other note is left to it.
static NEW_STATUS_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\b)(?i:stat|status|nothom|nothomorph|(?:notho)?(?:subgen|subg|subsp|subspec|ssp|subvar|forma|subfam|superfam|trib|subtrib|ord|sect|subsect|ser))(?-u:\b)|(?-u:\b)(?:notho)?f\.|(?-u:\b)n(?:ov)?\.(?-u:\s*)(?:comb|nom)|N(?:ov|OV)|(?i:rev)|[,;]|(?-u:\b)(?:et|&|and)(?-u:\s+)(?:notho)?(?:sp|spec)(?-u:\b)",
    )
    .unwrap()
});

/// The last note of a [`STATUS_NOTES`] list that names a rank (group 1).
static NOTE_RANK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|n\.(?-u:\s*))(?:notho)?(gen|subgen|subg|subfam|superfam|fam|trib|subtrib|ord|subsp|subspec|ssp|subvar|var|forma|f)\.?(?:(?-u:\s+)n(?:ov[a-z]*)?\.?)?$").unwrap()
});

/// A note ending in "nova" with all its letters.
static NOVA_WRITTEN_OUT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s)nov(?:a|um|us)$").unwrap());

/// The note on a new species, genus or hybrid (group 1) in brackets.
static BRACKETED_NOVA_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*)[\[(]((?:notho)?(?:sp|gen|var)\.(?-u:\s*)nov\.?)[\])]").unwrap()
});

/// `Chassalia dekoningii (sp. nov.) O. Lachenaud`, `Mentha ×smithiana Smith (nothosp. nov.)`: the
/// steps after this one know the note without its brackets, which became an author.
fn unbracket_nova_note(s: String) -> String {
    match BRACKETED_NOVA_NOTE.captures(&s) {
        Some(caps) => {
            let all = caps.get(0).unwrap().range();
            format!("{} {}{}", &s[..all.start], &caps[1], &s[all.end..])
        }
        None => s,
    }
}

/// Splits [`STATUS_NOTES`] off the end of `s`: the text before them and the notes.
fn split_status_notes(s: &str) -> Option<(&str, &str)> {
    let caps = STATUS_NOTES.captures(s)?;
    let notes = caps.get(1).unwrap().as_str();
    if !NEW_STATUS_NOTE.is_match(notes) {
        return None;
    }
    let before = java_trim(&s[..caps.get(0).unwrap().start()]);
    Some((before.trim_end_matches([',', ';']), notes))
}

/// A binomial with its author or none, no infraspecific epithet: what a `subsp. nov.` after it
/// names has none yet.
static BARE_BINOMIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\p{Lu}\p{Ll}+(?-u:\s+)(?:\(\p{Lu}\p{Ll}+\)(?-u:\s+))?\p{Ll}[\p{Ll}\-]+(?:(?-u:\s+)[(\p{Lu}][^\p{Ll}]*(?:\p{Ll}[^\s]*)?.*)?$")
        .unwrap()
});

/// A rank marker or an epithet after the author of the species.
static INFRASPECIFIC_PART: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s)(?:subsp|ssp|var|subvar|f|fo|forma|ab|morph|natio)\.?(?-u:\s+)\p{Ll}{2}")
        .unwrap()
});

/// A genus (group 1), its subgenus in brackets (group 2) and an author (group 3).
static SUBGENUS_WITH_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)(?-u:\s+)\((\p{Lu}\p{Ll}+)\)((?-u:\s+)[(\p{Lu}].*)?$").unwrap()
});

/// The notes on a new rank or status that [`strip_nom_note`] did not know. `Aus bus subsp. cus
/// Smith, 1990, subsp. nov.` lost its epithet to `nov`; `Smith stat. rev.` was the author `Smith
/// stat.`; a list with commas went to `unparsed`. The new subspecies of a binomial, `Heliconius
/// timareta subsp. nov.`, is not named yet: an informal name, as `Abies sp. nov.` is.
fn strip_status_notes(ctx: &mut ParseContext, s: String) -> String {
    let Some((before, notes)) = split_status_notes(&s) else {
        return s;
    };
    if before.is_empty() {
        return s;
    }
    let single = NOTE_RANK
        .captures(notes)
        .filter(|_| !notes.contains([',', '&']) && !notes.contains(" et "))
        .map(|c| c[1].to_lowercase());
    // "ssp. n." of an unnamed subspecies is its designation, as in `strip_nom_note`
    let infraspecific = single.as_deref().filter(|r| {
        matches!(
            *r,
            "subsp" | "subspec" | "ssp" | "var" | "subvar" | "forma" | "f"
        )
    });
    let unnamed = infraspecific.is_some()
        && BARE_BINOMIAL.is_match(before)
        && !INFRASPECIFIC_PART.is_match(before);
    // Written out, "nova" is an epithet there, as every such name in GBIF has it: the autonym "Arabis
    // nova subsp. nova", "Dalea cylindrica var. nova (Ulbr.) Barneby".
    if unnamed && (NOVA_ABBREVIATED.is_match(notes) || NOVA_WRITTEN_OUT.is_match(notes)) {
        return s;
    }
    ctx.name.add_nomenclatural_note(&normalise_nom_note(notes));
    if let (true, Some(rank)) = (unnamed, infraspecific) {
        // not "f.", which behind an author is the son: "L. f."
        let notho = if notes.starts_with("notho") {
            "notho"
        } else {
            ""
        };
        return match rank {
            "f" => format!("{before} {notho}forma"),
            _ => format!("{before} {notho}{rank}."),
        };
    }
    let uninomial = before
        .split_whitespace()
        .nth(1)
        .is_none_or(|w| w.starts_with(|c: char| c.is_uppercase() || c == '('));
    if ctx.name.rank == Rank::Unranked && uninomial {
        match single.as_deref() {
            Some("subgen" | "subg") => {
                if let Some(caps) = SUBGENUS_WITH_AUTHOR.captures(before) {
                    let author = caps.get(3).map_or("", |a| a.as_str());
                    return format!("{} subgen. {}{author}", &caps[1], &caps[2]);
                }
            }
            Some("gen") => ctx.name.rank = Rank::Genus,
            Some("fam") => ctx.name.rank = Rank::Family,
            Some("subfam") => ctx.name.rank = Rank::Subfamily,
            Some("superfam") => ctx.name.rank = Rank::Superfamily,
            Some("trib") => ctx.name.rank = Rank::Tribe,
            Some("subtrib") => ctx.name.rank = Rank::Subtribe,
            Some("ord") => ctx.name.rank = Rank::Order,
            _ => {}
        }
    }
    before.to_string()
}

/// A surname like the first word of a note, and not one: `(Orth, 1978)`, `(Orth et al., 1978)`,
/// `(Comb)`. The bracket is a basionym's (#222 for one without it).
static NOTE_LIKE_SURNAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:Orth|Comb|Nom|Typ)(?:$|(?-u:[\s,]+)(?:\d|&|et(?-u:\b)|and(?-u:\b)|\p{Lu})|(?-u:\s*)&)").unwrap()
});

/// The first [`BRACKETED_NOM_NOTE`] of `s` that is no surname in a basionym's bracket.
fn find_bracketed_nom_note(s: &str) -> Option<regex::Captures<'_>> {
    BRACKETED_NOM_NOTE
        .captures(s)
        .filter(|caps| !NOTE_LIKE_SURNAME.is_match(java_trim(&caps[1])))
}

/// Java BRACKETED_NOM_NOTE (StripAndStash.java:61-63):
/// `\s*[\[\(]\s*((?:nom|comb|orth|typ)\b[^\]\)]*)[\]\)]\s*$`, `Pattern.CASE_INSENSITIVE`, plus the
/// spelled-out "nomen" (`SCHLEGEL 1826 (nomen nudum)`, which Java read as an author).
/// `[^\]\)]` is a negated custom class -> stays outside `(?-u:…)` -> atom-only `\s`/`\b`
/// scoping (not whole-wrap).
static BRACKETED_NOM_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\s*)[\[\(](?-u:\s*)((?:nom|nomen|comb|orth|typ|ined|in(?-u:\s+)sched)\b[^\]\)]*)[\]\)](?-u:\s*)$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripBracketedNomNote` (StripAndStash.java:1140-1150). A trailing
/// bracketed/parenthesised nom-note ("[nom. et typ. cons.]", "(nom. nud.)",
/// "[orth. error]") is appended to `nomenclaturalNote`, which a step before this one may have set
/// (Java, without such a step, called the plain setter). Also strips at most ONE trailing comma
/// left dangling before the bracket — a single `if`, not the `while` loop
/// `stash_synonym_bracket` uses.
fn strip_bracketed_nom_note(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = find_bracketed_nom_note(&s) {
        let raw = java_trim(caps.get(1).unwrap().as_str()).to_string();
        // "U. Braun (ined.)": unpublished, as the unbracketed "ined." is
        if MANUSCRIPT_KEYWORD.is_match(&raw) {
            ctx.name.manuscript = true;
        }
        ctx.name.add_nomenclatural_note(&normalise_nom_note(&raw));
        let match_start = caps.get(0).unwrap().start();
        let mut kept = java_trim(&s[..match_start]).to_string();
        if kept.ends_with(',') {
            kept = java_trim(&kept[..kept.len() - 1]).to_string();
        }
        return kept;
    }
    s
}

// ---- Step 30: stripNomNote ----

// RULE: patterns on fancy_regex (backtracking) MUST keep Java's possessive/atomic
// quantifiers — only DROP possessives for patterns on the linear `regex` crate.
/// Java NOM_NOTE (StripAndStash.java:45-57), `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode `\s`/`\b`/`\p{...}` throughout, ported near-verbatim. Internal
/// NEGATIVE LOOKAHEAD (`(?!\s+in\s+\p{Lu})`) in the first alternative AND a trailing
/// LOOKAHEAD boundary (`(?=$|,\s*non…|…)`) -> needs `fancy_regex` (the `regex` crate has
/// no lookaround at all). The one POSSESSIVE quantifier (`*+` on the first alternative's
/// inner repetition) is KEPT here as `*+` — UNLIKE every other possessive quantifier in
/// this port (see the RULE above, and `regexes.rs`'s module doc: those are all on the
/// linear `regex` crate, a linear-time automaton with no backtracking, where
/// possessive-vs-greedy can never change whether an overall match exists). `fancy_regex`
/// IS a backtracking engine, so on THIS pattern the possessive is load-bearing: without
/// it, an input with a long run of dotted lowercase words after "nomen"/"nom"/"comb"/
/// "orth" and no valid terminator (e.g. `" nomen " + "a.".repeat(20) + "#"`) makes the
/// greedy `*` re-partition the run exponentially before giving up, hitting
/// `fancy_regex`'s backtrack limit (proven: ~11ms and a `BacktrackLimitExceeded` no-match
/// with plain `*`, microseconds with `*+`). `fancy_regex` 0.14 parses `*+` natively
/// (compiling it to an atomic group), so restoring it is a straight verbatim port of
/// Java's own quantifier, not a restructuring. Java's own comment (StripAndStash.java:
/// 47-51) explains the captured run only ever consumes lowercase abbreviation words that
/// the trailing lookahead's own required content (whitespace/uppercase/comma) never
/// overlaps with, so the possessive changes nothing about WHICH strings match (the same
/// reasoning that lets Java itself use `*+` safely there) — it only forbids the
/// backtracking search that would otherwise explore every equivalent partition of the
/// run. Built via `concat!` (compile-time string concatenation) mirroring the Java
/// source's own `"..." + "..."` layout, one alternative per line, so it stays directly
/// diffable against StripAndStash.java line-by-line. Rust-only first alternative: "nomen" and its
/// Latin status word in any case, "Akeratidae Nomen Nudum", whose capital the general alternative
/// stops at — Java read "Nudum" as an author. Rust-only too: the "n." spelling of nova, "sp. n.",
/// "n. sp.", "n.sp." ("Anomia atacamensis n.sp. HERM 1969", where Java read an epithet "n" and an
/// author "sp.Herm"), and "nsp" ("Pseudosinella biunguiculata nsp", #139). Rust-only also: a note glued to the comma before it, "Liu & Xu,sp. nov." —
/// the full-width comma of Chinese sources folds to one with no space after it — and a note before
/// the year of a basionym bracket, "(Chao，comb．nov．,1986)" (#127). "Orth" with no dot and no
/// lower-case word behind it is a surname: "Fisher & Orth, 1978" (#222), while "Orth. var." is a
/// note. Rust-only as well: "ined." after a comma and the year right after
/// the note, "W.J. Kress, sp. nov., ined. 2013", where "sp." became an author (#220). And a comma
/// between the note and the authors, "Heptapterus carmelitanorum sp. nov., Azevedo-Santos, Deprá",
/// or a basionym author, "Aus bus comb. nov. (Smith) Jones", where "comb" became an epithet. And the
/// ranks of hybrids, "nothosp. nov.", the "nothosp" of which became an epithet too.
static NOM_NOTE: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(concat!(
        r"(?:\s+|(?<=,))(",
        r"(?i:nomen\s+(?:nudum|novum|dubium|oblitum|illegitimum|invalidum|conservandum|rejiciendum|protectum|inquirendum)\b\.?)",
        r"|(?!(?:Orth|Comb|Nom)(?![.\p{L}]|\s+[a-z]))(?i:nom|comb|orth|nomen)\b\.?(?:(?!\s+(?:in\s+\p{Lu}|(?:non|nec|sensu|sec|fide|emend|ex|for|of|vs|pro(?!\s+(?:parte|p)\b|\s*$))\b))[\s.&]*[a-z][a-z.]*)*+",
        r"(?:\s+(?:pro|for|of|vs\.?)\s+(?!parte\b)\p{Lu}.*|,?\s*\(?(?:IC[BZ]?N\s+)?(?i:arts?\.|arts)\s*\d[\d.]*(?:\([a-z0-9]\))?(?:\s*(?:,|&|et|and)\s*\d[\d.]*)*\)?)?",
        r"|(?:(?:notho)?(?i:gen|fam|sp|subsp|ssp)\b\.?\s*(?:et|and|&)\s*)?(?:notho)?(?i:sp|spec|gen|fam|var|form)\b\.?\s*(?i:nov)\b\.?(?:,?\s+ined\b\.?)?(?:\s+(?:notho)?(?i:sp|spec|gen|fam|var|form)\b\.?\s*(?i:nov)\b\.?(?:,?\s+ined\b\.?)?)*",
        r"|(?i:nov)\b\.?\s+(?i:sp|spec|gen|fam|var|form)\b\.?|notho(?:sp|gen)\b\.?\s*nova\b",
        r"|(?:notho)?(?:sp|gen|subsp|ssp)\.\s*n\b\.?|n\.\s*(?:sp|gen|subsp|ssp)\b\.?|nsp\b\.?",
        r"|stat\.\s*(?:(?:et|&)\s+comb\.\s*)?(?:nov|rev)\b\.?",
        r"|(?:in\s+obs\b\.?,?\s*)?pro\s+syn\b\.?",
        r")\s*(?=$|,?\s*\d{4}\b|,\s*non(?:n\.?)?\b|,\s*nec\b|,\s*emend\b|,\s*sensu\b|,\s*auctt?\b|,\s*fide\b|\s+(?:non|nec|sensu|sec|fide|emend|ex)\b|\s+\[|\s+in\s+\p{Lu}|\s+\(.*\)\s*\.?\s*$|\s+\([^()]*\p{Lu}[^()]*\)\s*(?:\p{Ll}{1,3}\s+){0,2}\p{Lu}|,?\s+\p{Lu})",
    ))
    .unwrap()
});

/// Java SP_NOV_PREFIX (StripAndStash.java:338-339): `(?i)^(?:sp|spec)\b\.?\s+nov.*`, no
/// `UNICODE_CHARACTER_CLASS`. Has `\b`/`\s` and an unescaped wildcard `.*` -> atom-only
/// scoping (not whole-wrap). Called via `.matches()` -> trailing `$` added.
static SP_NOV_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:notho)?(?:sp|spec)(?-u:\b)\.?(?-u:\s*)nov.*$").unwrap());

/// The "n." spelling of a nova note, "sp. n." or "n. sp." or "nsp", matched by [`NOM_NOTE`].
static NOVA_ABBREVIATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:notho)?(?:sp|gen|subsp|ssp)\.\s*n\b\.?|n\.\s*(?:sp|gen|subsp|ssp)\b\.?|nsp\.?)$",
    )
    .unwrap()
});

/// Java SINGLE_TITLE_WORD (StripAndStash.java:340): `^[\p{Lu}][\p{Ll}]+$`, no flags.
/// `\p{Lu}`/`\p{Ll}` always Unicode, no ASCII atoms at all -> nothing to scope. Its own
/// `^…$` anchors make `.is_match()` here equivalent to Java's `.matches()`.
static SINGLE_TITLE_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{Lu}][\p{Ll}]+$").unwrap());

/// Java MANUSCRIPT_KEYWORD (StripAndStash.java:312-313):
/// `(?i).*\b(?:ined|ms|msc|unpublished)\b.*`, no `UNICODE_CHARACTER_CLASS`. RESTRUCTURED:
/// called via `.matches()` on a `.*CORE.*` shape -> equivalent to an unanchored `is_match`
/// on CORE alone (same restructuring as `GREEK_MARKER_TEST`/`SEROVAR_TEST` in batch 1).
/// `\b` (x2) ASCII-scoped. Shared with `stripAuthorshipMarkers` (ported below as
/// `strip_authorship_markers`) and `stripManuscriptMarker` (batch 4) — defined once here,
/// reusable file-wide.
static MANUSCRIPT_KEYWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:ined|ms|msc|unpublished)\b").unwrap());

/// Java NOM_NOTE_RANK_HINT (StripAndStash.java:223-225): `^(gen|fam|var|form|sp|spec)\b\.?`,
/// `Pattern.CASE_INSENSITIVE`. Has `\b`, no `\p{...}`, no unescaped wildcard -> whole
/// pattern ASCII-scoped (leading `^` left outside the wrap).
static NOM_NOTE_RANK_HINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?-u:(?:notho)?(gen|fam|var|form|sp|spec)\b\.?)").unwrap());

/// An author's year, not in brackets.
static ENDS_IN_AUTHOR_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{L}\.?,?(?-u:\s+)(?-u:1[5-9]\d\d|20\d\d)[a-z]?,?$").unwrap());

/// Is what stands `after` a nomenclatural note its own author? The authorship `before` it is complete
/// with its year, so whoever follows gave the name its status and is no co-author: `Amoebidae
/// Ehrenberg, 1838, stat. nov. Page, 1987`.
fn is_author_of_note(before: &str, after: &str) -> bool {
    after.starts_with(char::is_uppercase) && ENDS_IN_AUTHOR_YEAR.is_match(before)
}

/// Are there authors `before` a nomenclatural note and a full authorship, basionym and all, `after` it?
fn cites_authors_again(before: &str, after: &str) -> bool {
    let after = java_trim(after);
    after.starts_with('(')
        && !after.trim_end_matches('.').ends_with(')')
        && java_trim(before)
            .rsplit(char::is_whitespace)
            .next()
            .is_some_and(|w| w.contains(char::is_uppercase) || w.ends_with([')', '.']))
}

/// Java `StripAndStash.stripNomNote` (StripAndStash.java:1152-1195). The general
/// nom/comb/orth/nomen/sp.nov./pro-syn. keyword tail — the LAST-resort, most general
/// nomenclatural-note anchor (everything more specific was already peeled off by earlier
/// steps, e.g. `strip_bracketed_nom_note`). Unlike step 29, this APPENDS to
/// `nomenclaturalNote` (`ctx.name.add_nomenclatural_note`, matching Java's inline
/// `existing == null ? norm : existing + " " + norm`). Three further side effects, all
/// conditioned on the SAME captured `raw` (group 1, trimmed) and/or `before` (the
/// pre-match text, trimmed) — independent `if`s, not else-if:
///   - a bare "sp. nov."/"spec. nov." tail on an otherwise-single-Title-Word monomial
///     REPLACES the reconstructed working string with "`before` sp." (re-adding a bare
///     rank marker so the downstream indet/INFORMAL handling still recognises a
///     species-indet name, rather than leaving a bare uninomial with the marker fully
///     gone);
///   - a captured note containing "ined"/"ms"/"msc"/"unpublished" sets `manuscript = true`
///     (the note text itself already consumed the keyword, so the separate standalone
///     manuscript-marker step, batch 4, won't see it there anymore);
///   - when the name doesn't already carry a rank (`Rank::Unranked`), a gen/fam/var/form
///     prefix on `raw` pins the rank accordingly ("sp"/"spec" is left alone — SPECIES is
///     assigned later, by Assemble, for binomials).
fn strip_nom_note(ctx: &mut ParseContext, s: String) -> String {
    let caps = match NOM_NOTE.captures(&s) {
        Ok(Some(c)) => c,
        _ => return s,
    };
    let match_start = caps.get(0).unwrap().start();
    let match_end = caps.get(0).unwrap().end();
    let raw = java_trim(caps.get(1).unwrap().as_str()).to_string();
    // A comma and a capital after the note start the authors only right after the epithet
    // ("Heptapterus carmelitanorum sp. nov., Azevedo-Santos"); after an authorship they may be
    // anything ("(Gussakovskij, 1947) comb. nov., New record for China").
    let comma_capital = java_trim(&s[match_end..])
        .strip_prefix(',')
        .is_some_and(|t| java_trim(t).starts_with(char::is_uppercase));
    let after_epithet = java_trim(&s[..match_start])
        .rsplit(char::is_whitespace)
        .next()
        .is_some_and(|w| w.starts_with(char::is_lowercase));
    if comma_capital && !after_epithet {
        return s;
    }
    // so does a basionym's bracket: "Aus bus comb. nov. (Smith) Jones", but "Aus bus Smith comb. nov.
    // (Smith) Jones" cites the authors twice
    if cites_authors_again(&s[..match_start], &s[match_end..]) {
        return s;
    }
    // A "sp. n." / "n. sp." before a specimen code, or after a bare genus with anything behind it,
    // is a provisional name's designation, kept whole for its phrase ("Heteropriapulus sp. n.
    // AAA-2017", "Amrasca (Amrasca) sp. n. VN1", "Aphonopelma sp. n. Guatemala"), and so is a new
    // subspecies not yet named ("Heliconius timareta ssp. n. CPD-2012", "Lasiophila alkaios ssp.
    // n.").
    if NOVA_ABBREVIATED.is_match(&raw) {
        let after = java_trim(&s[match_end..]);
        let code_follows = after
            .split_whitespace()
            .next()
            .is_some_and(|w| w.chars().any(|c| c.is_ascii_digit() || c == '_'));
        // a trailing code may already be stashed ("Anaka sp. n. RWW_2025")
        let stashed = ctx.name.phrase.is_some() || ctx.pending_unparsed.is_some();
        let after_bare_genus = SINGLE_TITLE_WORD.is_match(java_trim(&s[..match_start]))
            && (!after.is_empty() || stashed);
        let subspecies = raw.contains("ssp") || raw.contains("subsp");
        if code_follows || after_bare_genus || subspecies {
            return s;
        }
    }
    // A number after the note of a bare genus is its designation, no year ("Lysipomia sp. nov.
    // 1163"), as a code is above.
    if SINGLE_TITLE_WORD.is_match(java_trim(&s[..match_start]))
        && s[match_end..].starts_with(|c: char| c.is_ascii_digit())
    {
        return s;
    }
    let norm = normalise_nom_note(&raw);
    let before = java_trim(&s[..match_start]).to_string();
    let after = java_trim(&s[match_end..]);
    if is_author_of_note(&before, after) {
        ctx.name.add_nomenclatural_note(&format!("{norm} {after}"));
        return before.trim_end_matches(',').to_string();
    }
    ctx.name.add_nomenclatural_note(&norm);
    // the comma between the note and the authors goes with the note: "sp. nov., Azevedo-Santos"
    let after = match after.strip_prefix(',').map(java_trim) {
        Some(authors) if authors.starts_with(char::is_uppercase) => authors,
        _ => after,
    }
    .to_string();
    let mut result = if after.is_empty() {
        before.clone()
    } else {
        format!("{before} {after}")
    };
    result = java_trim(&result).to_string();
    while result.ends_with(',') {
        result.pop();
        result = java_trim(&result).to_string();
    }

    if (SP_NOV_PREFIX.is_match(&raw) || NOVA_ABBREVIATED.is_match(&raw))
        && SINGLE_TITLE_WORD.is_match(&before)
    {
        result = format!("{before} sp.");
    }
    if MANUSCRIPT_KEYWORD.is_match(&raw) {
        ctx.name.manuscript = true;
    }
    if ctx.name.rank == Rank::Unranked {
        if let Some(hint) = NOM_NOTE_RANK_HINT.captures(&raw) {
            match hint.get(1).unwrap().as_str().to_lowercase().as_str() {
                "gen" => ctx.name.rank = Rank::Genus,
                "fam" => ctx.name.rank = Rank::Family,
                "var" => ctx.name.rank = Rank::Variety,
                "form" => ctx.name.rank = Rank::Form,
                _ => {}
            }
        }
    }
    result
}

// ---------------------------------------------------------------------------------
// Batch 3 (steps 31-44): authorship placeholders, trailing-species, pro parte / pro
// sp. / approved-lists, mihi, anon, the taxonomic-note family, aggregate suffix.
// Ported (Phase 1 Slice 2, batch 2c). This batch closes `taxonomicNote` — steps 38-42
// APPEND to it (`ParsedName::add_taxonomic_note`, the Java inline `existing == null ?
// note : existing + " " + note` idiom); step 43 (`stripTaxNote`, the LAST of the six
// taxonomic-note steps to run) PREPENDS to it, since its note stands in front of what the
// steps above it peeled off the end (Java's plain `setTaxonomicNote(norm)` overwrote it).
// All worked examples below were spot-checked against the real Java CLI oracle
// (`name-parser-cli-4.2.0-SNAPSHOT-shaded.jar`), same convention as batches 1-2b.
// ---------------------------------------------------------------------------------

// ---- Step 31: stripAuthorshipPlaceholders ----

/// Java AUTHORSHIP_PLACEHOLDER (StripAndStash.java:226-228):
/// `\s+Not\s+(?:applicable|given|known|recorded|found)\s*$`, `Pattern.CASE_INSENSITIVE`.
/// Extended beyond Java with the placeholders ChecklistBank sources actually use — "Missing"
/// (22k rows, all in the separate authorship), "Not specified" (19k), "Unknown", "NONE", "NA",
/// "author unknown", "Author" — after an optional comma ("Semenov, Unknown") and with an
/// optional trailing dot. The bare single words are matched case-sensitively, Title or upper case
/// only. A lone particle is one too: [`LONE_PARTICLE`]. Has `\s`, no `\p{...}`, no unescaped
/// wildcard -> ASCII-scoped. No lookaround/backreference -> plain `regex` crate.
static AUTHORSHIP_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?-u:[\s,]*\s)(?:",
        r"(?i:not(?-u:\s+)(?:applicable|given|known|recorded|found|specified|available|provided|stated))",
        r"|(?i:author(?:\(s\)|s)?(?-u:\s+)unknown|unknown(?-u:\s+)author)",
        r"|Unknown|UNKNOWN|Missing|MISSING|None|NONE|NA|N/A|Author\??(?:,(?-u:\s*)\[0000\])?",
        r")(?-u:\s*)\.?(?-u:\s*)$",
    ))
    .unwrap()
});

/// Java `StripAndStash.stripAuthorshipPlaceholders` (StripAndStash.java:1197-1208). A
/// trailing "Not applicable"/"Not given"/"Not known"/"Not recorded"/"Not found"
/// authorship placeholder (any case) is dropped silently, flagging `AUTHORSHIP_REMOVED`
/// so the bare name (with whatever real author text preceded the placeholder, if any)
/// still parses — spot-checked: "Aus bus Smith Not given" -> authors=["Smith"],
/// warnings=["authorship placeholder removed"]; "Aus bus Not applicable" -> no author,
/// same warning.
fn strip_authorship_placeholders(ctx: &mut ParseContext, s: String) -> String {
    let s = strip_bracketed_placeholder(&s, &mut ctx.name, false);
    match find_placeholder(&s) {
        Some(start) => {
            ctx.name.add_warning(warnings::AUTHORSHIP_REMOVED);
            java_trim(&s[..start]).to_string()
        }
        None => s,
    }
}

/// The name string without a trailing authorship placeholder, for Preflight's placeholder-name
/// check: "Ascidia zara author unknown" is a species whose author is unknown, not an "unknown"
/// placeholder taxon. A placeholder that is the whole string stays.
pub(crate) fn without_authorship_placeholder(s: &str) -> &str {
    find_placeholder(s).map_or(s, |start| &s[..start])
}

/// "unknown" in lower case after the basionym's bracket, "(Z. Wang et al.) unknown" (#153): no
/// epithet can stand there, unlike after the name ("Spectrobasis unknown").
static UNKNOWN_AFTER_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\)(?-u:[\s,]*)(unknown)(?-u:\s*)\.?(?-u:\s*)$").unwrap());

/// A basionym bracket holding only a placeholder, "(unknown) C. Agardh", "(Unknown)", "(author
/// unknown)" (#153), before the combination's author or, in a separate authorship, alone.
static BRACKETED_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|(?-u:\s+))\((?-u:\s*)(?:(?i:unknown|author(?-u:\s+)unknown|unknown(?-u:\s+)author|not(?-u:\s+)known)|Missing|MISSING)(?-u:\s*)\)(?-u:\s*)(\p{Lu}|$)").unwrap()
});

/// The name string without a [`BRACKETED_PLACEHOLDER`], for Preflight's placeholder-name check:
/// "Stilophora clathrata (unknown) C. Agardh" is no "unknown" placeholder taxon.
pub(crate) fn without_bracketed_placeholder(s: &str) -> Cow<'_, str> {
    match BRACKETED_PLACEHOLDER.captures(s) {
        Some(caps) if !caps[1].is_empty() => {
            let whole = caps.get(0).unwrap();
            let rest = caps.get(1).unwrap();
            Cow::Owned(format!("{} {}", &s[..whole.start()], &s[rest.start()..]))
        }
        _ => Cow::Borrowed(s),
    }
}

/// Drops a [`BRACKETED_PLACEHOLDER`], flagging [`warnings::AUTHORSHIP_REMOVED`].
fn strip_bracketed_placeholder(s: &str, name: &mut ParsedName, alone: bool) -> String {
    let Some(caps) = BRACKETED_PLACEHOLDER
        .captures(s)
        .filter(|caps| alone || !caps[1].is_empty())
    else {
        return s.to_string();
    };
    name.add_warning(warnings::AUTHORSHIP_REMOVED);
    let whole = caps.get(0).unwrap();
    let rest = caps.get(1).unwrap();
    java_trim(&format!("{} {}", &s[..whole.start()], &s[rest.start()..])).to_string()
}

/// A lone lower-case particle after the name, an author's name cut short ("de", 28 ChecklistBank
/// authorships; "Del." and "Ten." are Delile and Tenore).
static LONE_PARTICLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:[\s,]*\s)(?:de|del|da|du|van|von)(?-u:\s*)$").unwrap());

/// Where an [`AUTHORSHIP_PLACEHOLDER`] starts — unless it answers a label ("Type: Unknown."),
/// which says nothing about the authorship. A [`LONE_PARTICLE`] counts only after an epithet: right
/// after the genus or a rank marker it is the epithet (`Eresus da` under a species rank hint).
fn find_placeholder(s: &str) -> Option<usize> {
    AUTHORSHIP_PLACEHOLDER
        .find(s)
        .map(|m| m.start())
        .filter(|&start| !s[..start].ends_with(':'))
        .or_else(|| {
            UNKNOWN_AFTER_BRACKET
                .captures(s)
                .map(|c| c.get(1).unwrap().start())
        })
        .or_else(|| {
            let start = LONE_PARTICLE.find(s)?.start();
            let words: Vec<&str> = s[..start].split_whitespace().collect();
            match words.as_slice() {
                [] => Some(start),
                [_genus] => None,
                [.., last] => rank_of_marker(last.trim_end_matches('.'))
                    .is_none()
                    .then_some(start),
            }
        })
}

/// [`strip_authorship_placeholders`] for a separately supplied authorship, where the placeholder
/// usually IS the whole string ("Missing", "Not specified") — so it is matched against a
/// space-padded copy. (On the name string a placeholder must follow the name: "None" alone is a
/// name.)
pub(crate) fn strip_authorship_placeholder(authorship: &str, name: &mut ParsedName) -> String {
    let authorship = strip_bracketed_placeholder(authorship, name, true);
    let padded = format!(" {authorship}");
    if let Some(start) = find_placeholder(&padded) {
        name.add_warning(warnings::AUTHORSHIP_REMOVED);
        return java_trim(&padded[..start]).to_string();
    }
    authorship
}

/// "not validly publ." / "not validly published" / "not effectively published" after the
/// authorship: a nomenclatural status (nom. inval.), not an author — 3.7k ChecklistBank names, e.g.
/// `Bridelia scleroneuroides var. typica Gehrm., not validly publ.`. Rust-only: Java read it as a
/// second author.
static NOT_VALIDLY_PUBLISHED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:[\s,]*\s)(not(?-u:\s+)(?:validly|effectively)(?-u:\s+)publ(?:ished|\.)?)(?-u:\s*)$",
    )
    .unwrap()
});

/// A remark on the status of the name after its authors, without the `nom.` that would mark it:
/// `Gand., opus utique oppr.` (a suppressed work, ICN Art. 34), `Kosterm., Later homonym of a fossil
/// name.`, `Jones isonym`, `Smith [preocc.]`, `Ruiz & Pav., no type indicated.`. Rust-only: each was
/// one more author, or part of the last.
static STATUS_REMARK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?:^|(?-u:[\s,;]*\s))[\[(]?(",
        r"op(?:us|era|\.)(?-u:\s+)utique(?-u:\s+)oppr(?:\.|essum|essa)?",
        r"|(?:(?:later|earlier|junior|senior|primary|secondary)(?-u:\s+)){0,2}homonym(?:(?-u:\s+)of(?-u:\s+)[^()\[\]\d]{3,60})?\.?",
        r"|isonym\.?|pra?eocc(?:upied|\.)?",
        r"|(?:no|without)(?-u:\s+)type(?:(?-u:\s+)(?:indicated|designated|cited))?\.?",
        r")[\])]?(?-u:\s*)$",
    ))
    .unwrap()
});

fn strip_not_validly_published(ctx: &mut ParseContext, s: String) -> String {
    strip_not_validly_published_note(&s, &mut ctx.name)
}

/// Moves a trailing [`NOT_VALIDLY_PUBLISHED`] status or [`STATUS_REMARK`] into the nomenclatural note, verbatim — once:
/// sources repeat it in the separate authorship. The status always follows an author or a name,
/// so no padding is needed.
pub(crate) fn strip_not_validly_published_note(s: &str, name: &mut ParsedName) -> String {
    if let Some(caps) = NOT_VALIDLY_PUBLISHED
        .captures(s)
        .or_else(|| STATUS_REMARK.captures(s))
    {
        let note = caps.get(1).unwrap().as_str();
        if !name
            .nomenclatural_note
            .as_deref()
            .is_some_and(|existing| contains_words(existing, note))
        {
            name.add_nomenclatural_note(note);
        }
        return java_trim(&s[..caps.get(0).unwrap().start()]).to_string();
    }
    s.to_string()
}

// ---- Step 32: stripTrailingSpeciesWord ----

/// Java TRAILING_SPECIES_WORD_TEST (StripAndStash.java:354-355):
/// `^[\p{Lu}][\p{Ll}]+\s+species\s*\.?$`, no flags. Has `\p{Lu}`/`\p{Ll}` (always
/// Unicode) and `\s` (x2) -> only `\s` ASCII-scoped (atom-only, not whole-wrap). Called
/// via `.matches()`, but the pattern already opens with `^` and closes with `$` -> no
/// change needed. Gates the strip to a bare "Title word" + " species[.]" shape only, so a
/// real binomial ("Genus species alba") is never mistaken for this placeholder form.
static TRAILING_SPECIES_WORD_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{Lu}][\p{Ll}]+(?-u:\s+)species(?-u:\s*)\.?$").unwrap());

/// Java TRAILING_SPECIES_WORD (StripAndStash.java:356): `\s+species\s*\.?$`, no flags.
/// Has `\s` (x2), no `\p{...}`, no unescaped wildcard (the `\.` is an escaped literal) ->
/// whole-wrap ASCII scope. No lookaround/backreference -> plain `regex` crate.
static TRAILING_SPECIES_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s+species\s*)\.?$").unwrap());

/// Java `StripAndStash.stripTrailingSpeciesWord` (StripAndStash.java:1210-1218). A
/// trailing " species"/" species." on an otherwise-bare Title-cased uninomial ("Abies
/// species", "Abies species.") drops the word, producing a plain monomial — spot-checked:
/// both forms -> `uninomial="Abies"` (no rank/INFORMAL marker stashed here; that
/// classification happens in the tokenizer/Assemble).
fn strip_trailing_species_word(_ctx: &mut ParseContext, s: String) -> String {
    if TRAILING_SPECIES_WORD_TEST.is_match(&s) {
        if let Some(m) = TRAILING_SPECIES_WORD.find(&s) {
            return java_trim(&s[..m.start()]).to_string();
        }
    }
    s
}

// ---- Step 33: stripProParte ----

/// Java PRO_PARTE (StripAndStash.java:229-231): `\s*,\s*(?:pro\s+parte|p\.\s*p\.[A-Z]?)\s*$`,
/// `Pattern.CASE_INSENSITIVE`. Has `\s` (x5), no `\p{...}`, no unescaped wildcard (dots
/// escaped) -> whole-wrap ASCII scope; the positive class `[A-Z]` sits inside the wrap
/// too, so under `(?i)` it folds ASCII-only (matching Java's default CASE_INSENSITIVE,
/// which is ASCII-only unless UNICODE_CASE is also set — it isn't here). No
/// lookaround/backreference -> plain `regex` crate. Rust-only: without the comma too ("Aconitum
/// gracile Rchb. pro parte", "Rchb. p.p.") and as "pro max./maj./min. parte", also abbreviated
/// ("Angelica p. min. p.", #136).
static PRO_PARTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:(?:\s*,\s*|\s+)(?:in\s+part|partim|pro(?:\s+(?:max|maj|min)\.?)?\s+parte|p\.\s*(?:(?:max|maj|min)\.\s*)?p\.[A-Z]?)\s*)$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripProParte` (StripAndStash.java:1220-1229). A trailing ",
/// pro parte" / ", p.p." (optionally suffixed by a single capital letter, e.g. "p.p.A")
/// "in part" taxonomic-concept qualifier is stripped silently, flagging doubtful —
/// spot-checked: "Aus bus Smith, pro parte" -> authors=["Smith"], doubtful=true, no note
/// text added (this step never touches `taxonomicNote`).
/// A sensu / auct. / sec. note keyword, which a trailing "p.p." then qualifies.
static NOTE_KEYWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b(?:sensu|auctt?|auctorum|sec)\b)").unwrap());

fn strip_pro_parte(ctx: &mut ParseContext, s: String) -> String {
    if let Some(m) = PRO_PARTE.find(&s) {
        // "sensu Turcz., p.p.": the note's own "in part", kept in it, as in a separate authorship
        if NOTE_KEYWORD.is_match(&s[..m.start()]) {
            return s;
        }
        ctx.name.doubtful = true;
        return java_trim(&s[..m.start()]).to_string();
    }
    s
}

// ---- Step 34: stripProSpAnnotation ----

/// Java PRO_SP_ANNOTATION (StripAndStash.java:232-234):
/// `\s+\(\s*pro\s+(?:sp|spec|syn|hyb)\b\.?\s*\)\s*\.?\s*$`, `Pattern.CASE_INSENSITIVE`.
/// Has `\s` (x5) and `\b`, no `\p{...}`, no unescaped wildcard (parens/dots escaped) ->
/// whole-wrap ASCII scope. No lookaround/backreference -> plain `regex` crate.
static PRO_SP_ANNOTATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\s+\(\s*pro\s+(?:sp|spec|syn|hyb)\b\.?\s*\)\s*\.?\s*)$").unwrap()
});

/// Java `StripAndStash.stripProSpAnnotation` (StripAndStash.java:1231-1239). A trailing
/// " (pro sp.)" / " (pro spec.)" / " (pro syn.)" / " (pro hyb.)" botanical "given as"
/// annotation is stripped silently, working-string only — spot-checked: "Aus bus (pro
/// sp.)" -> `specificEpithet="bus"`, no doubtful flag, no warning, no note.
fn strip_pro_sp_annotation(_ctx: &mut ParseContext, s: String) -> String {
    if let Some(m) = PRO_SP_ANNOTATION.find(&s) {
        return java_trim(&s[..m.start()]).to_string();
    }
    s
}

// ---- Step 35: stripApprovedLists ----

/// Java APPROVED_LISTS (StripAndStash.java:235-237):
/// `\s*\(\s*Approved\s+Lists\s+\d{4}\s*\)\s*\.?\s*$`, `Pattern.CASE_INSENSITIVE`. Has `\s`
/// (x6) and `\d`, no `\p{...}`, no unescaped wildcard -> whole-wrap ASCII scope. No
/// lookaround/backreference -> plain `regex` crate. Rust-only: a comma before the year
/// (`(Approved Lists, 1980)`, 273 ChecklistBank rows), and an emendation after it (`Lee et al. 1979
/// (Approved Lists 1980) emend. Kim 2000`, 301 rows), which Java left for the authors.
static APPROVED_LISTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:(?:\s*\(|,?\s+)\s*Approved\s+Lists,?\s+(\d{4})\s*\)?\s*\.?\s*)(?:,?(?-u:\s*)(emend\b.*))?$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripApprovedLists` (StripAndStash.java:1241-1249). A trailing "
/// (Approved Lists YYYY)" bacterial-code annotation is stripped from the working string. Java
/// dropped it silently; it says the name is validly published by its inclusion in the Approved
/// Lists of Bacterial Names (ICNP Rule 24a), so it is kept as the nomenclatural note "Approved
/// Lists 1980".
fn strip_approved_lists(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = APPROVED_LISTS.captures(&s) {
        ctx.approved_lists = true;
        ctx.name
            .add_nomenclatural_note(&format!("Approved Lists {}", &caps[1]));
        let before = java_trim(&s[..caps.get(0).unwrap().start()]);
        // the emendation that follows is left to the taxonomic-note step
        return match caps.get(2) {
            Some(emend) => format!("{before} {}", emend.as_str()),
            None => before.to_string(),
        };
    }
    s
}

// ---- Step 36: stripMihi ----

/// Java MIHI_TEST (StripAndStash.java:345): `(?i).*\bmihi\b.*`, no
/// `UNICODE_CHARACTER_CLASS`. RESTRUCTURED: called via `.matches()` on a `.*CORE.*` shape
/// -> equivalent to an unanchored `is_match` on CORE alone (same restructuring as
/// `MANUSCRIPT_KEYWORD` in batch 2). `\b` (x2) ASCII-scoped.
static MIHI_TEST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\bmihi\b)").unwrap());

/// Java MIHI (StripAndStash.java:346): `(?i)\s+mihi\.?(?=\s|$)`, no
/// `UNICODE_CHARACTER_CLASS`. Trailing lookahead (boundary not consumed, so e.g. "Genus
/// species mihi var. epithet mihi" strips BOTH occurrences — the separator before "var."
/// survives the first match to bound the next one) -> `fancy_regex`. `fancy_regex` has no
/// ASCII mode -> `\s` spelled out as the literal ASCII whitespace set. No possessive
/// quantifier in this pattern.
static MIHI: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"(?i)[ \t\n\x0B\f\r]+mihi\.?(?=[ \t\n\x0B\f\r]|$)").unwrap());

/// Java `StripAndStash.stripMihi` (StripAndStash.java:1251-1266). Latin "mihi" ("by me"),
/// a self-attribution placeholder some authors used in place of a real authorship, is
/// stripped wherever it occurs (trailing OR mid-string, per `MIHI`'s non-consuming
/// lookahead) with an `AUTHORSHIP_REMOVED` warning — but ONLY when something actually
/// changed: Java's `if (!s.equals(before))` structural-equality guard (mirrored here via
/// `after != before`) means a "mihi" that satisfies `MIHI_TEST`'s loose `\bmihi\b` gate
/// but doesn't sit in `MIHI`'s required `<whitespace>mihi<whitespace-or-EOS>` position
/// (e.g. as the very first word, with no leading separator to match `\s+`) leaves the
/// string untouched and fires no warning — spot-checked: "Aus bus mihi" ->
/// warnings=["authorship placeholder removed"], "Aus bus mihi. Smith" -> same warning,
/// authors=["Smith"] (mid-string strip splices the surrounding text back together).
fn strip_mihi(ctx: &mut ParseContext, s: String) -> String {
    if MIHI_TEST.is_match(&s) {
        let before = s.clone();
        let after = java_trim(&fancy_replace_all(&MIHI, &s, |_| String::new())).to_string();
        if after != before {
            ctx.name.add_warning(warnings::AUTHORSHIP_REMOVED);
        }
        return after;
    }
    s
}

// ---- Step 37: normaliseAnon ----

/// Java ANON_UPPER (StripAndStash.java:347): `(?<=\s)Anon\b\.?`, no flags (case-sensitive
/// literal "Anon", not `(?i)`). LOOKBEHIND -> `fancy_regex`. `\s` spelled out ASCII
/// (`fancy_regex` has no ASCII mode); `\b` stays `fancy_regex`'s Unicode-default word
/// boundary (the same forced, vanishingly-rare divergence documented at `STRAIN_DESIGNATION`
/// in batch 1 — Java's own `\b` here is ASCII-only, `fancy_regex` has no ASCII `\b`
/// option). No possessive quantifier.
static ANON_UPPER: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"(?<=[ \t\n\x0B\f\r])Anon\b\.?").unwrap());

/// Java ANON_LOWER (StripAndStash.java:348): `(?<=\s)anon\b(?!\.)`, no flags
/// (case-sensitive literal "anon"). LOOKBEHIND + trailing NEGATIVE LOOKAHEAD (excludes an
/// "anon." that's already dotted, so `ANON_UPPER`/this step never double-append a second
/// dot) -> `fancy_regex`, same ASCII-`\s`-spelled-out / default-`\b` reasoning as
/// `ANON_UPPER`. No possessive quantifier.
static ANON_LOWER: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"(?<=[ \t\n\x0B\f\r])anon\b(?!\.)").unwrap());

/// Java `StripAndStash.normaliseAnon` (StripAndStash.java:1268-1274). Working-string-only
/// (no `ctx.name` mutation, no warnings): TWO sequential, UNCONDITIONAL replacements —
/// title-case "Anon"/"Anon." and lower-case "anon" (not already followed by a dot) both
/// normalise to the canonical lower-case "anon." so the authorship
/// parser captures it as a real anonymous-author token. Alone in an author slot the authorship
/// parser turns any spelling of it into `Authorship::anonymous` (no author string, rendered per
/// code); this spelling survives where it stays a string — an ex author ("Anon. ex Schltdl."),
/// a team member, or the anonymous work an in-citation names ("Swainson in Anon. 1837" ->
/// publishedIn "anon. 1837").
fn normalise_anon(_ctx: &mut ParseContext, s: String) -> String {
    normalise_anon_str(&s)
}

/// [`normalise_anon`] for any string — also run on a separately supplied authorship, which Java
/// left as written, so the same author came out as "Anon." or "anon." depending on the column.
fn normalise_anon_str(s: &str) -> String {
    let s = fancy_replace_all(&ANON_UPPER, s, |_| "anon.".to_string());
    fancy_replace_all(&ANON_LOWER, &s, |_| "anon.".to_string())
}

/// "et al." glued into one word: `etal`, `Etal`, `etal.` (`Bianchi etal. 2015`, `Ahrens, Bazzato,
/// Lopez, etal, 2026`, `Fang & etal, 2007`). Whole word only, so `Étallon` stays a surname.
/// Rust-only: Java read it as a surname of its own or stopped parsing at it (30 ChecklistBank rows).
static GLUED_ET_AL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\s)[Ee]tal\b\.?").unwrap());

/// "et al." capitalised: `Wilson Et Al., 2013`, `ET AL.`, `et Al.` (2,508 ChecklistBank rows). The
/// authorship parser knows only the lower-case "al." and took "Al." for an author.
static CAPITALISED_ET_AL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\s)(?:Et|ET|et)(?-u:\s+)(?:Al|AL)\b\.?|(\s)(?:Et|ET)(?-u:\s+)al\b\.?").unwrap()
});

/// "And others" written out, in Latin, English or Spanish: `Smith et alii`, `Smith and others`, `Smith
/// y col.` The last word was an author.
static AND_OTHERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s+)(?:(?:and|&|et)(?-u:\s+)(?:others\b|alii\b|aliis\b|coll?\.)|y(?-u:\s+)(?:col\.|cols\.|otros\b))").unwrap()
});

/// Spell a glued [`GLUED_ET_AL`] or a [`CAPITALISED_ET_AL`] as "et al.", which the authorship
/// parser reads as the closing "al." author — the "&"/"and" some sources put in front of it is
/// then read as the "et".
fn normalise_glued_et_al(_ctx: &mut ParseContext, s: String) -> String {
    normalise_glued_et_al_str(&s)
}

/// [`normalise_glued_et_al`] for any string — also run on a separately supplied authorship.
fn normalise_glued_et_al_str(s: &str) -> String {
    let s = GLUED_ET_AL.replace_all(s, "${1}et al.");
    let s = CAPITALISED_ET_AL.replace_all(&s, "${1}${2}et al.");
    AND_OTHERS.replace_all(&s, " et al.").into_owned()
}

// ---- Step 38: stripColonConceptReference ----

/// Java COLON_CONCEPT_REFERENCE (StripAndStash.java:238-240):
/// `\s*:\s+(\p{Lu}[^:]*,\s*\d{3,4})\s*\.?\s*$`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode `\s`/`\d`, ported verbatim. `[^:]` is a negated custom class, but
/// UNICODE_CHARACTER_CLASS means the whole pattern stays at the crate's Unicode default
/// anyway (no `(?-u:…)` anywhere), so the "invalid UTF-8 in byte mode" restriction that
/// forces atom-only scoping elsewhere in this file never comes up here. No
/// lookaround/backreference -> plain `regex` crate.
static COLON_CONCEPT_REFERENCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*:\s+(\p{Lu}[^:]*,\s*\d{3,4})\s*\.?\s*$").unwrap());

/// "in:" for "in" before a publication — `Henderson & Hodgson in: Hodgson & Henderson, 2000`,
/// `Mercado-Salas, 2013 In: Gutiérrez-Aguirre …`, `Young {in}: Young & Lu, 1988` — so the in-citation
/// step reads it, not [`COLON_CONCEPT_REFERENCE`] (~400 ChecklistBank authorships). Rust-only.
static IN_COLON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\s)(?:[Ii]n|\{in\}):(\s)").unwrap());

/// The two sanctioning authors (ICN Art. 15): Fries and Persoon.
static SANCTIONING_AUTHOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:Fr\.|Fries\b|Pers\.|Persoon\b)").unwrap());

/// A year closing the text before a colon: "Linnaeus, 1758: Fabricius, 1793".
static ENDS_IN_YEAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}[a-z]?\)?$").unwrap());

/// Java `StripAndStash.stripColonConceptReference` (StripAndStash.java:1276-1290). A
/// trailing ": Author, YYYY" botanical taxonomic-concept citation (e.g. "Vespa
/// emarginata Linnaeus, 1758: Fabricius, 1793" — the Linnaeus year is the original
/// publication, Fabricius is the sensu author) APPENDS the captured text to
/// `taxonomicNote`. The explicit ", YYYY" requirement keeps the simpler
/// ": SanctioningAuthor" form (e.g. "Boletus versicolor L. : Fr.", no year) out of this
/// strip — spot-checked: the Linnaeus/Fabricius example ->
/// `taxonomicNote="Fabricius, 1793"`, working string reduces to "Vespa emarginata
/// Linnaeus, 1758". Rust-only: "in:" is first read as "in" ([`IN_COLON`]), and a sanctioning
/// author after a colon with no year before it ("Bull. : Fr., 1821") is left for the authorship
/// parser — Java made "Fr., 1821" the taxonomic note.
fn strip_colon_concept_reference(ctx: &mut ParseContext, s: String) -> String {
    let s = IN_COLON.replace_all(&s, "${1}in${2}").into_owned();
    if let Some(caps) = COLON_CONCEPT_REFERENCE.captures(&s) {
        let note = java_trim(caps.get(1).unwrap().as_str()).to_string();
        let before = java_trim(&s[..caps.get(0).unwrap().start()]);
        // "Bull. : Fr., 1821" is Fries' sanctioning, for the authorship parser
        if SANCTIONING_AUTHOR.is_match(&note) && !ENDS_IN_YEAR.is_match(before) {
            return s;
        }
        ctx.name.add_taxonomic_note(&note);
        let whole = caps.get(0).unwrap();
        return java_trim(&s[..whole.start()]).to_string();
    }
    s
}

// ---- Shared helper: normaliseLeadingAuct (used by steps 39 and 43) ----

/// Java LEADING_AUCT (StripAndStash.java:310): `^(Auct)`, no flags — literal, case-
/// sensitive "Auct" prefix. No shorthand atoms (`\s`/`\d`/`\w`/`\b`/`\p{...}`) at all ->
/// nothing to scope, ported verbatim (same as `DAGGER`/`HTML_TAG` in batch 2). No
/// lookaround/backreference -> plain `regex` crate.
static LEADING_AUCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(Auct)").unwrap());

/// Java LEADING_AUCTT (StripAndStash.java:311): `^(Auctt)`, no flags. Same reasoning as
/// `LEADING_AUCT` -> ported verbatim, plain `regex` crate.
static LEADING_AUCTT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(Auctt)").unwrap());

/// Java's repeated `LEADING_AUCTT.matcher(LEADING_AUCT.matcher(x).replaceAll("auct"))
/// .replaceAll("auctt")` idiom (StripAndStash.java:1298, 1360): lower-cases a leading
/// title-case "Auct"/"Auctt" keyword to the canonical lower-case "auct."/"auctt."
/// convention (the trailing dot, if any, is untouched — already part of the input text).
/// Both `LEADING_AUCT`/`LEADING_AUCTT` are case-SENSITIVE, so this only fires on the
/// EXACT casing "Auct"/"Auctt" (capital A, the rest lower) — an all-lowercase note is
/// already correct and left alone, an ALL-CAPS note ("AUCTT.") is left untouched too
/// (neither pattern matches it) — spot-checked against the Java CLI oracle: "Aus bus
/// Auct." -> `taxonomicNote="auct."`, "Aus bus Auctt." -> `taxonomicNote="auctt."`.
/// Because the FIRST replacement already consumes (and lower-cases) any "Auct" prefix,
/// the second regex — which requires a literal capital "Auctt" — can only ever fire on
/// input that did NOT start with "Auct" in the first place, i.e. effectively never after
/// the first step runs; both steps are ported verbatim rather than collapsed into one,
/// since Java itself chains them this way at both call sites (`stripBracketedTaxNote`,
/// `stripTaxNote`) and a faithful port doesn't get to assume away a redundancy the
/// oracle itself carries.
fn normalise_leading_auct(note: &str) -> String {
    let step1 = LEADING_AUCT.replace(note, "auct");
    LEADING_AUCTT.replace(&step1, "auctt").into_owned()
}

// ---- Step 39: stripBracketedTaxNote ----

/// Java BRACKETED_TAX_NOTE (StripAndStash.java:123-125):
/// `\s*\[\s*((?:auctt?|sensu|sec|non|nec|misspelling|misapplied|misident)\b[^\]]*)\]\s*\.?\s*$`,
/// `Pattern.CASE_INSENSITIVE`, plus "auctorum" ("[auctorum]", see [`TAX_NOTE`]) and "not"
/// ("[not used as valid]", "[not Amphisbetia pulchella Vannucci-Mendes 1954]"), which Java
/// lacks and so read as authors. Rust-only as well: "lapsus" (`[lapsus, non-existent combination,
/// not Kolmer, 1985]`), and a bracket whose homonym note follows a remark after a comma or semicolon
/// (`[junior secondary homonym, nec Anthicus elegans Steven, 1806]`), taken whole: the note alone
/// left its bracket's opening half and the remark behind as authors. So is a bracket saying a
/// spelling is a misspelling or lapsus, whatever comes before (`[database misspelling]`,
/// `[Filograna auct. misspelling]`), which became authors (#112). `[^\]]` is a negated custom class -> stays OUTSIDE any
/// `(?-u:…)` (`SIC_WITH_COMMENT`/`BRACKETED_NOM_NOTE` precedent from batches 1-2) ->
/// atom-only `\s`/`\b` scoping, not whole-wrap. No lookaround/backreference -> plain
/// `regex` crate.
static BRACKETED_TAX_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\s*)\[(?-u:\s*)((?:auctt?|auctorum|sensu|sec|non|nec|not|misspelling|misapplied|misident|lapsus)\b[^\]]*|[^\[\]]*[,;](?-u:\s*)(?:non|nec|not)(?-u:\s)[^\[\]]*|[^\[\]]*\b(?:misspel\p{L}*|lapsus)\b[^\[\]]*)\](?-u:\s*)\.?(?-u:\s*)$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripBracketedTaxNote` (StripAndStash.java:1292-1304). A trailing
/// "[auctt. misspelling for Eunoe]"-style bracket introduced by a taxonomic-concept
/// keyword — the ENTIRE bracket content becomes the taxonomic note (whitespace-collapsed,
/// leading/trailing-trimmed, then leading "Auct"/"Auctt" lower-cased via
/// `normalise_leading_auct`) and APPENDS to `taxonomicNote` — spot-checked: "Eunoa bus
/// Smith [auctt. misspelling for Eunoe]" -> `taxonomicNote="auctt. misspelling for
/// Eunoe"`, authors=["Smith"].
fn strip_bracketed_tax_note(ctx: &mut ParseContext, s: String) -> String {
    let s = move_homonym_note_behind_year(&s);
    if let Some(caps) = BRACKETED_TAX_NOTE.captures(&s) {
        let trimmed = java_trim(caps.get(1).unwrap().as_str());
        let collapsed = WHITESPACE.replace_all(trimmed, " ");
        let note = normalise_leading_auct(&collapsed);
        ctx.name.add_taxonomic_note(&note);
        let whole = caps.get(0).unwrap();
        return java_trim(&s[..whole.start()]).to_string();
    }
    s
}

// ---- Step 40: stripParenTaxNote ----

/// A bracketed "sensu stricto" or "sensu lato" wherever it stands: after the authors
/// ("(Wollaston,1860) (s.str.)"), before them, or between two epithets ("Ammodramus caudacutus
/// (s.s.) diversus"). Rust-only: Java read it as an author, or the epithet after it as one. The
/// lower-case "s." keeps an author's initials ("(S. L. Schultes)") out.
static PAREN_SENSU_STRICTO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*)\((?-u:\s*)(s\.(?-u:\s*)(?:str|s|l|lat|ampl)\.?)(?-u:\s*)\)").unwrap()
});

/// Java PAREN_TAX_NOTE (StripAndStash.java:101-103):
/// `\s*\(\s*((?:nec|non|not)\s+[^)]+)\)\s*\.?\s*$`, `Pattern.CASE_INSENSITIVE` — extended
/// beyond Java with the concept keywords `auct`/`auctt`/`auctorum`/`sensu`/`sec` (the set the separate
/// authorship's `PAREN_NOTE` already strips), so WoRMS' `Gregariella splendida (sensu Reeve,
/// 1858)` keeps its note instead of reading `sensu Reeve` as the basionym author; and with "vide"
/// (`Örsted (vide Koren & Danielssen, 1876)`) and a "(synonym)" remark. `[^)]` is
/// a negated custom class -> atom-only `\s` scoping (same precedent as
/// `BRACKETED_TAX_NOTE` above). No lookaround/backreference -> plain `regex` crate.
static PAREN_TAX_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?-u:\s*)\((?-u:\s*)((?:nec|non|not)(?-u:\s+)[^)]+|(?:auctt?|auctorum|sensu|sec|vide|synonym)\b[^)]*)\)(?-u:\s*)\.?(?-u:\s*)$",
    )
    .unwrap()
});

/// The Rust-only concept-keyword branch of [`PAREN_TAX_NOTE`] (`auct`/`auctt`/`auctorum`/`sensu`/
/// `sec`/`vide`/`synonym`).
static PAREN_CONCEPT_NOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:auctt?|auctorum|sensu|sec|vide|synonym)\b").unwrap());
/// A standalone indeterminate rank-marker word (`sp.`, `spp.`, `spec.`, `species`, `indet.`).
static INDET_MARKER_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(?:spp?|spec|species|indet)(?-u:\b)").unwrap());

/// A note inside the bracket of a basionym authorship, after its author: `(Martynova, 1976 nec
/// Stach, 1954)`, `(Kieffer, 1894 sensu Spungis 1988)`. Group 1 is the author, group 2 the note.
static NOTE_IN_BASIONYM_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(([^()]*?\p{L}[^()]*?)[,;]?(?-u:\s+)((?i:nec|non|not|sensu|sec|auctt?\.?)(?-u:\s)[^()]*)\)").unwrap()
});

/// The same in square brackets, around the whole authorship (WoRMS): `[Webster, 1879, sensu
/// stricto]`, `[Grube, 1855, non Risso, 1826]`. The author part is a citation, capitalised and
/// ending in its year, so a remark in brackets stays the note it is as a whole: `[lapsus,
/// non-existent combination, not Kolmer, 1985]`, `[junior secondary homonym, nec …]`.
static NOTE_IN_SQUARE_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[(?-u:\s*)(\p{Lu}[^\[\]()]*?[,\s](?:1[5-9][0-9]{2}|20[0-9]{2})[a-z]?)[,;]?(?-u:\s+)((?i:nec|non|not|sensu|sec|auctt?\.?)(?-u:\s)[^\[\]]*)\]").unwrap()
});

/// A lowercase word, of a remark (`Reference for generic combination of Chalcis anselmi Girault,
/// 1930`) unless it is a particle of a surname (`delle Chiaje`).
static LOWERCASE_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\p{Ll}{3,}\b").unwrap());

/// Whether the author part of a [`NOTE_IN_SQUARE_BRACKET`] is a remark rather than a citation.
fn is_remark(author: &str) -> bool {
    LOWERCASE_WORD.find_iter(author).any(|w| {
        !matches!(
            w.as_str(),
            "van" | "von" | "der" | "den" | "del" | "della" | "delle" | "des" | "dos" | "das"
        )
    })
}

/// A second citation after a semicolon in a basionym bracket: `(Boulenger, 1890; Kramer, 1977)`.
/// Group 1 the first citation, ending in its year, group 2 the second.
static SECOND_CITATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(([^();]*\p{L}[^();]*?[,\s](?:1[789]\d\d|20[0-2]\d)[a-z]?)(?-u:\s*);(?-u:\s*)([^();]+)\)").unwrap()
});

/// A second citation in the bracket of a basionym is no co-author: `(Boulenger, 1890; Kramer, 1977)`
/// came out as the team Boulenger & Kramer with the second year an imprint year (#105). The
/// bracket keeps the first citation, the second is a taxonomic note.
fn split_second_citation(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = SECOND_CITATION.captures(&s) else {
        return s;
    };
    // where a basionym's bracket stands: at the start of an authorship or after an epithet, not
    // in the phrase of `Smilosicyopus sp (Theusen et al 2011; Ebner et al 2012)`
    let before = java_trim(&s[..caps.get(0).unwrap().start()]);
    let last = before
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or_default();
    let after_epithet = last.chars().count() > 2
        && last.chars().all(|c| c.is_lowercase() || c == '-')
        && !matches!(last, "spp" | "spec" | "species" | "indet");
    if !(before.is_empty() || after_epithet) {
        return s;
    }
    ctx.name.add_taxonomic_note(&collapse_whitespace(&caps[2]));
    let whole = caps.get(0).unwrap();
    format!(
        "{}({}){}",
        &s[..whole.start()],
        java_trim(&caps[1]),
        &s[whole.end()..]
    )
}

/// A bracketed author after the author of the combination, at the end: `… flavescens Quintanilla
/// (Saez)`. Group 1 what comes before the bracket, group 2 the bracket.
static TRAILING_BRACKET_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*(?-u:\s)(\p{Ll}[\p{Ll}\-]{2,})(?-u:\s+)\p{Lu}[\p{L}'\-]+\.?)(?-u:\s+)(\(\p{Lu}[\p{L}'.\-]*(?:(?-u:\s+)\p{Lu}[\p{L}'.\-]*)?\))(?-u:\s*)$").unwrap()
});

/// The same in a separately supplied authorship: `Quintanilla (Saez)`.
static TRAILING_BRACKET_AUTHOR_OF_AUTHORSHIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^((?-u:\s*)\p{Lu}[\p{L}'\-]+\.?)()(?-u:\s+)(\(\p{Lu}[\p{L}'.\-]*(?:(?-u:\s+)\p{Lu}[\p{L}'.\-]*)?\))(?-u:\s*)$").unwrap()
});

/// A basionym author in brackets after the combination author, `Quintanilla (Saez)`, `Fr. (L.)`
/// (MycoBank, for `Cordyceps militaris (L.) Fr.`), is the usual citation turned round; the two
/// were merged into one person, "Quintanilla Saez" (#105). Abbreviated, it is put the right way
/// round; else the bracket is left unparsed.
fn stash_trailing_bracket_author(ctx: &mut ParseContext, s: String) -> String {
    stash_bracket_author(ctx, s, &TRAILING_BRACKET_AUTHOR)
}

/// [`stash_trailing_bracket_author`] for a separately supplied authorship, which starts with the
/// author; a name string so is a genus and its subgenus (`Aus (Bus)`).
fn stash_trailing_bracket_author_of_authorship(ctx: &mut ParseContext, s: String) -> String {
    stash_bracket_author(ctx, s, &TRAILING_BRACKET_AUTHOR_OF_AUTHORSHIP)
}

fn stash_bracket_author(ctx: &mut ParseContext, s: String, re: &Regex) -> String {
    let Some(caps) = re.captures(&s) else {
        return s;
    };
    // the author follows an epithet, not a connector of a team or citation; the bracket holds a
    // surname, or Linnaeus's "L.", not a note ("Schust. (Non Herz.)") or the author's own initial
    // ("Costa (A.)")
    let bracket = &caps[3];
    let surname = bracket[1..].chars().nth(1).is_some_and(char::is_lowercase) || bracket == "(L.)";
    if matches!(&caps[2], "and" | "apud" | "von" | "van" | "del" | "della")
        || !surname
        || ANY_NOTE_KEYWORD.is_match(bracket)
    {
        return s;
    }
    let before = java_trim(&caps[1]);
    // abbreviated, "Fr. (L.)", both are authors; spelled out, "Quintanilla (Saez)", the bracket may
    // as well hold a subgenus ("Forel (Atopogyne)"), and is left unparsed rather than merged
    // — unless the name string has it the right way round: "Murrill (Peck)" beside "Boletinus
    // spectabilis (Peck) Murrill"
    let confirmed = ctx.original.contains(&format!("{bracket} {before}"));
    if !(bracket.ends_with(".)") || before.ends_with('.') || confirmed) {
        ctx.set_pending_unparsed(bracket);
        return before.to_string();
    }
    // the name before the combination author stays in front
    match before.rfind(char::is_whitespace) {
        Some(i) => format!("{} {bracket} {}", &before[..i], before[i..].trim_start()),
        None => format!("{bracket} {before}"),
    }
}

/// A note keyword anywhere, a homonym's too.
static ANY_NOTE_KEYWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:sensu|auctt?|non|nec|not)\b").unwrap());

/// What makes the author part of a [`NOTE_IN_BASIONYM_BRACKET`] a note too: `(Of American Authors,
/// not Börner, 1901)`.
static NOTE_LEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[Oo]f(?-u:\s)|(?i:auctt?)\b)").unwrap());

/// Takes a note out of the bracket of a basionym authorship, which it broke: the note pattern took
/// it from its keyword to the end, closing bracket included, and the bracketed author became the
/// combination author, `(Martynova, 1976` (#95). The bracket keeps the author, the note goes to
/// the taxonomic note. An author part that is a note itself takes the whole bracket along. A square
/// bracket is kept the same way, `[Webster, 1879, sensu stricto]` (#111).
fn split_note_from_basionym_bracket(ctx: &mut ParseContext, s: String) -> String {
    let (caps, open, close) = match NOTE_IN_BASIONYM_BRACKET.captures(&s) {
        Some(caps) => (caps, '(', ')'),
        None => match NOTE_IN_SQUARE_BRACKET.captures(&s) {
            Some(caps) if !is_remark(&caps[1]) => (caps, '[', ']'),
            _ => return s,
        },
    };
    let whole = caps.get(0).unwrap();
    // a bracket inside a note is part of it: "sensu Hansen, 1913 (partim.; not Sars, 1882)"
    if ANY_NOTE_KEYWORD.is_match(&s[..whole.start()]) {
        return s;
    }
    let author = java_trim(&caps[1]);
    let (kept, note) = if NOTE_LEAD.is_match(author) {
        (String::new(), format!("{author}, {}", java_trim(&caps[2])))
    } else {
        (
            format!("{open}{author}{close}"),
            java_trim(&caps[2]).to_string(),
        )
    };
    ctx.name.add_taxonomic_note(&collapse_whitespace(&note));
    let out = format!("{}{kept}{}", &s[..whole.start()], &s[whole.end()..]);
    collapse_whitespace(java_trim(&out))
}

/// Java `StripAndStash.stripParenTaxNote` (StripAndStash.java:1334-1344). A trailing
/// "(nec/non/not …, YYYY)" parenthesised homonym citation — the WHOLE bracket wraps the
/// note (unlike step 40's sibling `PAREN_NOTE`/`LEADING_HOMONYM_PAREN`, ported further down
/// this file as part of `strip_authorship_markers` — those handle a homonym citation
/// embedded inside an authorship span, not this end-anchored standalone form) — APPENDS the
/// captured text (verbatim, trimmed) to `taxonomicNote` — spot-checked: "Aus bus Smith (non
/// Foo, 1850)" -> `taxonomicNote="non Foo, 1850"`, authors=["Smith"].
/// A parenthesised taxonomic note before the author on the name string — "… var. nelsonii (auct.)
/// Baker", "… (sensu Mereschkowsky, 1878) Jankowski, 1992": group 1 the note, group 2 the first
/// letter of the author it is followed by. The keyword alone is case-insensitive.
static PAREN_NOTE_BEFORE_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s\(\s*((?i:auctt?|auctorum|sensu|sec)\b[^)]*)\)\s*(\p{Lu})").unwrap()
});

/// A parenthesised homonym note followed by a sensu note, "(non Scacchi, 1836) sensu Zibrowius,
/// 1968": together the taxonomic note, verbatim, as in a separate authorship.
static PAREN_HOMONYM_THEN_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\s(\(\s*(?i:non|nec|not)\s[^)]+\)\s*(?i:sensu|auct|sec)\b.*)$").unwrap()
});

/// "(auct.) auct.": the bracketed note only repeats the one that follows.
static PAREN_AUCT_REPEATED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s\(\s*(?i:auctt?\.?|auctorum)\s*\)\s*((?i:auct))").unwrap());

/// Two alternative (sub)genera in the bracket after the genus, "Cyclostoma (Cyclophorus vel
/// Leptopoma) thersites Shuttleworth 1852": group 1 = the genus, group 2 = the alternatives,
/// group 3 = the rest from the epithet on.
static ALTERNATIVE_SUBGENERA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+)\s+\((\p{Lu}\p{Ll}+(?:\s+vel\s+\p{Lu}\p{Ll}+)+)\)\s+(\p{Ll}.*)$")
        .unwrap()
});

/// See [`ALTERNATIVE_SUBGENERA`]: the bracket is a taxonomic note, not the subgenus it would be
/// with one word, and not the basionym author it was read as.
fn strip_alternative_subgenera(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = ALTERNATIVE_SUBGENERA.captures(&s) else {
        return s;
    };
    ctx.name
        .add_taxonomic_note(&WHITESPACE.replace_all(&caps[2], " "));
    format!("{} {}", &caps[1], &caps[3])
}

fn strip_paren_tax_note(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = PAREN_SENSU_STRICTO.captures(&s) {
        ctx.name
            .add_taxonomic_note(&WHITESPACE.replace_all(caps.get(1).unwrap().as_str(), " "));
        let whole = caps.get(0).unwrap();
        let s = format!("{} {}", java_trim(&s[..whole.start()]), &s[whole.end()..]);
        return strip_paren_tax_note(ctx, java_trim(&s).to_string());
    }
    if let Some(caps) = PAREN_AUCT_REPEATED.captures(&s) {
        let (whole, next) = (caps.get(0).unwrap(), caps.get(1).unwrap());
        let s = format!("{} {}", java_trim(&s[..whole.start()]), &s[next.start()..]);
        return strip_paren_tax_note(ctx, s);
    }
    // the two shapes a separate authorship already reads as notes, alike on the name string
    if let Some(caps) = PAREN_HOMONYM_THEN_NOTE.captures(&s) {
        let note = collapse_whitespace(java_trim(caps.get(1).unwrap().as_str()));
        ctx.name.add_taxonomic_note(&note);
        return java_trim(&s[..caps.get(0).unwrap().start()]).to_string();
    }
    if let Some(caps) = PAREN_NOTE_BEFORE_AUTHOR.captures(&s) {
        let note = WHITESPACE.replace_all(java_trim(caps.get(1).unwrap().as_str()), " ");
        ctx.name.add_taxonomic_note(&normalise_leading_auct(&note));
        let whole = caps.get(0).unwrap();
        let author = caps.get(2).unwrap().start();
        return format!("{} {}", java_trim(&s[..whole.start()]), &s[author..]);
    }
    if let Some(caps) = PAREN_TAX_NOTE.captures(&s) {
        let whole = caps.get(0).unwrap();
        // A provisional `Genus sp. a (sensu Eagle)` keeps its concept citation in the phrase: it
        // tells whose "sp. a" this is, so it is part of the designation.
        if PAREN_CONCEPT_NOTE.is_match(caps.get(1).unwrap().as_str())
            && INDET_MARKER_WORD.is_match(&s[..whole.start()])
        {
            return s;
        }
        let note = normalise_leading_auct(java_trim(caps.get(1).unwrap().as_str()));
        ctx.name.add_taxonomic_note(&note);
        return java_trim(&s[..whole.start()]).to_string();
    }
    s
}

/// `sp. inc.` (species incerta) or `sp. inq.` (species inquirenda) after an epithet: a note on the
/// species, not the marker of an unnamed one: `Munidopsis aries sp. inc. (A. Milne Edwards,
/// 1880)` (#252). Groups: the name (none at the start of a separate authorship), the note, the
/// rest.
static SPECIES_STATUS_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^((?:.*(?-u:\s)\p{Ll}[\p{L}\-]*)?)(?-u:\s+)(sp\.(?-u:\s*)(?:inc|inq)\.)((?-u:\s+).*)?$",
    )
    .unwrap()
});

/// Rust-only: see [`SPECIES_STATUS_NOTE`]. The note goes to the taxonomic note, an authorship after
/// it stays the species', in the name string or a separate authorship.
fn strip_species_status_note(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = SPECIES_STATUS_NOTE.captures(&s) else {
        return s;
    };
    ctx.name
        .add_taxonomic_note(&WHITESPACE.replace_all(&caps[2], " "));
    format!("{}{}", &caps[1], caps.get(3).map_or("", |m| m.as_str()))
}

// ---- Step 41: stripSensuLatoRemainder ----

/// Java SENSU_LATO_REMAINDER (StripAndStash.java:91-92):
/// `\s+(s\.\s*l\.?|s\.\s*lat\.?|s\.\s*str\.?|s\.\s*ampl\.?)\s+(\S.*?)\s*$`, no flags
/// (deliberately case-sensitive — the Java comment: the marker is lower-case "s", so
/// uppercase author initials like "S. L. Schultes" are never mistaken for it). Has `\s`
/// (many) AND an unescaped wildcard `.` (inside the lazy `.*?`) -> atom-only ASCII
/// scoping (never whole-wrap, matching `MISSING_GENUS_NOTE_KEYWORD`'s precedent: whole-
/// wrapping would also flip `.`'s Unicode-scalar-vs-byte meaning). `\S` (negated
/// shorthand) CANNOT be ASCII-scoped at all — `(?-u:\S)` is rejected by `regex-syntax` with
/// the identical "pattern can match invalid UTF-8" error as a negated custom class (
/// confirmed empirically; same restriction as `[^…]`, just for the shorthand spelling) ->
/// `\S` stays at the crate's Unicode default, unscoped, like every other
/// can't-be-ASCII-scoped atom in this file. The lazy `.*?` needs no `fancy_regex`: the
/// plain `regex` crate is a Pike's-VM/Thompson-NFA linear-time automaton that natively
/// supports non-greedy quantifiers (laziness is a match-preference rule the automaton
/// applies directly, not a backtracking construct) — no lookaround/backreference at all
/// here -> plain `regex` crate.
static SENSU_LATO_REMAINDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\s+)(s\.(?-u:\s*)l\.?|sl\.|s\.(?-u:\s*)lat\.?|s\.(?-u:\s*)str\.?|s\.(?-u:\s*)ampl\.?)(?-u:\s+)(\S.*?)(?-u:\s*)$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripSensuLatoRemainder` (StripAndStash.java:1306-1318). A
/// mid-string "s.l."/"s.lat."/"s.str."/"s.ampl." marker followed by trailing junk that
/// isn't part of the name (e.g. a truncated re-citation after a dash) — the marker
/// (whitespace-removed, lower-cased) APPENDS to `taxonomicNote` and the trailing junk
/// (trimmed) is parked in `ctx.pending_unparsed` (first-writer-wins), populated faithfully
/// for the downstream stages that consume it — spot-checked:
/// "Asplenium trichomanes L. s.lat. - Asplen trich" -> `taxonomicNote="s.lat."`,
/// `unparsed="- Asplen trich"` (the `unparsed` JSON field itself, like `state=PARTIAL`, is
/// assembled by Pipeline/Assemble from `pending_unparsed` — this step
/// only needs to stash the pending value). Rust-only: the dotless "sl." for "s.l." (#251), and an
/// indetermined species after the marker stays the name's ([`INDET_AFTER_SENSU`]).
fn strip_sensu_lato_remainder(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = SENSU_LATO_REMAINDER.captures(&s) {
        let marker = caps.get(1).unwrap().as_str();
        let mut note = WHITESPACE.replace_all(marker, "").to_lowercase();
        if note == "sl." {
            note = "s.l.".to_string();
        }
        let remainder = java_trim(caps.get(2).unwrap().as_str()).to_string();
        let whole = caps.get(0).unwrap();
        // a concept note after the marker continues it, both as written, as a separate authorship
        // has them: "Acacia acinacea s.l. sensu Maslin (1996)" (#145)
        if SENSU_LATO_NOTE_TAIL.is_match(&remainder) {
            ctx.name
                .add_taxonomic_note(&format!("{marker} {remainder}"));
            return java_trim(&s[..whole.start()]).to_string();
        }
        ctx.name.add_taxonomic_note(&note);
        let name = java_trim(&s[..whole.start()]);
        if !name.is_empty() && INDET_AFTER_SENSU.is_match(&remainder) {
            return format!("{name} {remainder}");
        }
        // Rust-only: the authorship after a marker straight behind the epithet (or genus) stays for the
        // authorship parser ("Acantholimon ulicinum s.l. (Schultes) Boiss."); Java left it unparsed.
        // After an author it is the concept's ("Inocybe tarda Kühner s. str. Stangl").
        let after_epithet = !name.contains(' ')
            || name
                .split_whitespace()
                .last()
                .is_some_and(|w| w.chars().all(char::is_lowercase));
        if after_epithet && AUTHORSHIP_START.is_match(&remainder) {
            return format!("{name} {remainder}");
        }
        ctx.set_pending_unparsed(&remainder);
        return name.to_string();
    }
    s
}

/// The marker of an indetermined species after a sensu note, the species of the genus in that
/// sense, not text left over: "Mangelia s.l. sp.", "Mangelia sl. sp.", "Aus s.s. sp.1" (#251). It
/// stays in the name, which is read as "Mangelia sp." is. Not in a separate authorship ("s. l.
/// sp."), where it would become an author: there it stays unparsed.
static INDET_AFTER_SENSU: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:spp?|spec|species)(?:\.|(?-u:\s)|$)").unwrap());

/// A concept note continuing a [`SENSU_LATO_REMAINDER`]'s marker: "sensu Maslin (1996)", "auct.",
/// "non Mill.".
static SENSU_LATO_NOTE_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:sensu|sec|auctt?|auctorum|non|nec|fide|emend)(?-u:\b)").unwrap()
});

/// The start of an authorship: a capitalised author, or a basionym bracket of capitalised authors
/// and a year — not a phrase like "(Kulnura form)".
static AUTHORSHIP_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:\p{Lu}\p{Ll}*\.?(?:\s|,|$)|\(\p{Lu}[\p{L}.'\-]*(?:(?:\s+|\s*&\s*|\s+(?:et|ex|in)\s+)\p{Lu}[\p{L}.'\-]*)*(?:,?\s*\d{4})?\))",
    )
    .unwrap()
});

// ---- Step 42: stripSensuStrictoSS ----

/// Java SENSU_STRICTO_SS (StripAndStash.java:96-97): `\s+s\.\s*s\.?(\s+\S.*?)?\s*$`, no
/// flags (case-sensitive, same reasoning as `SENSU_LATO_REMAINDER`). Has `\s` (several)
/// and `\S` plus an unescaped wildcard `.` -> same atom-only scoping as
/// `SENSU_LATO_REMAINDER` (`\S`/`.` left unscoped, `\s` atoms individually ASCII-scoped).
/// No lookaround/backreference -> plain `regex` crate.
static SENSU_STRICTO_SS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\s+)s\.(?-u:\s*)s\.?((?-u:\s+)\S.*?)?(?-u:\s*)$").unwrap());

/// Java `StripAndStash.stripSensuStrictoSS` (StripAndStash.java:1320-1332). A trailing
/// "s.s." ("s. s." also matches — `\s*` between the two "s."s) sensu-stricto marker
/// APPENDS the FIXED literal "s.s." (not the captured text, which may have had internal
/// spacing) to `taxonomicNote` — matching Java's `existing == null ? "s.s." : existing +
/// " s.s."` inline literal, not a call through `add_taxonomic_note` with a variable.
/// When followed by trailing junk (group 1 present), that junk (trimmed) is parked in
/// `ctx.pending_unparsed`, conditionally — Java's `if (m.group(1) != null)` guard, unlike
/// step 41's sibling where the remainder is unconditionally captured (there, group 2 is
/// required by the pattern itself; here group 1 is optional) — spot-checked: "Aus bus
/// s.s." -> `taxonomicNote="s.s."`, no unparsed; "Aus bus s.s. extra text here" ->
/// `taxonomicNote="s.s."`, `unparsed="extra text here"`.
fn strip_sensu_stricto_ss(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = SENSU_STRICTO_SS.captures(&s) {
        ctx.name.add_taxonomic_note("s.s.");
        let whole = caps.get(0).unwrap();
        let name = java_trim(&s[..whole.start()]);
        if let Some(junk) = caps.get(1).map(|m| java_trim(m.as_str())) {
            // Rust-only: an indetermined species stays the name's, see [`INDET_AFTER_SENSU`]
            if !name.is_empty() && INDET_AFTER_SENSU.is_match(junk) {
                return format!("{name} {junk}");
            }
            // nor the authorship straight behind the epithet, as in `strip_sensu_lato_remainder`
            let after_epithet = !name.contains(' ')
                || name
                    .split_whitespace()
                    .last()
                    .is_some_and(|w| w.chars().all(char::is_lowercase));
            if after_epithet && AUTHORSHIP_START.is_match(junk) {
                return format!("{name} {junk}");
            }
            ctx.set_pending_unparsed(junk);
        }
        return name.to_string();
    }
    s
}

// ---- Step 43: stripTaxNote ----

// RULE: patterns on fancy_regex (backtracking) MUST keep Java's possessive/atomic
// quantifiers — only DROP possessives for patterns on the linear `regex` crate. TAX_NOTE
// has no possessive quantifier and no lookaround/backreference at all -> plain `regex`
// crate, nothing to preserve here.
/// Java TAX_NOTE (StripAndStash.java:68-84), `Pattern.CASE_INSENSITIVE` overall, WITH an
/// inline `(?-i:…)` case-SENSITIVE carve-out for the trailing s.l./s.str./s.lat./s.ampl.
/// alternative (lower-case "s", so uppercase author initials "S.L." aren't eaten —
/// mirrors the sibling `SENSU_LATO_REMAINDER`/`SENSU_STRICTO_SS` patterns' own
/// case-sensitivity). Has `\s`/`\b` AND `\p{Lu}` AND unescaped wildcards (`.*`, several)
/// -> atom-only ASCII scoping throughout (never whole-wrap) — `\s`/`\b` individually
/// `(?-u:…)`-scoped, `\p{Lu}` always Unicode, `.` left at default. The inline `(?-i:…)`
/// nests independently of the `(?-u:…)` atom scoping (both toggle unrelated flags, freely
/// combinable). No lookaround/backreference anywhere -> plain `regex` crate. Built via
/// `concat!` (one alternative per line, matching Java's own `"..." + "..."` source
/// layout) so it stays directly diffable against StripAndStash.java line-by-line, same
/// convention as `NOM_NOTE` in batch 2. One Rust-only alternative: the spelled-out "auctorum"
/// ("of authors", i.e. auct.) — `Astacilla bonnieri Auctorum`, `auctorum non Westwood, 1847` —
/// which Java read as an author or an infraspecific epithet. Also Rust-only: "not" shaped like
/// "non" (`Ashmead 1887 not Motschulsky 1863`), which Java read as an author — but only before
/// something shaped like an author (`Kirby`, `L.`, `DC.`, matched case-sensitively via `(?-i:…)`:
/// under `(?i)` `\p{Lu}` matches any letter), so "species not specified", "Not applicable" and
/// "[GENUS NOT SPECIFIED]" stay put. Both are real
/// epithets too, so `strip_tax_note` keeps them in that slot (see [`note_keyword_is_epithet`]).
/// Rust-only as well, each read by Java as authors: "Em."/"em." between two authors, the
/// foraminifera catalogues' abbreviated emend. (`Sigal Em. Moullade, 1966`); "vide" (see:
/// `Meneghini in De Amicis, 1885 vide Neviani (1900)`); and "of" before the authors whose concept
/// is meant, as WoRMS writes it (`Olsson of Looss, 1899`, `of authors`). [`find_tax_note`] guards
/// the last two shapes against an author's initials and plain English. Rust-only too: "sens. str." and
/// "sens. lat." spelled out further than "s. str." (`Rubus fruticosus L. sens.str.`), and "ampl.",
/// the amplified circumscription of `Cerastium octandrum Hochst. ex A.Rich. ampl. Möschl`.
/// "non"/"not" may be followed by an "of" (`not of Rafinesque, 1819`), which otherwise left "not"
/// behind as an author, and a stray closing comma is no part of the note (`auctt.,`). Rust-only too
/// (#249): a lower-case "s." for sensu, on its own or before "auct.", "ss." or an author, as Dyntaxa
/// writes it (`s.auct. non (Fr) Rea`, `s. Lange & Lange`), which Java read as an author or the
/// initial of the next one. [`find_tax_note`] and [`strip_tax_note`] keep a code, a co-author's
/// initial and an abbreviated epithet out of it. Also "s. st.", "s. restr." and "s. lato", "s.
/// stricto", "s. latissimo" spelled out, which the "s." of a subspecies would otherwise take for
/// its epithet (`authorship_split::is_subspecies_s`).
static TAX_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(?-u:\s+),?(?-u:\s*)(",
        r"auctt?\b\.?(?:[,.]?(?-u:\s).*)?",
        r"|auctorum\b(?:[,.]?(?-u:\s).*)?",
        r"|sensu\.?(?:(?-u:\s).*)?",
        r"|sec\.?(?:(?-u:\s).*)?",
        r"|nec\b(?:(?-u:\s).*)?",
        r"|nonn?\.?(?-u:\s+)(?:(?-i:of)(?-u:\s+))?\(?\p{Lu}.*",
        r"|not(?-u:\s+)(?:(?-i:of)(?-u:\s+))?\(?(?-i:\p{Lu}(?:\p{Ll}|\.|\p{Lu}\.)).*",
        r"|emend\b\.?(?-u:\s+)\(?\p{Lu}.*",
        r"|(?-i:[Ee]m\.)(?-u:\s+)\(?(?-i:\p{Lu}).*",
        r"|fide\b\.?(?-u:\s+)\(?\p{Lu}.*",
        r"|(?-i:[Vv]ide)(?-u:\s+)\(?(?-i:\p{Lu}).*",
        r"|(?-i:[Oo]f)(?-u:\s+)(?:authors\b|(?-i:\p{Lu})|d'|(?-i:de|van|von|la|le|du)(?-u:\s)).*",
        r"|according(?-u:\s+)to(?-u:\s+)\p{Lu}.*",
        r"|excl\.(?-u:\s+).*",
        r"|incl\.(?-u:\s+).*",
        r"|(?-i:ss)\b\.?(?-u:\s+).*",
        r"|(?-i:s\.(?-u:\s*)(?:l|st|str|stricto|restr|lat|lato|latiss|latissimo|ampl)\.?|sl\.?)",
        r"|(?-i:s\.(?-u:\s*)(?:(?:auct|ss\.|\p{Lu}).*)?)",
        r"|(?-i:sens\.(?-u:\s*)(?:str|lat|l|ampl)\.?)",
        r"|(?-i:ampl\.)(?-u:\s+)\(?(?-i:\p{Lu}).*",
        r")(?-u:\s*),?$",
    ))
    .unwrap()
});

/// Java INITIAL_DOT_SPACE (StripAndStash.java:314-315):
/// `\b(\p{Lu})\.\s+([\p{Ll}][\p{Ll}]{3,})`, no flags. Has `\b`/`\s` and `\p{Lu}`/`\p{Ll}`
/// -> atom-only ASCII scoping for `\b`/`\s`. No lookaround/backreference -> plain `regex`
/// crate; the replacement pulls both captures back via `$1.$2`, the SAME `$N` syntax Java
/// and the `regex` crate happen to share. IMPORTANT (verified against the real Java CLI
/// oracle, NOT just the Java source's own paraphrasing comment — see
/// `strip_tax_note`'s doc below): group 2 requires an ALL-LOWERCASE run of >= 4 letters,
/// so this only collapses "Initial. word" when the word is a bare lowercase token (e.g. a
/// species-epithet-shaped word) — a capitalised surname like "F. Schmidt" is NOT
/// collapsed (`\p{Ll}` rejects the leading capital "S"); "non F. europaeus" -> "non
/// F.europaeus" IS collapsed.
static INITIAL_DOT_SPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)(\p{Lu})\.(?-u:\s+)([\p{Ll}][\p{Ll}]{3,})").unwrap());

/// A bracketed homonym note between the author and the year: `Lea (non Faust), 1913`,
/// `Lea [non Faust] 1913`. Rust-only: it was read as part of the author, "Lea non Faust".
static HOMONYM_NOTE_BEFORE_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(\S)(?-u:\s*)([(\[](?:nec|non|not)(?-u:\s+)[^()\[\]]+[)\]])(?-u:\s*)(,?(?-u:\s*)(?-u:\d{4})[a-z]?)(?-u:\s*)$",
    )
    .unwrap()
});

/// Moves a [`HOMONYM_NOTE_BEFORE_YEAR`] behind the year, where the trailing bracketed note steps
/// take it: `Lea (non Faust), 1913` -> `Lea, 1913 (non Faust)`, `Christ (non Wall.)1897` -> `Christ 1897
/// (non Wall.)`.
fn move_homonym_note_behind_year(s: &str) -> String {
    match HOMONYM_NOTE_BEFORE_YEAR.captures(s) {
        Some(c) => {
            // the year keeps the separator it had: a comma before a year is zoological usage
            let year = java_trim(&c[3]);
            let whole = c.get(0).unwrap();
            let head = format!("{}{}", &s[..whole.start()], &c[1]);
            let note = collapse_whitespace(&c[2]);
            if year.starts_with(',') {
                // "Tutt, (nec Treitschke), 1905": one comma
                format!("{}{year} {note}", head.trim_end_matches(','))
            } else {
                format!("{head} {year} {note}")
            }
        }
        None => s.to_string(),
    }
}

/// A note keyword alone in brackets, followed by its author: "[sensu] Schmidt, 1878". Rust-only.
static KEYWORD_ONLY_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[(?-u:\s*)(sensu|sec\.?|non|nec|not|auctt?\.?|auctorum)(?-u:\s*)\](?-u:\s+)")
        .unwrap()
});

/// Drops the brackets around a lone note keyword ("[sensu] Schmidt, 1878" -> "sensu Schmidt,
/// 1878") so [`TAX_NOTE`] takes the whole note. Java left the bracket in place, so TAX_NOTE (which
/// needs whitespace before the keyword) missed it and "sensu Schmidt" became the author.
fn unwrap_keyword_only_bracket(s: &str) -> String {
    KEYWORD_ONLY_BRACKET.replace_all(s, "$1 ").into_owned()
}

/// An emendation inside the basionym's brackets, after its year or author: "(Sakagami, 1956 Em.
/// Chisaka, 1960)", "(Aubl. emend. Splitg.) Sandwith" (#142). Lifted out to the end, behind the
/// combination's author, where [`TAX_NOTE`] takes it as the note it is. Rust-only: Java read "Em."
/// as Chisaka's initials and 1960 as an imprint year, and took "emend. Splitg.) Sandwith" for the
/// note. Group 1 the basionym's authorship, group 2 the emendation.
static BRACKETED_EMENDATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\(([^()]*?[\p{L}.\d])(?-u:\s*),?(?-u:\s+)((?:[Ee]m\.|emend\.?)(?-u:\s+)\p{Lu}[^()]*)\)",
    )
    .unwrap()
});

fn lift_bracketed_emendation(s: &str) -> String {
    let Some(caps) = BRACKETED_EMENDATION.captures(s) else {
        return s.to_string();
    };
    let whole = caps.get(0).unwrap();
    let rest = java_trim(&s[whole.end()..]);
    let mut out = format!("{}({})", &s[..whole.start()], &caps[1]);
    if !rest.is_empty() {
        out.push(' ');
        out.push_str(rest);
    }
    out.push(' ');
    out.push_str(java_trim(&caps[2]));
    out
}

/// A concept note inside the basionym's brackets, after its author: "(Mag of Dollfus 1952)", "(Hall
/// of Johnson 1965)" — Mag's species in the sense of Dollfus. Group 1 is the author(s), group 2 the
/// note.
static BRACKETED_OF: LazyLock<Regex> = LazyLock::new(|| {
    let name = r"\p{Lu}[\p{L}'’.\-]*";
    Regex::new(&format!(
        r"\(({name}(?:\s+(?:&|and|et)\s+{name})*)\s+(of\s+\p{{Lu}}[^()]*)\)"
    ))
    .unwrap()
});

/// Moves an "of" note out of the basionym's bracket to the end ("(Mag of Dollfus 1952)" -> "(Mag)
/// of Dollfus 1952", "(Schellwien of Grozdylova & Lebedeva 1961) Smith" -> "(Schellwien) Smith of
/// Grozdylova & Lebedeva 1961"), where [`TAX_NOTE`] takes it like an "of" note after the bracket.
/// Only a basionym's bracket — first in the authorship or straight after an epithet, never after an
/// author ("Dennis (Fungi of South East England)") or a genus ("Copelatus (Ivohibe and North of
/// Toamasina)") — and only when the note names authors ([`OF_AUTHORS`]) and the "of" is no part of
/// a corporate author ("(Research Group of Orthoptera, 1983)"), a "not of" ("(Not of Linnaeus,
/// 1758)") or a direction ("(E of Wollogorang …)"). Rust-only: Java read "Mag of Dollfus" as the
/// basionym author.
fn lift_bracketed_of(s: &str) -> String {
    let Some(caps) = BRACKETED_OF.captures(s) else {
        return s.to_string();
    };
    let (whole, authors, note) = (caps.get(0).unwrap(), &caps[1], &caps[2]);
    let before = java_trim(&s[..whole.start()]);
    let basionym_place = before.is_empty()
        || before
            .rsplit(char::is_whitespace)
            .next()
            .is_some_and(|w| w.chars().all(|c| c.is_lowercase() || c == '-'));
    let last = authors.rsplit(char::is_whitespace).next().unwrap_or("");
    let no_author = last.chars().count() < 2
        || ["not", "non", "north", "south", "east", "west"]
            .iter()
            .any(|w| last.eq_ignore_ascii_case(w));
    if !basionym_place || no_author || CORPORATE_WORD.is_match(last) || !OF_AUTHORS.is_match(note) {
        return s.to_string();
    }
    let rest = java_trim(&s[whole.end()..]);
    let mut out = format!("{}({authors})", &s[..whole.start()]);
    if !rest.is_empty() {
        out.push(' ');
        out.push_str(rest);
    }
    out.push(' ');
    out.push_str(java_trim(note));
    out
}

/// The notes inside a basionym's brackets that belong behind them: an emendation and a concept.
fn lift_bracketed_notes(s: &str) -> String {
    lift_bracketed_of(&lift_bracketed_emendation(s))
}

/// The authors a concept "of …" names: up to the first year, comma or bracket — never a lower-case
/// word, so "endosymbiont of Drosophila simulans" stays.
static OF_AUTHORS: LazyLock<Regex> = LazyLock::new(|| {
    let particle = r"(?:de|da|du|van|von|der|den|la|le|d')";
    let name = format!(r"(?:{particle}\s*)*\p{{Lu}}[\p{{L}}'’.\-]*");
    Regex::new(&format!(
        r"^of\s+(?:(?:\p{{Lu}}\p{{Ll}}+\s+)?authors\b.*|{name}(?:\s+(?:{name}|{particle}|&|and|et))*(?:\s+et\s+al\.?)?(?:[,(\[].*|\s+[\[(]?\d{{4}}.*)?)$"
    ))
    .unwrap()
});

/// A word that makes "of" part of a corporate author: "Research Group of Orthoptera, 1983", "Sichuan
/// Institute of Biology Herpetology Department, 1977".
static CORPORATE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:institute|institution|department|dept\.?|group|society|museum|university|academy|",
        r"college|survey|committee|commission|board|ministry|school|faculty|laboratory|garden|",
        r"gardens|herbarium|office|bureau|service|association|union|team|station|cent(?:er|re)|",
        r"council|division|section|unit|members|staff|students|project|consortium|network)$",
    ))
    .unwrap()
});

/// An "in" citation before the match: "Ye in Sichuan Institute of Biology Herpetology Department,
/// 1977" is a publication, not a concept.
static IN_CITATION_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\sin\s+\p{Lu}").unwrap());

/// The first [`TAX_NOTE`] match in `s` that is a note: `(start of the whole match, start of the
/// note)`. "Em." is a note only after an author — on its own (`Em. Schmid`) it is Emil's initials,
/// and on the name string the word before it must be an author's, not the genus or an epithet. An
/// "of" note must name authors, and never follows an "in" citation it belongs to, a corporate
/// author's word, nor an indeterminate marker, whose phrase it is. None of the three starts inside
/// a bracket. `authorship_only` tells a separately supplied authorship from the name string.
fn find_tax_note(s: &str, authorship_only: bool) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(caps) = TAX_NOTE.captures_at(s, from) {
        let (whole, note) = (caps.get(0).unwrap(), caps.get(1).unwrap());
        let raw = note.as_str();
        let prefix = java_trim(&s[..whole.start()]);
        let last_word = prefix.rsplit(char::is_whitespace).next().unwrap_or("");
        // inside an open bracket the note would take the bracket's author with it: "(Nardo of
        // Dollfus 1935)", "(Sakagami, 1956 Em. Chisaka, 1960)"
        let closed = prefix.matches('(').count() == prefix.matches(')').count();
        let keep = if raw.starts_with("Em.") || raw.starts_with("em.") {
            closed && follows_author(prefix, authorship_only)
        } else if raw.starts_with("s.") && !S_MARKER.is_match(raw) {
            // [`TAX_NOTE`]'s bare "s.": sensu, unless it is a code ("s.MYCO.102.26sc1") or the
            // initial of a co-author ("C. J. Tseng et s. Liu", "W., g. s. West", "W. & G. s. West")
            let initial = last_word.chars().count() == 2
                && last_word.starts_with(char::is_alphabetic)
                && last_word.ends_with('.');
            is_sensu_s(raw)
                && closed
                && !initial
                && !matches!(last_word, "et" | "&" | "and" | "ex" | "in")
        } else if raw.starts_with("vide") || raw.starts_with("Vide") {
            closed
        } else if raw.starts_with("of ") || raw.starts_with("Of ") {
            // "?Archaeopharetra sp. of Zhuravlev & Gravestock 1994" names their species: the phrase
            closed
                && OF_AUTHORS.is_match(raw)
                && !IN_CITATION_START.is_match(&s[..whole.start()])
                && !INDET_MARKER_WORD.is_match(last_word)
                && !CORPORATE_WORD.is_match(last_word)
                // a title, "Smith, Journal of Zoology, 1900", not a surname that is one too
                && !(prefix.trim_end_matches(last_word).trim_end().ends_with(',')
                    && in_citation::opens_title(&last_word.to_lowercase(), "of"))
        } else {
            true
        };
        if keep {
            return Some((whole.start(), note.start()));
        }
        from = whole.start() + s[whole.start()..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

/// A [`TAX_NOTE`] note that is the lower-case "s." for sensu (#249): on its own, or before "auct.",
/// "ss." or an author — `s.auct. non (Fr) Rea`, `s. Lange & Lange`, a bare `s.` — not the
/// `s. str.`/`s. l.` markers.
fn is_sensu_s(note: &str) -> bool {
    note.strip_prefix("s.").is_some_and(|rest| {
        // a code glued to it is no author: "Mycobacterium sp. s.MYCO.102.26sc1"
        let glued = rest.split(char::is_whitespace).next().unwrap_or("");
        if glued.chars().any(|c| c.is_ascii_digit()) {
            return false;
        }
        let rest = rest.trim_start();
        rest.is_empty()
            || rest.starts_with(char::is_uppercase)
            || rest.starts_with("auct")
            || rest.starts_with("ss.")
    })
}

/// The "s. str.", "s. l.", "s. lat." and "s. ampl." markers, which [`TAX_NOTE`] matches on their own.
static S_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^s\.(?-u:\s*)(?:l|st|str|stricto|restr|lat|lato|latiss|latissimo|ampl)\.?$")
        .unwrap()
});

/// Is an "s." after `prefix`, the name string before it, an abbreviated epithet rather than sensu?
/// So it is straight after the genus (`Abax s. Maran 1955`, `Crematogaster (Atopogne) s. p.`), a
/// repeated genus (`Flexicalymene cf. Flexicalymene s.`), a qualifier (`Phacops cf. s.`, `Phacops ex
/// gr. s.`, `Glyptograptus ? s.`) or a rank marker.
fn sensu_s_is_epithet(prefix: &str) -> bool {
    let unbracketed = BRACKETED_GROUP.replace_all(prefix, " ");
    let words: Vec<&str> = unbracketed.split_whitespace().collect();
    let (Some(genus), Some(last)) = (words.first(), words.last()) else {
        return true;
    };
    words.len() < 2
        || last == genus
        || last.ends_with('?')
        || SENSU_S_QUALIFIER.is_match(last)
        || rank_of_marker(last.trim_end_matches('.')).is_some()
}

/// A bracketed group: the subgenus or a doubted one, `(Atopogne)`, `(P. ?)`.
static BRACKETED_GROUP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^()]*\)").unwrap());

/// A qualifier an abbreviated epithet follows: `cf.`, `cfr.`, `aff.`, `nr.`, `ex gr.`, `sp.`.
static SENSU_S_QUALIFIER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:cf|cfr|conf|aff|nr|near|gr|grex|ex|sp|spp|indet)\.?$").unwrap()
});

/// `prefix` ends in an author: a word starting upper case, a year or a closing bracket. On the name
/// string the genus comes first, so it needs a word before that one.
fn follows_author(prefix: &str, authorship_only: bool) -> bool {
    let words: Vec<&str> = prefix.split_whitespace().collect();
    let Some(last) = words.last() else {
        return false;
    };
    let author_like = last.ends_with(')')
        || last.ends_with(',')
            && last
                .trim_end_matches(',')
                .chars()
                .all(|c| c.is_ascii_digit())
        || last.chars().all(|c| c.is_ascii_digit())
        || last.chars().next().is_some_and(char::is_uppercase);
    author_like && (authorship_only || words.len() >= 2)
}

/// Java `StripAndStash.stripTaxNote` (StripAndStash.java:1346-1367). The general,
/// end-anchored taxonomic-note anchor (auct./auctt./sensu/sec./nec/non/nonn./emend./
/// fide/according to/excl./ss/s.l./s.str./s.lat./s.ampl.) — the LAST of the six
/// taxonomic-note steps to run, so anything more specific was already peeled off by
/// `strip_colon_concept_reference`/`strip_bracketed_tax_note`/`strip_paren_tax_note`/
/// `strip_sensu_lato_remainder`/`strip_sensu_stricto_ss` above it. Applies
/// `INITIAL_DOT_SPACE` (collapses a bare-initial-plus-lowercase-word gap) then
/// `normalise_leading_auct` (lower-cases a leading title-case "Auct"/"Auctt") to the
/// captured text, then PREPENDS it to any `taxonomicNote` steps 38-43 already peeled off the
/// end of the string, since this note stands in front of theirs — a deliberate divergence
/// from Java's plain `setTaxonomicNote(norm)`, which overwrote and so silently dropped
/// "[non (L.) Nees]" from "Fossombronia pusilla auct. amer. [non (L.) Nees]" (now "auct.
/// amer. non (L.) Nees"). A guard skips entirely when the captured,
/// trimmed group is empty (Java: `if (!raw.isEmpty())`) — the outer match can still have
/// fired on pure separator text with nothing captured after trimming, in which case
/// neither the working string nor `taxonomicNote` should change. After stripping, any
/// now-trailing comma(s) left dangling are removed in a loop (re-trimming each time,
/// same idiom as `strip_nom_note` in batch 2) — spot-checked against the Java CLI oracle:
/// "Chlorobium phaeobacteroides Pfennig, 1968 emend. Imhoff, 2003" ->
/// `taxonomicNote="emend. Imhoff, 2003"`; "... emend Imhoff, 2003" (no dot) -> `"emend
/// Imhoff, 2003"`; "Eulima excellens Verkrüzen fide Paetel, 1887" -> `"fide Paetel,
/// 1887"`; "Procamallanus (Spirocamallanus) soodi Lakshmi & Kumari, 2001 nec (Gupta &
/// Masood, 1988)" -> `"nec (Gupta & Masood, 1988)"`; "Membranipora minuscula Canu, 1911
/// non Hincks, 1882" -> `"non Hincks, 1882"`; "Aus bus auct." -> `"auct."`; "Aus bus
/// Auct."/"Aus bus Auctt." -> `"auct."`/`"auctt."` (title-case lower-cased via
/// `normalise_leading_auct`); "Aus bus s.l." -> `"s.l."` (case-sensitive `(?-i:…)`
/// branch); uppercase "Aus bus Mill. S.L." does NOT match at all (author initials, not a
/// sensu-lato marker).
fn strip_tax_note(ctx: &mut ParseContext, s: String) -> String {
    let s = lift_bracketed_notes(&unwrap_keyword_only_bracket(&s));
    let Some((match_start, note_start)) = find_tax_note(&s, false) else {
        return s;
    };
    // a stray comma closing the string is no part of the note ("auctt.,")
    let raw = java_trim(java_trim(&s[note_start..]).trim_end_matches(',')).to_string();
    if raw.is_empty() {
        return s;
    }
    if is_sensu_s(&raw) && sensu_s_is_epithet(&s[..match_start]) {
        return s;
    }
    if (raw.starts_with("auctorum") || raw.starts_with("not "))
        && note_keyword_is_epithet(&s[..match_start], ctx.requested_rank)
    {
        return s;
    }
    // the species' note before an infraspecific name: "Thlaspi alpestre L. non Jacq. var.
    // calaminare Lej." (#141) — the note ends at the rank marker, the name goes on after it. The
    // note is the species', no note of the infraspecific name, which has no slot for it: it is
    // named in a warning, as a dropped epithet is.
    if let Some(tail) = NOTE_INFRASPECIFIC_TAIL.captures(&raw) {
        let infra = tail.get(1).unwrap();
        let note = java_trim(raw[..infra.start()].trim_end().trim_end_matches(','));
        // a note that names someone, or "auct." — not a bare keyword ("Chromodoris non subsp.
        // quadricolor", "Lepidocyrtus sensu subsp. lato")
        let complete = note.starts_with("auct")
            || note
                .split_whitespace()
                .skip(1)
                .any(|w| w.starts_with(|c: char| c.is_uppercase() || c == '('));
        // after a species, not a genus: "Gaudryina non Gaudryina baccata var. maxima" cites a name
        let after_species = s[..match_start].split_whitespace().count() >= 2;
        if complete && after_species {
            let rest = format!("{} {}", java_trim(&s[..match_start]), infra.as_str());
            let with_dots = INITIAL_DOT_SPACE.replace_all(note, "$1.$2");
            ctx.name.add_warning(&format!(
                "{}{}",
                warnings::REMOVED_PREFIX,
                normalise_leading_auct(&with_dots)
            ));
            return strip_tax_note(ctx, rest);
        }
    }
    let with_dots = INITIAL_DOT_SPACE.replace_all(&raw, "$1.$2");
    let norm = normalise_leading_auct(&with_dots);
    ctx.name.taxonomic_note = Some(match ctx.name.taxonomic_note.take() {
        None => norm,
        Some(later) => format!("{norm} {later}"),
    });
    let mut result = java_trim(&s[..match_start]).to_string();
    while result.ends_with(',') {
        result.pop();
        result = java_trim(&result).to_string();
    }
    // another note may stand in front of this one: "Xerocomus chrysenteron s.l., incl. bubalinus"
    strip_tax_note(ctx, result)
}

/// An infraspecific rank marker and its epithet inside a taxonomic note, where the name goes on:
/// "non Jacq. var. calaminare Lej.", "auct., non Fr. f. stenhammari (Stenh.) Clauzade". Group 1 the
/// name's rest from the marker.
static NOTE_INFRASPECIFIC_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s+)((?:var|subsp|ssp|f|fo|forma|subvar|subf)\.(?-u:\s*)\p{Ll}[\p{Ll}\-]{2,}(?:(?-u:\s).*)?)$")
        .unwrap()
});

// ---- Step 44: stripAggregateSuffix ----

/// Java AGGREGATE (StripAndStash.java:138-141):
/// `(?:\s+(?:agg\.?|aggregate|species\s+group|species\s+complex|group|complex)|\s*-\s*group|\s*-\s*aggregate)\s*$`,
/// `Pattern.CASE_INSENSITIVE`. Has `\s` (many), no `\p{...}`, no unescaped wildcard ->
/// whole-wrap ASCII scope. No lookaround/backreference -> plain `regex` crate. NOTE:
/// `regexes::AGGREGATE` (the Phase 0 spike file) already has a same-named pattern, but it
/// predates this port's per-pattern flag rule and is NOT ASCII-scoped (default Unicode
/// `\s` throughout) — reusing it here would introduce a `\s`-scope divergence from Java,
/// so this is a fresh, correctly-scoped definition local to this module, same precedent
/// as `SIC`/`CORRIG` in batch 2 (`strip_sic_and_corrig`'s doc comment).
///
/// Rust-only (#263): also `aggr.`, `grp`, the French `groupe` and German `Gruppe`, a capitalised
/// `Species-Group`, `subgroup`, `subcomplex` and `supercomplex` (`Drosophila melanogaster species
/// subgroup`), and, in lower case only, `coll.` (collective species, `Coll.` is Collins), `gr.`
/// (`Gr.` is Gray) and `cplx`. Group 1 is the marker word.
static AGGREGATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:(?:\s+((?i:agg\.?|aggr\.?|aggregate|(?:species\s*-?\s*)?(?:(?:sub)?group|(?:sub|super)?complex)|superspecies|supersp\.?|grp\.?|groupe|gruppe)|coll\.?|gr\.?|cplx\.?)|(?i:\s*-\s*group|\s*-\s*aggregate))\s*)$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripAggregateSuffix` (StripAndStash.java:1369-1377). A trailing
/// " agg."/"aggregate"/"species group"/"species complex"/"group"/"complex"/"-group"/
/// "-aggregate" suffix marks a species aggregate: sets `ctx.aggregate = true` (a direct
/// field write, matching Java's package-private `ctx.aggregate = true;` — NOT one of the
/// 10 downstream-independent gate fields; consumed by Assemble to
/// promote `rank` to `SPECIES_AGGREGATE`) and strips the suffix — spot-checked against
/// the Java CLI oracle (rank promotion itself is Assemble's job, so this only confirms
/// the working-string strip leaves a clean binomial in all three shapes):
/// "Achillea millefolium agg." / "... species group" / "...-group" all reduce the working
/// string to "Achillea millefolium".
fn strip_aggregate_suffix(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = AGGREGATE.captures(&s) {
        let m = caps.get(0).unwrap();
        let rest = java_trim(&s[..m.start()]);
        // Rust-only (#263): `groupe`, `Gruppe` and `gr.` mark an aggregate only right after the
        // species epithet. After an author they are one (`Aspöck, Aspöck & Gruppe`), after a
        // capitalised word `gr.` is a grex (`Paphiopedilum Maudiae gr.`). Nor after a connector or
        // a particle: `Aspöck, Aspöck, and Gruppe`.
        let marker = caps.get(1).map_or("", |g| g.as_str());
        // "in coll.", in the collection: a name not published, no aggregate
        if marker.starts_with("coll") && rest.ends_with(" in") {
            return s;
        }
        if ["groupe", "gruppe", "gr", "gr."]
            .iter()
            .any(|w| marker.eq_ignore_ascii_case(w))
            && !rest.rsplit(' ').next().is_some_and(|w| {
                w.starts_with(|c: char| c.is_lowercase())
                    && !matches!(
                        w.trim_end_matches('.'),
                        "and" | "et" | "und" | "in" | "ex" | "y" | "e"
                    )
                    && !crate::token::is_particle(w)
            })
        {
            return s;
        }
        // Rust-only (#263): after the designation of an unnamed species the marker stays part of
        // its phrase: `Torymus sp. laetus gr.`, `Chrysotus n. sp. choricus group`. Not right after
        // `sp.` (`Galium aparine sp. agg.`).
        let words: Vec<&str> = rest.split_whitespace().collect();
        if words.len() > 2
            && words[1..words.len() - 1].iter().any(|w| {
                let w = w.trim_end_matches('.');
                w.eq_ignore_ascii_case("sp") || w.eq_ignore_ascii_case("spp")
            })
        {
            return s;
        }
        // Rust-only: after a genus alone (or with its subgenus) `agg.` is kept, so that
        // NameTokens reads the aggregate of an unnamed species as it reads `Genus sp.`:
        // `Taraxacum agg.`, `Acalitus (Aus) agg.` Stripped, the genus was left with no trace of
        // the marker. So are `Taraxacum species group` and `aggregate`, which with an author is an
        // epithet there: `Rumphella aggregate` + `Bayer, 1955`. Without one, `Callitriche
        // aggregate`, it is the marker.
        let marker = m.as_str().trim().trim_end_matches('.');
        if (super::name_tokens::is_aggregate_marker(marker)
            || marker == "aggregate"
            || marker.starts_with("species "))
            && !rest.is_empty()
            // a separate authorship, "L. agg.": the name string has the epithet already
            && ctx.name.specific_epithet.is_none()
            && rest
                .split_whitespace()
                .all(|w| w.starts_with(|c: char| c.is_uppercase() || c == '('))
        {
            let authored = ctx
                .authorship_input
                .as_deref()
                .is_some_and(|a| !java_trim(a).is_empty());
            if marker == "aggregate" && !authored && !rest.contains(' ') {
                ctx.name.phrase = Some(marker.to_string());
                ctx.name.type_ = NameType::Informal;
                ctx.name.rank = Rank::SpeciesAggregate;
                return rest.to_string();
            }
            return s;
        }
        ctx.aggregate = true;
        return rest.to_string();
    }
    s
}

// ---------------------------------------------------------------------------------
// Batch 4 (steps 45-52): published-in family (page, in-press, in-author variants,
// IPNI, period-/comma-separated references) + manuscript marker. Ported (Phase 1
// Slice 2, batch 2d). This batch closes `publishedIn`/`publishedInPage`/
// `publishedInYear`/`manuscript` and (jointly with batch 2b's already-ported
// `stripNomNote`/`stripBracketedNomNote`, steps 29/30) `nomenclaturalNote`. Steps 47/
// 48 (`stripInAuthorInParens`/`stripInAuthorCitation`) APPEND to `publishedIn` via the
// new `ParsedName::add_published_in` — Java's inline `existing == null ? ref :
// existing + " " + ref` immediately followed by `setPublishedIn(combined)`; appending
// and re-deriving `publishedInYear` from the COMBINED string are the SAME Java call,
// not two. Steps 49/50/51 (`stripIpniCitation`/`stripPeriodSeparatedReference`/
// `stripCommaPrefixedReference`) OVERWRITE it directly via `set_published_in` (Java's
// plain `setPublishedIn(ref)`, no null-check — nothing upstream of any of them can
// have already populated a reference). Steps 46/49/52 APPEND to `nomenclaturalNote`
// via `add_nomenclatural_note`. New `ParseContext::set_pending_publication_year`
// (first-writer-wins, mirrors `set_pending_imprint_year`) is threaded through from
// steps 48/49/50 and consumed downstream by Pipeline (applied onto the combination
// authorship's year — see `pipeline::mod`'s own doc comment), same
// port-the-producer-and-consumer-together pattern already used for
// `pending_generic_author`/`pending_specific_author`. All worked examples below were
// spot-checked against the real Java CLI oracle, same convention as batches 1-2c.
// ---------------------------------------------------------------------------------

// ---- Step 45: stripPublishedPage ----

/// Java PUBLISHED_PAGE (StripAndStash.java:157-158): `\s*:\s*(\d+(?:[-–]\d+)?)\s*$`, no
/// flags. Has `\s`/`\d`, no `\p{...}`, no unescaped wildcard — but embeds a non-ASCII literal
/// (the en dash, `–`) inside the custom class `[-–]` -> same `IMPRINT_YEAR_QUOTED`/
/// `IMPRINT_YEAR_KEYWORD` precedent from batch 1: only the individual `\s`/`\d` atoms are
/// ASCII-scoped, `[-\x{2013}]` left outside any `(?-u:…)` group (`regex-syntax` rejects a
/// non-ASCII literal inside one — "Unicode not allowed here"). No lookaround/backreference ->
/// plain `regex` crate.
static PUBLISHED_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s*):(?-u:\s*)((?-u:\d+)(?:[-\x{2013}](?-u:\d+))?)(?-u:\s*)$").unwrap()
});

/// Java `StripAndStash.stripPublishedPage` (StripAndStash.java:1379-1388). A trailing page
/// reference (": 377", ": 12-18", or with the colon glued/spaced either side, e.g. ":29" /
/// " : 29") is pulled directly into `publishedInPage` (a plain field write —
/// `ParsedAuthorship.setPublishedInPage` has no side effect, unlike `setPublishedIn`) and
/// stripped — spot-checked against the Java CLI oracle: "Anolis marmoratus girafus LAZELL
/// 1964: 377" -> `publishedInPage="377"`, working string "Anolis marmoratus girafus LAZELL
/// 1964"; "Recilia truncatus Dash & Viraktamath, 1998a: 29" (and its glued/extra-spaced
/// variants ":29" / " : 29") all -> `publishedInPage="29"`. Runs BEFORE
/// `strip_in_author_citation` (step 48) so a "Smith, 1900: 12 in Editor" tail strips both
/// cleanly (Java's own comment).
fn strip_published_page(ctx: &mut ParseContext, s: String) -> String {
    let s = strip_bracketed_page(ctx, s);
    let s = stash_plates(ctx, s);
    if let Some(caps) = PUBLISHED_PAGE
        .captures(&s)
        .or_else(|| ABBREVIATED_PAGE.captures(&s))
    {
        let whole = caps.get(0).unwrap();
        // 5.0.0 divergence: a page reference is the tail of a PUBLICATION citation, so it must
        // follow a year — `Linnaeus, 1758: 228`, `LAZELL 1964: 377`, `Thor 1933:54`,
        // `(Stephens, 1829) : 151`. Strain and catalogue identifiers wear the same shape but carry
        // no year, and Java stripped those too: `Bacteroides caccae CAG:21` (a co-abundance-gene-
        // group MAG bin) was split into the bogus author "CAG" AND the bogus page 21, and
        // `irmng:1017387` into page 1017387. Requiring the year keeps every genuine citation --
        // including the tight `1933:54`, which no spacing rule could separate from `CAG:21` -- and
        // leaves the identifiers intact for the phrase/tag machinery downstream.
        if !ends_with_year_citation(&s[..whole.start()])
            || ISSUE_AFTER_YEAR.is_match(&s[..whole.start()])
        {
            return s;
        }
        ctx.name.published_in_page = Some(caps[1].to_string());
        // Keep the removed text verbatim (separator and spacing included). A museum or culture
        // catalogue number wears the same shape as a page citation — `Trachipterus sp.
        // HUMZ:220860` vs `Anolis marmoratus girafus LAZELL 1964: 377` — and the two cannot be
        // told apart here: the genuine `Raphitydeus Thor 1933:54` is just as tight as
        // `Prevotella sp. CAG:1031`. Assemble decides on the FINAL parse instead, restoring this
        // onto the phrase when the name turns out to be an indet informal.
        ctx.page_strip_verbatim = Some(whole.as_str().to_string());
        return java_trim(&s[..whole.start()]).to_string();
    }
    s
}

/// Java PUBLISHED_PAGE has no lookbehind, so [`strip_published_page`]'s "must follow a year" test
/// is done in code: does `prefix` end with a 4-digit year? A bibliographic letter suffix
/// (`"… Dash & Viraktamath, 1998a: 29"`) and a closing bracket with trailing space
/// (`"… (Stephens, 1829) : 151"`) are both allowed after it. Deliberately only 4 digits —
/// `Podperaea krylovii Accepted name, 55` ends in a number but not a year, and its "page" was
/// never trustworthy.
static TRAILING_YEAR_CITATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\d{4})(?-u:[a-z])?[)\]]?(?-u:\s*)$").unwrap());

/// A journal with an issue of four digits after the year of the name: `Smith, 2010, Zootaxa 1723`.
/// Not the year of the issue, which follows an author and a comma.
static ISSUE_AFTER_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\p{L}\.?,?\s+(?-u:(?:1[5-9]|20)\d\d[a-z]?)[.,;:]?\s+\p{Lu}[^\d,()]*[^\d,()\s]\s+(?-u:\d{4})\s*$").unwrap()
});

fn ends_with_year_citation(prefix: &str) -> bool {
    TRAILING_YEAR_CITATION.is_match(prefix)
}

/// Plates and figures at the end of a citation, after its year and perhaps its page: `Smith, 1900, p.
/// 12, pl. 3, figs 1-4`. Group 1 what stays, group 2 the plates.
static PLATES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(.*(?-u:\d{4})[a-z]?[)\]]?(?:(?-u:\s*)(?:[,:](?-u:\s*)pp?\.|[,:]|pp?\.)(?-u:\s*)(?-u:\d+)(?:[-\x{2013}](?-u:\d+))?)?)",
        r"(?-u:\s*),?(?-u:\s*)((?:pls?|figs?|tabs?|tt?|text-?figs?)\.?(?-u:\s*)(?-u:\d)(?:[\d\-\x{2013},&. a-z]|pls?|figs?)*)$",
    ))
    .unwrap()
});

/// See [`PLATES`]: they are left unparsed, as a figure alone was. An abbreviated `pl.` became an
/// author, and with it the `p.` of the page.
fn stash_plates(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = PLATES
        .captures(&s)
        // a specimen of an unnamed species: "Synbranchus sp. ANSP 197877 t3122"
        .filter(|caps| !INDET_MARKER_WORD.is_match(&caps[1]))
    else {
        return s;
    };
    ctx.set_pending_unparsed(&caps[2]);
    caps[1].to_string()
}

/// A trailing page citation written with `p.`/`pp.` instead of a colon: `Girault 1913, p.244`,
/// `Smith, 1900, pp. 12-14`, `(Wilson, 1855) p. 999`. Read like [`PUBLISHED_PAGE`], and only after
/// a year, which [`strip_published_page`] checks: without that guard the `p.` became an author and
/// the page number a second year, the imprint year (`Girault & p., 1913 [244]`).
static ABBREVIATED_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?-u:\s*)[,:]?(?-u:\s*)pp?\.(?-u:\s*)((?-u:\d+)(?:(?-u:\s*)[-\x{2013}](?-u:\s*)(?-u:\d+))?)(?-u:\s*)$",
    )
    .unwrap()
});

/// A page cited inside brackets, after a year. In the basionym's brackets, `(McMurrich 1889, p.
/// 111)`, it is the page of the original description, no page of the name's own publication, so it
/// is removed as the colon form there already is (`(McMurrich 1889: 111)`). In brackets holding
/// nothing but the year, `Dahlst. (1894a p. 250)`, it is the page of the name's publication. Left
/// in, the `p.` became an author and the page an imprint year. A bracket nesting another is left
/// alone: `sp. 4 (cf. Eunotia intermedia (Krasske ex Hustedt) Nörpel et al. 1993: p. 32)`.
static BRACKETED_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\(([^()]*?)((?-u:\b\d{4})[a-z]?)(?-u:\s*)[,:]?(?-u:\s*)pp?\.(?-u:\s*)((?-u:\d+)(?:(?-u:\s*)[-\x{2013}](?-u:\s*)(?-u:\d+))?)(?-u:\s*)\)",
    )
    .unwrap()
});

fn strip_bracketed_page(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = BRACKETED_PAGE.captures(&s) else {
        return s;
    };
    let whole = caps.get(0).unwrap();
    let before = &caps[1];
    if before.trim().is_empty() && ctx.name.published_in_page.is_none() {
        ctx.name.published_in_page = Some(caps[3].to_string());
    }
    format!(
        "{}({}{}){}",
        &s[..whole.start()],
        before,
        &caps[2],
        &s[whole.end()..]
    )
}

// ---- Step 46: stripInPress ----

/// Java IN_PRESS (StripAndStash.java:144-145): `\s+in\s+press\b\.?`,
/// `Pattern.CASE_INSENSITIVE`. Has `\s` (x2) and `\b`, no `\p{...}`, no unescaped wildcard ->
/// whole pattern ASCII-scoped. No lookaround/backreference -> plain `regex` crate. NOT
/// end-anchored in Java (no trailing `$`), so this can in principle match anywhere in the
/// string, not just at the very end — ported as-is (see the function doc below for why that
/// matters to how the strip is applied).
static IN_PRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\s+(?:[(\[]\s*in\s+press\.?\s*[)\]]|in\s+press\b\.?))").unwrap()
});

/// Java `StripAndStash.stripInPress` (StripAndStash.java:1390-1400). A bare " in press"
/// marker sets `manuscript = true` and APPENDS the literal "in press" to `nomenclaturalNote`
/// (`ParsedName::add_nomenclatural_note`, Java's inline `existing == null ? "in press" :
/// existing + " in press"`) — spot-checked against the Java CLI oracle: "Abies alba Mill. in
/// press" -> `manuscript=true`, `nomenclaturalNote="in press"`, working string "Abies alba
/// Mill.". Java's `Matcher.replaceFirst("")` splices out exactly the matched span (which
/// already includes the leading whitespace via the pattern's own `\s+`) with NO subsequent
/// `.trim()` — ported as a direct mid-string splice rather than a truncate-to-match-start, to
/// stay faithful to that (the pattern isn't `$`-anchored, so it need not sit at the very end).
fn strip_in_press(ctx: &mut ParseContext, s: String) -> String {
    if let Some(m) = IN_PRESS.find(&s) {
        ctx.name.manuscript = true;
        ctx.name.add_nomenclatural_note("in press");
        return format!("{}{}", &s[..m.start()], &s[m.end()..]);
    }
    s
}

// ---- Steps 47 + 48: `in` / `apud` citations ----

/// Steps 47 and 48 together: split an `in` / `apud` citation off its author, first inside the
/// basionym parentheses, then at the tail. Shared by `run` and by the separately supplied
/// authorship in `pipeline::run`, so `Grunow in Van Heurck, 1883` gives the author `Grunow` and
/// `publishedIn="Van Heurck, 1883"` whichever way it arrives. Java only ran these steps on the
/// name string, so a separately supplied authorship kept the host inside the author (#20).
pub(crate) fn strip_in_author_citations(ctx: &mut ParseContext, s: String) -> String {
    let s = BRACKETED_IN_AUTHOR.replace_all(&s, "$1 in ").into_owned();
    let s = DANGLING_IN.replace(&s, "").into_owned();
    let before = ctx.name.published_in.clone();
    let s = strip_in_author_in_parens(ctx, s);
    let from_basionym = ctx.name.published_in != before;
    let published_in = ctx.name.published_in.clone();
    let s = strip_in_author_citation(ctx, s);
    // "(Grunow in Van Heurck) P. B. Ham. in Hamilton, …": the name was published where its
    // combination was, so that reference replaces the basionym's rather than joining it
    if from_basionym && ctx.name.published_in != published_in {
        let own = ctx.name.published_in.as_deref().and_then(|p| {
            published_in
                .as_deref()
                .and_then(|b| p.strip_prefix(b))
                .map(|rest| java_trim(rest).to_string())
        });
        if let Some(own) = own {
            ctx.name
                .set_published_in(&before.map_or(own.clone(), |b| format!("{b} {own}")));
        }
    }
    s
}

/// "[Péron in] Lamarck, 1819", "[Dryander in] Aiton": an in-citation whose author is set in
/// square brackets, the way catalogues mark an author taken from the work's text. Rust-only:
/// Java kept "Péron in Lamarck" as one author. Something must follow the bracket ("(L.) [Web.
/// in]" names no work).
static BRACKETED_IN_AUTHOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[(\p{Lu}[^\[\]]*?)(?-u:\s+)(?:in|In)\](?-u:\s+)").unwrap());

/// A citation cut off after its "In" ("Asterocheres unicus Johnsson, In"): nothing to cite, and no
/// author either. Rust-only: Java read "In" as a second author.
static DANGLING_IN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:,?\s+)(?:in|In)(?-u:\s*)$").unwrap());

/// A taxonomic note in double quotes: `"sensu Blanco, non Merr."`. Group 1 the note.
static QUOTED_NOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""((?i:sensu|auctt?|non|nec|not)\b[^"]*)""#).unwrap());

/// The Plant List (ILDIS) wraps notes in double quotes, `"sensu Blanco, non Merr."`; quoted, the
/// note was no note, its first part became an author and on the name string the whole a
/// cultivar epithet (#97). Quotes never mark a cultivar there, they go.
fn unquote_note(_ctx: &mut ParseContext, s: String) -> String {
    if !s.contains('"') {
        return s;
    }
    QUOTED_NOTE.replace_all(&s, "$1").into_owned()
}

/// An in-citation opening its own bracket after the author, WoRMS-style with a colon: `Reid (in:
/// Reid, Strayer, McArthur, Stibbe & Lewis), 1999`. Group 1 the author, group 2 the work.
static IN_CITATION_IN_BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\p{L}[^()\[\]]*?)(?-u:\s*)[(\[](?-u:\s*)(?:in|In)(?-u:\s*):?(?-u:\s+)(\p{Lu}[^()\[\]]*?)(?-u:\s*)[)\]]").unwrap()
});

/// Writes an [`IN_CITATION_IN_BRACKETS`] as the plain `Reid in Reid, Strayer, …, 1999` the
/// in-citation steps split: the bracket was not recognised, its colon taken for a concept
/// reference, and the authorship cut to `Reid (in` with the year lost (#96).
fn unbracket_in_citation(_ctx: &mut ParseContext, s: String) -> String {
    if !["(in", "(In", "[in", "[In"].iter().any(|b| s.contains(b)) {
        return s;
    }
    let Some(caps) = IN_CITATION_IN_BRACKETS.captures(&s) else {
        return s;
    };
    // after an author or its year, not after `sp.` or a designation: NCBI's `Bostrychia sp. (in:
    // Rhodophyta)` names the higher taxon of a homonym
    let last = caps[1].split_whitespace().last().unwrap_or_default();
    if !(AUTHOR_WORD.is_match(last) || YEAR_WORD.is_match(last)) {
        return s;
    }
    let whole = caps.get(0).unwrap();
    format!(
        "{}{} in {}{}",
        &s[..whole.start()],
        &caps[1],
        &caps[2],
        &s[whole.end()..]
    )
}

/// A surname, perhaps abbreviated, as the last word before an in-citation: not a lone capital.
static AUTHOR_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\p{Lu}[\p{L}'\-]+\.?$").unwrap());
/// A year, as the last word before an in-citation.
static YEAR_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?-u:\d{4})[a-z]?,?$").unwrap());

// ---- Step 47: stripInAuthorInParens ----

/// An author opening with a particle, up to its capital: "de Haan", "von Siebold", "van der Hoeven",
/// "d'Archiac". Not "'t", "den" or "der", which make "in" part of a surname ("Man in 't Veld",
/// "in den Bosch").
const PARTICLE_AUTHOR: &str = concat!(
    r"(?:(?:de|van|von|v\.|du|da|di|del|della|la|le|zu|zur)\s+(?:(?:der|den|dem|la|las|los)\s+)?",
    r"|d')\p{Lu}",
);

/// Java IN_AUTHOR_IN_PARENS (StripAndStash.java:152-154):
/// `\(([^()]*?)\s+(?:in|apud)\s+(\p{Lu}[^()]*?)\)`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode `\s`, ported verbatim. Both capture groups are LAZY (`[^()]*?`) — NO
/// lookaround, NO backreference -> the plain `regex` crate suffices (its leftmost-first match
/// semantics reproduce Java's backtracking result exactly for this lookaround-free,
/// backreference-free shape; confirmed empirically in an isolated scratch-crate spike against
/// the exact worked example below, not just assumed). group(1) = basionym author span,
/// group(2) = publication reference. Rust-only: the reference may also start with the anonymous
/// author "anon." (step 37 has already lower-cased "Anon."), as in "(Swainson in Anon. 1837)",
/// and the "in" may be capitalised, as in [`IN_AUTHOR`].
static IN_AUTHOR_IN_PARENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\(([^()]*?)\s+(?:in|In|apud)\s+((?:\p{{Lu}}|anon\.|{PARTICLE_AUTHOR})[^()]*?)\)"
    ))
    .unwrap()
});

/// Java IN_AUTHOR_YEAR (StripAndStash.java:241-242): `,?\s*(\d{3,4})\s*\.?\s*$`, no flags. Has
/// `\s`/`\d`, no `\p{...}`, no unescaped wildcard -> whole pattern ASCII-scoped. Shared between
/// `strip_in_author_in_parens` (this step) and `strip_in_author_citation` (step 48, below),
/// same as Java's own single static field. Of a range of years, group 2, the first is the name's, as
/// in an authorship without a citation. Rust-only: Java took the last of `1880-1885`.
static IN_AUTHOR_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:,?\s*(\d{3,4}[a-z]?)(-\d{2,4}(?:,\s*\d{4}-\d{2,4})*)?\s*\.?\s*)$").unwrap()
});

/// Java `StripAndStash.stripInAuthorInParens` (StripAndStash.java:1402-1428). An "in
/// <publication>" citation INSIDE a parenthesised basionym ("Hypsicera femoralis (Geoffroy in
/// Fourcroy, 1785)") is rewritten to just the basionym author, MOVING the publication's own
/// year onto the basionym when the basionym didn't already carry one — so it survives as a
/// normal "(Author, year)" basionym for the authorship parser and code
/// inference — and the publication text APPENDS to `publishedIn` (`add_published_in`, same
/// append-is-setPublishedIn-on-the-combined-string semantics described on that method). Spot-
/// checked against the Java CLI oracle: -> "Hypsicera femoralis (Geoffroy, 1785)" with
/// `publishedIn="Fourcroy, 1785"`, `publishedInYear=1785`. When the basionym ALREADY has its
/// own year ("(Smith, 1780 in Jones, 1900)"), that year is left alone — no double year is
/// appended, matching the `!YEAR_4DIGIT.matcher(basPart).find()` guard (`YEAR_4DIGIT`, batch
/// 1). A MID-STRING SPLICE (`s[..start] + newParens + s[end..]`), NOT a truncation — this can
/// fire on a basionym that isn't at the very end of the input, unlike most other steps in this
/// file. Guarded on a non-empty basionym author AND a reference at least 2 chars long (Java
/// `String.length()`, ported as `.chars().count()` — no astral characters expected in
/// bibliographic reference text).
fn strip_in_author_in_parens(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = IN_AUTHOR_IN_PARENS.captures(&s) {
        let whole = caps.get(0).unwrap();
        let bas_part = java_trim(&caps[1]).to_string();
        let reference = java_trim(&caps[2]).to_string();
        if !bas_part.is_empty() && reference.chars().count() >= 2 {
            if let Some((cited, validating)) = ex_after_in(&reference) {
                let keyword = s[caps.get(1).unwrap().end()..caps.get(2).unwrap().start()].trim();
                ctx.name
                    .add_warning(&format!("{}{keyword} {cited}", warnings::REMOVED_PREFIX));
                return format!(
                    "{}({bas_part} ex {validating}){}",
                    &s[..whole.start()],
                    &s[whole.end()..]
                );
            }
            ctx.name.add_published_in(&reference);
            ctx.set_pending_in_authors(true, in_citation::team(&reference));
            let new_parens = match IN_AUTHOR_YEAR.captures(&reference) {
                Some(ym) if !YEAR_4DIGIT.is_match(&bas_part) => {
                    if ym.get(2).is_some() {
                        ctx.name.add_warning(warnings::YEAR_INTERPRETED);
                    }
                    format!("({bas_part}, {})", &ym[1])
                }
                _ => format!("({bas_part})"),
            };
            return format!("{}{}{}", &s[..whole.start()], new_parens, &s[whole.end()..]);
        }
    }
    s
}

// ---- Step 48: stripInAuthorCitation ----

/// Java IN_AUTHOR (StripAndStash.java:148-149): `\s+(?:in|apud)\s+([\p{Lu}][^\s].*)$`, no
/// flags. `\s` (x2) ASCII-only (no `UNICODE_CHARACTER_CLASS`); `\p{Lu}` always Unicode;
/// `[^\s]` is a negated PREDEFINED shorthand class (same as a bare `\S`) — under Java's default
/// (non-Unicode) flags this means "not one of the 6 ASCII whitespace chars", spelled out here
/// as the literal negated ASCII whitespace class `[^\t\n\x0B\f\r ]` at the crate's
/// Unicode-default scope (same `SEROVAR_BARE` precedent from batch 1 — `(?-u:[^\s])`/
/// `(?-u:\S)` are both rejected by `regex-syntax` as "pattern can match invalid UTF-8"); `.*`
/// unescaped wildcard, Unicode default. No lookaround/backreference -> plain `regex` crate.
/// Rust-only: the reference may also be the anonymous author "anon." (step 37 has already
/// lower-cased "Anon."): "Swainson in Anon. 1837" -> author Swainson, publishedIn "anon. 1837".
/// Rust-only as well: a capitalised "In" ("Leach In Bowdich, 1819"), as 1,251 ChecklistBank rows
/// write it, every one of them a citation; Java read it as an author. And an author opening with a
/// particle ([`PARTICLE_AUTHOR`]): "Haime in d'Archiac & Haime, 1853".
static IN_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?-u:\s+)(?:in|In|apud)(?-u:\s+)((?:\p{{Lu}}[^\t\n\x0B\f\r ]|anon\.|{PARTICLE_AUTHOR}).*)$"
    ))
    .unwrap()
});

/// Java IN_AUTHOR_PAREN_YEAR (StripAndStash.java:243): `\((\d{4})\)`, no flags. Has `\d`, no
/// `\p{...}`, no unescaped wildcard (the parens are literal, escaped) -> whole pattern
/// ASCII-scoped.
static IN_AUTHOR_PAREN_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\((\d{4}[a-z]?)\))").unwrap());

/// Java `StripAndStash.stripInAuthorCitation` (StripAndStash.java:1430-1462). A trailing " in
/// <Author>" / " apud <Author>" tail ("Cantharus lineolatus Valenciennes in Cuvier &
/// Valenciennes, 1830", "Busk in Chimonides, 1987", "Small apud Britton & Wilson") is the
/// publication reference for the name — APPENDS to `publishedIn` (`add_published_in`) and
/// records a code-neutral `ctx.pending_year`/`pending_year_from_publication` via
/// `ParseContext::set_pending_publication_year` (first-writer-wins; a PARENTHESISED year is
/// tried FIRST so it takes precedence over a bare trailing year when both are present in the
/// same reference, e.g. "Kirchner (1988), Taxon 37: 5" pins 1988, not 5). Runs BEFORE the IPNI
/// / period-/comma-separated-reference patterns (steps 49-51) so an "Author in Source, Title
/// (Year)" tail is fully consumed here rather than partially matched by one of those. A
/// trailing sentence-final period after a closing paren is dropped (`ref.endsWith(").")`); a
/// period after anything else (an author abbreviation like "Fleisch.") is kept. Guarded on the
/// reference being at least 2 chars (Java `String.length()` -> `.chars().count()`, same as
/// step 47). All example refs above spot-checked against the Java CLI oracle, including the
/// "de"-particle author-list negative case ("Yin, Z.W. de Beer & Wingf." must NOT itself be
/// swallowed here — it isn't, since `IN_AUTHOR` requires a literal " in "/" apud " word, which
/// "de Beer" doesn't contain).
fn strip_in_author_citation(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = IN_AUTHOR.captures(&s) {
        let whole = caps.get(0).unwrap();
        let mut reference = java_trim(&caps[1]).to_string();
        if reference.ends_with(").") {
            reference.pop();
            reference = java_trim(&reference).to_string();
        }
        if reference.chars().count() >= 2 {
            let head = java_trim(&s[..whole.start()]);
            // "Anonymous in Lacepède ex Commerson": no author to take a name up from
            let anonymous = head
                .rsplit(' ')
                .next()
                .is_some_and(|w| w.to_lowercase().starts_with("anon"));
            if let Some((cited, validating)) = ex_after_in(&reference).filter(|_| !anonymous) {
                let keyword = s[whole.start()..caps.get(1).unwrap().start()].trim();
                ctx.name
                    .add_warning(&format!("{}{keyword} {cited}", warnings::REMOVED_PREFIX));
                return format!("{head} ex {validating}");
            }
            ctx.name.add_published_in(&reference);
            ctx.set_pending_in_authors(false, in_citation::team(&reference));
            if let Some(pyear) = IN_AUTHOR_PAREN_YEAR.captures(&reference) {
                ctx.set_pending_publication_year(&pyear[1]);
            }
            if let Some(ym) = IN_AUTHOR_YEAR.captures(&reference) {
                ctx.set_pending_publication_year(&ym[1]);
                if ym.get(2).is_some() {
                    ctx.name.add_warning(warnings::YEAR_INTERPRETED);
                }
            }
            return java_trim(&s[..whole.start()]).to_string();
        }
    }
    s
}

/// The `ex` in an `in` citation, "Mart. in DC. ex Duch.", "Hampe in C. Müller ex Gangulee, 1974":
/// the name of the author before the `in` was taken up by the author after the `ex`, so the
/// citation is "Mart. ex Duch." (#125). Where the work cited by the `in` belongs is unclear: in
/// "Mart. in DC. ex Duch." Duchartre published in de Candolle's Prodromus, in "Hampe in C. Müller
/// ex Gangulee" Hampe's name appeared in Müller's work and Gangulee published it later. It is
/// removed, with a warning, rather than read as the reference. The cited work, a plain author or
/// title without a page, year or list ("in Cuvier & Valenciennes, 1840 ex Ehrenberg" cites the
/// work of the name, and Ehrenberg's manuscript), and what follows the `ex`, which starts with a
/// capital; `None` otherwise.
fn ex_after_in(reference: &str) -> Option<(&str, &str)> {
    let at = reference.find(" ex ")?;
    let (cited, validating) = (reference[..at].trim(), reference[at + 4..].trim());
    (!cited.is_empty()
        && !cited.contains(|c: char| c.is_ascii_digit() || ",;()[]".contains(c))
        && !validating.contains(['(', ')', '[', ']'])
        && validating.starts_with(|c: char| c.is_uppercase()))
    .then_some((cited, validating))
}

// ---- Step 49: stripIpniCitation ----

/// Java IPNI_CITATION (StripAndStash.java:244-246):
/// `(?<=\s)[\p{Lu}][\p{L}.]+,\s+(.+\(\d{4}\))\.?\s*$`, `Pattern.UNICODE_CHARACTER_CLASS` -> keep
/// default Unicode `\s`, no ASCII scoping needed. LOOKBEHIND `(?<=\s)` (the author span must be
/// preceded by whitespace, checked but not consumed) -> needs `fancy_regex` (the `regex` crate
/// has no lookaround at all). Ported verbatim; IPNI's other form is [`strip_page_year_citation`]'s.
static IPNI_CITATION: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"(?:(?<=\s)[\p{Lu}][\p{L}.'\-]+,|(?<=\p{L}\.\s)f\.,?)\s+(.+\(\d{4}\))\.?\s*$")
        .unwrap()
});

/// Java IPNI_EMBEDDED_NOM_NOTE (StripAndStash.java:247-251), `Pattern.CASE_INSENSITIVE` (no
/// `UNICODE_CHARACTER_CLASS`, so Java's own `\s`/`\b`/`\d` here are ASCII-only). Trailing
/// LOOKAHEAD `(?=\(\d{4}\))` (the year parens are checked but not consumed) -> needs
/// `fancy_regex`. `fancy_regex` has no ASCII mode at all (`(?-u:…)` is a hard parse error,
/// unconditionally — see `GREEK_MARKER`'s doc comment in batch 1) -> `\s` spelled out as the
/// literal ASCII whitespace set `[ \t\n\x0B\f\r]`; `\d` spelled out as `[0-9]`
/// (`DOT_BEFORE_ALNUM` precedent, batch 2b — a literal class is unaffected by Unicode mode
/// either way, unlike a shorthand); `\b` left as `fancy_regex`'s only option (Unicode
/// word-boundary), the same rare, forced (not faithfulness-lapse) divergence as
/// `STRAIN_DESIGNATION` (batch 1). Built via `concat!` mirroring Java's own `"..." + "..."`
/// layout, one alternative per line, so it stays directly diffable against StripAndStash.java.
static IPNI_EMBEDDED_NOM_NOTE: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(concat!(
        r"(?i)[ \t\n\x0B\f\r]+((?:in[ \t\n\x0B\f\r]+obs\b\.?,?[ \t\n\x0B\f\r]*)?pro[ \t\n\x0B\f\r]+syn\b\.?",
        r"|nom\b\.?(?:[ \t\n\x0B\f\r]+[a-zA-Z][a-zA-Z.]*)*",
        r"|comb\b\.?(?:[ \t\n\x0B\f\r]+[a-zA-Z][a-zA-Z.]*)*",
        r"|orth\b\.?(?:[ \t\n\x0B\f\r]+[a-zA-Z][a-zA-Z.]*)*)[ \t\n\x0B\f\r]*(?=\([0-9]{4}\))",
    ))
    .unwrap()
});

/// Java IPNI_YEAR (StripAndStash.java:252): `\((\d{4})\)\s*\.?\s*$`, no flags -> whole pattern
/// ASCII-scoped.
static IPNI_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\((\d{4})\)\s*\.?\s*)$").unwrap());

/// An [`IPNI_CITATION`] "reference" of nothing but years: `1909 (1910)`, `1860-1862 (1859)`.
static YEARS_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?-u:\s*\d{4})[a-z]?(?:(?-u:\s*)[-\x{2013}](?-u:\s*\d{4})[a-z]?)?(?-u:\s*\(\d{4}\)\s*)$",
    )
    .unwrap()
});

/// Java `StripAndStash.stripIpniCitation` (StripAndStash.java:1464-1490). An IPNI-style
/// citation ("Kirchn., Annals and Magazine of Natural History (1988).") — an author span,
/// comma, then a publication title ending in a parenthesised year — OVERWRITES `publishedIn`
/// (`set_published_in`, Java's plain `setPublishedIn(ref)` with no null-check, since nothing
/// upstream can have already populated a reference by the time this step's pattern can match)
/// and records the pending publication year. Before overwriting, any nom-note keyword EMBEDDED
/// in the reference text just before the year parens ("Taxon nom. illeg. (1988)", "Taxon pro
/// syn. (1988)", "Taxon in obs., pro syn. (1988)", "Taxon comb. nov. (1988)") is spliced out
/// into `nomenclaturalNote` (APPEND, `add_nomenclatural_note`) and the reference is
/// re-squished (collapse the resulting double space via `MULTI_SPACE`, batch 1, then
/// `java_trim`) — all four spot-checked against the Java CLI oracle. Truncates the working
/// string to `pm.start(1)` (the START OF GROUP 1, NOT the whole match — the lookbehind makes
/// group 0 start at the author's own first letter, so truncating there would drop the author
/// too) then a dangling comma left over from "Author., " is explicitly stripped.
fn strip_ipni_citation(ctx: &mut ParseContext, s: String) -> String {
    // The comma before the title is dispensable only where the title is one beyond doubt: "Hook. f.
    // Fl. Brit. Ind. (1890)"
    let has_title = |caps: &fancy_regex::Captures<str>| {
        let title = caps.get(1).unwrap();
        s[..title.start()].trim_end().ends_with(',') || {
            let mut words = title
                .as_str()
                .split(|c: char| c == '.' || c.is_whitespace())
                .filter(|w| !w.is_empty())
                .map(str::to_lowercase);
            let first = words.next().unwrap_or_default();
            let second = words.next().unwrap_or_default();
            in_citation::opens_title(&first, &second)
        }
    };
    let caps = match IPNI_CITATION.captures(&s) {
        Ok(Some(c)) if has_title(&c) => c,
        _ => {
            let s = strip_page_year_citation(ctx, s);
            if ctx.name.published_in.is_some() {
                return s;
            }
            let s = strip_reference_after_year(ctx, s);
            return if ctx.name.published_in.is_none() {
                strip_abbreviated_title(ctx, s)
            } else {
                s
            };
        }
    };
    let mut group1 = caps.get(1).unwrap().range();
    // The comma of "Smith, Jones & Black, Zootaxa 1234: 45 (2010)" parts two authors; the title
    // starts after the last one.
    if let Some(team) = TEAM_CONNECTOR.find_iter(&s[group1.clone()]).last() {
        let after_team = group1.start + team.end();
        if let Some(comma) = s[after_team..group1.end].find(", ") {
            let title = after_team + comma + 2;
            if in_citation::continues_authors(&s[group1.start..title])
                && s[title..].starts_with(char::is_uppercase)
            {
                group1.start = title;
            }
        }
    }
    let cited = &s[group1.clone()];
    // A citation has a title: "Broun, 1909 (1910)" is a year with its imprint year in brackets
    // (ICZN Rec. 22A.2.3), whose "reference" `1909 (1910)` lost the actual year to the bracketed
    // one. Rust-only.
    // Nor is "Henssen & Wessels (1986)" one, but the team going on. A single word may be a title
    // ("Phytotaxa (2010)").
    let team = [" & ", " et ", " and "]
        .iter()
        .any(|and| cited.contains(and));
    if YEARS_ONLY.is_match(cited) || (team && in_citation::continues_authors(cited)) {
        return s;
    }
    let mut reference = java_trim(cited).to_string();
    if let Ok(Some(nm)) = IPNI_EMBEDDED_NOM_NOTE.captures(&reference) {
        let note_match = nm.get(1).unwrap();
        ctx.name
            .add_nomenclatural_note(java_trim(note_match.as_str()));
        let spliced = format!(
            "{} {}",
            &reference[..note_match.start()],
            &reference[note_match.end()..]
        );
        reference = java_trim(&MULTI_SPACE.replace_all(&spliced, " ")).to_string();
    }
    ctx.name.set_published_in(&reference);
    if let Some(ym) = IPNI_YEAR.captures(&reference) {
        ctx.set_pending_publication_year(&ym[1]);
    }
    let mut result = java_trim(&s[..group1.start]).to_string();
    if result.ends_with(',') {
        result.pop();
        result = java_trim(&result).to_string();
    }
    result
}

/// The end of IPNI's other citation form: volume, page and a bare year, "1: 563. 1865." (or after
/// a bracketed year, "8: 349 (2017). 2017"). Group 1 is the year. The volume may carry its issue
/// and the year follow the page without a full stop (#147): "Phytotaxa 181 (1): 18 2014", "Proc.
/// Linn. Soc. London 161: 166 1949", "Cathaya 6: 115 - 124 1994".
static PAGE_YEAR_TAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\d(?:\s*\(\d+(?:\s*[-\x{2013}]\s*\d+)?\))?\s*:\s*(?:[^:]*?\.\s+|\d+(?:\s*[-\x{2013}]\s*\d+)?\s+)(\d{4})\.?\s*$")
        .unwrap()
});

/// A volume and page: "21: 409", "21 (3): 409".
static VOLUME_PAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d(?:\s*\(\d+\))?\s*:\s*\d").unwrap());

/// An author-team connector, after which the title's comma comes.
static TEAM_CONNECTOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s(?:&|and|et)\s").unwrap());

/// IPNI's citation with volume, page and a bare year after the authors — `Spruce ex Benth., Gen.
/// Pl. 1: 563. 1865.`, 1.3k ChecklistBank authorships — whose title Java read as an author and the
/// page as the year. The title starts after the first comma that follows the last author: past
/// the team's last "&"/"and"/"et" (`B. B. Liu & J. Wen, Front. Plant Sci. 10 - 1731: 10. 2020`)
/// and outside any bracket (`(… W. B. Liao, Q. Fan & M. Y. Ding) …`), unless the "&" is the
/// title's own (`Kerr, Trans. & Proc. Bot. Soc. Edinburgh 30: 12. 1930`). Rust-only.
fn strip_page_year_citation(ctx: &mut ParseContext, s: String) -> String {
    let Some(tail) = PAGE_YEAR_TAIL.captures(&s) else {
        return s;
    };
    let volume_end = tail.get(0).unwrap().start() + 1;
    let head = &s[..volume_end];
    let title_comma = |from: usize| {
        let mut depth = 0i32;
        for (i, c) in head.char_indices() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if i >= from && depth == 0 => {
                    let title = &head[i + 1..];
                    if title.trim_start().starts_with(char::is_uppercase)
                        && !title.contains(['(', ')', '[', ']'])
                        && !java_trim(&head[..i]).is_empty()
                    {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        None
    };
    let after_team = TEAM_CONNECTOR.find_iter(head).last().map_or(0, |m| m.end());
    let Some(comma) = title_comma(after_team).or_else(|| title_comma(0)) else {
        return s;
    };
    // a list of several citations ("K. Koch, Linnaea 21: 409. 1848. Poa polygama (K. Koch) Steud.,
    // Syn. Pl. Glumac. 1: 255. 1854") is beyond telling authors from titles
    if PAGE_YEAR_TAIL.is_match(&s[..comma]) || VOLUME_PAGE.is_match(&s[..comma]) {
        return s;
    }
    let reference = java_trim(&s[comma + 1..]).trim_end_matches('.');
    ctx.name.set_published_in(java_trim(reference));
    ctx.set_pending_publication_year(&tail[1]);
    java_trim(&s[..comma]).to_string()
}

/// A journal and its numbering after an author's year, with no year of its own: "Smith, 1850
/// Journal of Zoology 8(5): 563", "Kuntze 1891, Rev. Gen. 2: 946" (#147). Group 1 is the name and
/// authorship up to the year, group 2 the reference.
static REFERENCE_AFTER_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\d{4}\)?)(?-u:\s*)[,.]?(?-u:\s+)(\p{Lu}[^:\d()]*[\p{L}.](?-u:\s+)\d+(?-u:\s*)(?:\(\d+(?:[-\x{2013}]\d+)?\))?(?-u:\s*):(?-u:\s*)\d+(?:(?-u:\s*)[-\x{2013}](?-u:\s*)\d+)?)\.?(?-u:\s*)$")
        .unwrap()
});

/// See [`REFERENCE_AFTER_YEAR`]: the reference is `publishedIn`, where the journal's title was
/// read as an author and its numbering dropped or left unparsed. Tried after IPNI's forms.
fn strip_reference_after_year(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = REFERENCE_AFTER_YEAR.captures(&s) else {
        return s;
    };
    ctx.name.set_published_in(java_trim(&caps[2]));
    // the year stands before the reference, and its first number is the volume: "Zootaxa 1723: 45"
    ctx.name.published_in_year = None;
    java_trim(&caps[1]).to_string()
}

/// An abbreviated title after the authors' comma, with no volume and page, or a page with no
/// volume: "Syn. Hepat.", "Bull. Misc. Inf. Kew 1929", "Fl. Peruv. Prodr.: 4. 1794", "Fl. Hongk.
/// 243. 1861." (#147). Two words at least. Group 1 is the numbering, group 2 the year after it.
static ABBREVIATED_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^\s*\p{Lu}\p{Ll}+\.(?:\s*(?:\p{Lu}[\p{L}'\-]*\.?|&|de|du|des|der|of|et|la|van|von))+",
        r"(?:([\s:,]*\d+(?:\s*\(\d+(?:\s*[-\x{2013}]\s*\d+)?\))?(?:\s*:\s*\d+(?:\s*[-\x{2013}]\s*\d+)?)?)",
        r"\.?(?:\s+(\d{4}))?)?\.?\s*$",
    ))
    .unwrap()
});

/// The end of an author team: its connector, then initials and names, perhaps a year, but no
/// abbreviated word — "Arch. Singh & Kamal" (Archana Singh), "Kirchm., Neuh. & L. Huber",
/// "Balloni, Mater. & Margheri 1971" — where a title goes on abbreviated ("Trans. & Proc.",
/// "Trans. Lit. & Phil. Soc. N. Y.").
static TEAM_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\s(?:&|et|and)\s+(?:\p{Lu}\.\s*)*\p{Lu}[\p{L}'\-]*",
        r"(?:\s+(?:\p{Lu}\.\s*)*\p{Lu}[\p{L}'\-]*)*(?:,?\s*\d{4})?\s*$",
    ))
    .unwrap()
});

/// See [`ABBREVIATED_TITLE`]: the title after the last comma outside brackets is `publishedIn`
/// when it opens like a title (`Syn.`, `Fl.`, `Diagn.`, `Bull. Misc.` …), as botanists cite a work
/// after the authors — `Nees, Syn. Hepat.`, which Java read as the author `Syn.Hepat.`. A given
/// or surname abbreviated like a title word before the team's end is no title ([`TEAM_END`]). The year
/// closing the numbering is the publication year. Rust-only.
fn strip_abbreviated_title(ctx: &mut ParseContext, s: String) -> String {
    let mut depth = 0i32;
    let mut comma = None;
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => comma = Some(i),
            _ => {}
        }
    }
    let Some(comma) = comma else {
        return s;
    };
    let tail = &s[comma + 1..];
    let Some(caps) = ABBREVIATED_TITLE.captures(tail) else {
        return s;
    };
    let mut words = tail
        .split(|c: char| c == '.' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase);
    let first = words.next().unwrap_or_default();
    let second = words.next().unwrap_or_default();
    let head = &s[..comma];
    // a list of several citations is beyond telling authors from titles, as in
    // [`strip_page_year_citation`]
    if !in_citation::opens_title(&first, &second)
        || TEAM_END.is_match(tail)
        || java_trim(head).is_empty()
        || s.contains(';')
        || PAGE_YEAR_TAIL.is_match(head)
        || VOLUME_PAGE.is_match(head)
    {
        return s;
    }
    let year = caps.get(2).or_else(|| {
        caps.get(1)
            .filter(|n| n.as_str().trim_start_matches([' ', ',', ':']).len() == 4)
    });
    // the full stop after the numbering ends the citation, the one after the title abbreviates it
    let reference = java_trim(tail);
    let reference = match reference.strip_suffix('.') {
        Some(r) if r.ends_with(|c: char| c.is_ascii_digit()) => r,
        _ => reference,
    };
    ctx.name.set_published_in(reference);
    if let Some(year) = year {
        ctx.set_pending_publication_year(java_trim(year.as_str()));
    }
    java_trim(&s[..comma]).to_string()
}

// ---- Step 50: stripPeriodSeparatedReference ----

// RULE: patterns on fancy_regex (backtracking) MUST keep Java's possessive/atomic
// quantifiers — only DROP possessives for patterns on the linear `regex` crate.
/// Java PERIOD_SEPARATED_REFERENCE (StripAndStash.java:253-266),
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode `\s`/`\p{...}` throughout, no
/// ASCII scoping needed. Internal NEGATIVE LOOKAHEAD (`(?!(?:of|in|de|et|the|und|für)\b)`,
/// excluding the connector words from the filler run) -> needs `fancy_regex` (the `regex`
/// crate has no lookaround at all). The POSSESSIVE quantifier (`*+`) wrapping that same
/// lookahead-guarded group is KEPT here as `*+` (see the RULE above): `fancy_regex` IS a
/// backtracking engine, and Java's own comment (StripAndStash.java:255-257) says the
/// possessive exists so "this can't blow up on a long connector-free run", so keeping it is
/// the faithful port of Java's own quantifier plus defence-in-depth. `fancy_regex` 0.14
/// parses `*+` natively (compiling it to an atomic group), so restoring it is a straight
/// verbatim port, not a restructuring.
///
/// NOTE — unlike `NOM_NOTE` (batch 2b), the possessive here is NOT strictly load-bearing:
/// this pattern's filler group is `\s+ <word>` (each iteration must consume one or more
/// whitespace chars THEN a letter-led word, and the following mandatory tail also opens
/// with `\s+`), so every partition of a whitespace-delimited run is unambiguous and plain
/// greedy `*` cannot backtrack exponentially. Measured directly (isolated scratch-crate
/// spike): `*+` and plain `*` are BOTH linear and near-identical here — ~735µs each on a
/// 640-word connector-free run, growing linearly, no cliff. Contrast `NOM_NOTE`, whose
/// inner `[\s.&]*[a-z][a-z.]*` genuinely allows ambiguous partitions: there greedy `*`
/// explodes to ~18ms (backtrack-limit no-match) while `*+` stays microseconds — THAT is a
/// load-bearing possessive. So `*+` is retained here for faithfulness + defence-in-depth,
/// not because dropping it would ReDoS; the regression test below is a linearity guard, not
/// proof of an averted cliff. Built via `concat!` mirroring Java's own `"..." + "..."`
/// layout.
static PERIOD_SEPARATED_REFERENCE: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(concat!(
        r"\s+[\p{Lu}][\p{L}]{2,}\.\s+",
        r"([\p{Lu}][\p{Ll}]{2,}[\p{L}.]*(?:\s+(?!(?:of|in|de|et|the|und|f\x{fc}r)\b)(?:[\p{Lu}][\p{L}.]+|[\p{Ll}][\p{L}]+))*+",
        r"\s+(?:of|in|de|et|the|und|f\x{fc}r)\s+.*)$",
    ))
    .unwrap()
});

/// Java PAGE_RANGE_TEST (StripAndStash.java:351): `.*\b\d{3,}-\d{3,}\b.*`, no flags. Has `\b`/
/// `\d` (x2 each), unescaped wildcard `.*` bookends -> only `\b`/`\d` ASCII-scoped. Called via
/// `.matches()` on a `.*CORE.*` shape -> RESTRUCTURED to an unanchored `is_match` on the core
/// alone (same precedent as `GREEK_MARKER_TEST`/`MANUSCRIPT_KEYWORD`/… — no name string embeds
/// a newline, so `.` matching "any non-newline char" makes the `.*` bookends a no-op either
/// way).
static PAGE_RANGE_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b\d{3,}-\d{3,}\b)").unwrap());

/// Java PERIOD_REF_YEAR (StripAndStash.java:267): `\b(\d{4})\b`, no flags -> whole pattern
/// ASCII-scoped. `.find()` takes the FIRST (leftmost) match. Distinct from `ParsedName::
/// set_published_in`'s OWN separate year derivation (which takes the LAST year-shaped match in
/// the full `publishedIn` string) — this extraction only ever feeds `ctx.pending_year`, not
/// `publishedInYear` directly.
static PERIOD_REF_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b(\d{4})\b)").unwrap());

/// Java `StripAndStash.stripPeriodSeparatedReference` (StripAndStash.java:1492-1521). A
/// "Surname. <Reference Title> ... <year> ..." citation — recognised by an English/Latin
/// preposition ("of"/"in"/"de"/"et"/"the"/"und"/"für") inside the title, rare inside author
/// names — OVERWRITES `publishedIn` (`set_published_in`, Java's plain `setPublishedIn(ref)`,
/// no null-check). A reference containing a numeric PAGE RANGE ("1658-1662") is a full
/// bibliographic citation whose trailing number is ambiguous with pagination, so the year is
/// NOT propagated and the strip is flagged `NOMENCLATURAL_REFERENCE` instead; a reference
/// without a page range propagates the first 4-digit year it contains as the pending
/// publication year, no warning. Truncates the working string to `pm.start(1)` (group 1's
/// start, keeping the leading "Surname." span — mirrors `strip_ipni_citation`'s identical
/// group(1)-not-group(0) truncation), then strips a trailing period LEFT OVER from the
/// surname's own abbreviation dot (`if (s.endsWith(".")) … .trim()` — WITH a re-trim here,
/// unlike the earlier `ref`-side period strip below, which has none: Java's own
/// `ref.substring(0, ref.length() - 1)` with no following `.trim()`). All three shapes
/// (page-range / clean-year / author-particle false-positive) spot-checked against the Java
/// CLI oracle.
fn strip_period_separated_reference(ctx: &mut ParseContext, s: String) -> String {
    let caps = match PERIOD_SEPARATED_REFERENCE.captures(&s) {
        Ok(Some(c)) => c,
        _ => return s,
    };
    let group1 = caps.get(1).unwrap();
    // an abbreviated author of two words and co-authors: "Müll. Hal. et Kindb.", "Hand. Mazz. et
    // Smith"
    if in_citation::continues_authors(group1.as_str()) {
        return s;
    }
    let mut reference = java_trim(group1.as_str()).to_string();
    if reference.ends_with('.') {
        reference.pop();
    }
    ctx.name.set_published_in(&reference);
    if PAGE_RANGE_TEST.is_match(&reference) {
        ctx.name.add_warning(warnings::NOMENCLATURAL_REFERENCE);
    } else if let Some(ym) = PERIOD_REF_YEAR.captures(&reference) {
        ctx.set_pending_publication_year(&ym[1]);
    }
    let mut result = java_trim(&s[..group1.start()]).to_string();
    if result.ends_with('.') {
        result.pop();
        result = java_trim(&result).to_string();
    }
    result
}

// ---- Step 51: stripCommaPrefixedReference ----

/// Java COMMA_PREFIXED_REFERENCE (StripAndStash.java:268-276),
/// `Pattern.UNICODE_CHARACTER_CLASS` -> keep default Unicode `\s`/`\p{...}` throughout, no
/// ASCII scoping needed. NO lookaround, NO backreference anywhere (unlike its
/// `PERIOD_SEPARATED_REFERENCE` sibling above: the connector words are excluded from the
/// filler via an explicit alternation branch — `on|and|for` are allowed lowercase filler
/// words, `of|in|de|et|the|und|für` are not — rather than a negative lookahead) -> the plain
/// `regex` crate suffices. Java's possessive quantifier (`*+`) is DROPPED here (ported as
/// plain `*`) per this port's RULE (see `strip_period_separated_reference`'s doc comment
/// above): the `regex` crate is an automaton (Thompson NFA/DFA simulation) with NO
/// backtracking at all, so it is always linear-time in the input length regardless of
/// possessive-or-not — there is categorically no catastrophic-backtracking failure mode
/// possible on this engine, so the possessive carries no meaning and dropping it is a
/// provably-safe restructuring (whereas `PERIOD_SEPARATED_REFERENCE`, on the backtracking
/// `fancy_regex` engine, keeps its `*+` for faithfulness even though — as that static's own
/// NOTE measures — its particular shape also happens to stay linear). (Confirmed empirically
/// during this step's TDD spike that the `regex` crate does not even reject a literal `*+` —
/// it silently reinterprets it as nested repetition `(X*)+`, which happens to match the same
/// language as plain `X*` for this shape but is a confusing way to spell "no possessive
/// semantics exist on this engine"; writing plain `*` is the honest, idiomatic port. A
/// 200-word connector-free run completes in well under 1ms either way — there was never a
/// ReDoS risk to begin with on this engine.) Built via `concat!` mirroring Java's own
/// `"..." + "..."` layout.
static COMMA_PREFIXED_REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\s+[\p{Lu}][\p{L}.]+,\s+",
        r"([\p{Lu}][\p{Ll}]{2,}[\p{L}.]*(?:\s+(?:[\p{Lu}][\p{L}.]+|on|and|for))*",
        r"\s+(?:of|in|de|et|the|und|f\x{fc}r)\s+.*)$",
    ))
    .unwrap()
});

/// Java `StripAndStash.stripCommaPrefixedReference` (StripAndStash.java:1523-1540). An
/// "Author(s), <Reference Title> …" citation with NO period after the author span (unlike step
/// 50's `PERIOD_SEPARATED_REFERENCE`) — the title must contain a recognisable connector
/// ("of"/"in"/"de"/"et"/"the"/"und"/"für") so a comma-separated co-author list isn't mistaken
/// for a reference — OVERWRITES `publishedIn` (`set_published_in`) and ALWAYS flags
/// `NOMENCLATURAL_REFERENCE` (unlike step 50, the year is never propagated onto the
/// combination authorship for this form — Java's own comment: the title's year is the
/// publication year of the article, not a zoological/botanical author-year citation).
/// Truncates to `pm.start(1)` (group 1's start, same "keep the author prefix" reasoning as
/// steps 49/50) then strips a dangling trailing comma.
fn strip_comma_prefixed_reference(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = COMMA_PREFIXED_REFERENCE.captures(&s) {
        let group1 = caps.get(1).unwrap();
        let reference = java_trim(group1.as_str()).to_string();
        // co-authors, not a title: "Yali Li, Sybren de Hoog, Ruoyu Li" lost all but the first
        // (#94), "Humb., Bonpland et Kunth ex Spreng." too
        if in_citation::continues_authors(&reference) {
            return s;
        }
        ctx.name.set_published_in(&reference);
        let mut result = java_trim(&s[..group1.start()]).to_string();
        if result.ends_with(',') {
            result.pop();
            result = java_trim(&result).to_string();
        }
        ctx.name.add_warning(warnings::NOMENCLATURAL_REFERENCE);
        return result;
    }
    s
}

// ---- Doubled brackets ----

/// Reduces brackets doubled by the source to single ones (#113): a pair directly inside another
/// pair of the same kind, `Atheta ((Datomicra)) particula`, `( (Hudson, 1895) )`, `[[L.]] Mill.`,
/// and an unmatched bracket next to one of the same kind, as an unclosed `((Roeth & O.Gruss)
/// Meneguzzo` or a surplus `(Leysser) ) Palisot de Beauvois`. Nested brackets that do enclose
/// something more are left alone: `((Hedw.) Fr.) Boud.`, `( (Sparrman), 1787)`. Rust-only.
pub(crate) fn collapse_double_brackets(s: String) -> String {
    if !s.contains(['(', '[']) {
        return s;
    }
    let chars: Vec<char> = s.chars().collect();
    let kind = |c: char| match c {
        '(' | ')' => Some(0),
        '[' | ']' => Some(1),
        _ => None,
    };
    // the matching partner of every bracket, per kind, or None where it has none
    let mut partner: Vec<Option<usize>> = vec![None; chars.len()];
    let mut open: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for (i, &c) in chars.iter().enumerate() {
        match (c, kind(c)) {
            ('(' | '[', Some(k)) => open[k].push(i),
            (_, Some(k)) => {
                if let Some(o) = open[k].pop() {
                    partner[o] = Some(i);
                    partner[i] = Some(o);
                }
            }
            _ => {}
        }
    }
    let next = |i: usize| (i + 1..chars.len()).find(|&j| !chars[j].is_whitespace());
    let prev = |i: usize| (0..i).rev().find(|&j| !chars[j].is_whitespace());
    let mut drop = vec![false; chars.len()];
    let mut drop_span = |from: usize, to: usize| drop[from..=to].iter_mut().for_each(|d| *d = true);
    for (i, &c) in chars.iter().enumerate() {
        if !matches!(c, '(' | '[') {
            continue;
        }
        match partner[i] {
            // the inner of two pairs whose brackets are only whitespace apart on both sides
            Some(close) => {
                let outer = prev(i).filter(|&o| chars[o] == c);
                if let Some(oc) = outer.and_then(|o| partner[o]) {
                    if next(close) == Some(oc) {
                        drop_span(outer.unwrap() + 1, i);
                        drop_span(close, oc - 1);
                    }
                }
            }
            // an unclosed bracket opening another one
            None => {
                if let Some(inner) = next(i).filter(|&j| chars[j] == c) {
                    drop_span(i, inner - 1);
                }
            }
        }
    }
    // a surplus closing bracket after another one
    for (i, &c) in chars.iter().enumerate() {
        if matches!(c, ')' | ']') && partner[i].is_none() {
            if let Some(before) = prev(i).filter(|&j| chars[j] == c) {
                drop_span(before + 1, i);
            }
        }
    }
    if !drop.contains(&true) {
        return s;
    }
    chars
        .iter()
        .zip(drop)
        .filter(|(_, d)| !d)
        .map(|(c, _)| c)
        .collect()
}

// ---- Text after the year that closes an authorship ----

/// A bracket opened after the year of an authorship and never closed, at the end: `Dobson, 1878
/// [nomen nudum`, `Fairm., 1899 (1900`. Group 1 what comes before the bracket, group 2 the bracket,
/// group 3 its content.
static UNCLOSED_BRACKET_AFTER_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\p{L}.*?[,\s](?:1[5-9][0-9]{2}|20[0-9]{2})[a-z]?\)?[,\s]*)([\[(])([^\[\]()]*[^\[\]()\s])(?-u:\s*)$").unwrap()
});

/// Closes a bracket left open after the year ([`UNCLOSED_BRACKET_AFTER_YEAR`]), so that the steps
/// for a bracketed note, an imprint year or a citation read it as they read a closed one; left
/// open, its content was taken for an author (`Dobson & nomen nudum, 1878`, #106).
fn close_bracket_after_year(_ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = UNCLOSED_BRACKET_AFTER_YEAR.captures(&s) else {
        return s;
    };
    let close = if &caps[2] == "[" { ']' } else { ')' };
    format!("{}{}{}{close}", &caps[1], &caps[2], &caps[3])
}

/// A bracket after the year that closes an authorship, at the end: `Lesson, 1842 [incorrect
/// subsequent spelling]`, `(R. A. Philippi, 1900) [preoccupied]`, `(Haitlinger, 2003) [L]`,
/// `Siddiqi, 1970 (Jairajpuri & Ahmad, 1992)`. Group 1 what comes before it, group 2 the bracket,
/// group 3 or 4 its content.
static BRACKET_AFTER_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\p{L}.*?[,\s](?:1[5-9][0-9]{2}|20[0-9]{2})[a-z]?\)?)[,\s]*(\[([^\[\]]*)\]|\(([^()]*)\))(?-u:\s*)\.?(?-u:\s*)$").unwrap()
});

/// The content of an "(ex Cuvier)" or "(ex. Le Calvez, 1949)" bracket, which names an ex-author.
static EX_AUTHOR_BRACKET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?-u:\s*)ex\.?(?-u:\s+)\p{Lu}").unwrap());

/// A capitalised word after the year that closes an authorship, at the end: a family-group name
/// (`Grosmann, 1935 Phylloxeroidea`, `(Signoret, 1869) Coccoidea`) or a remark (`Levi, 1988 New`).
/// Group 1 what comes before it, group 2 a comma before the year, group 3 a bracket closed after
/// it, group 4 the word.
static WORD_AFTER_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*\p{L}.*?(?:(,)(?-u:\s*)|(?-u:\s+))(?:1[5-9][0-9]{2}|20[0-9]{2})[a-z]?(\)?))(?-u:\s+)(\p{Lu}[\p{L}\-]+)(?-u:\s*)$").unwrap()
});

/// A status of the name, as the Mammal Diversity Database and the ICZN word it: `incorrect
/// subsequent spelling`, `preoccupied`, `nomen nudum`, `rejected by fiat`, `placed on index`.
static NOMENCLATURAL_STATUS_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)^(?:",
        r"(?:in)?correct(?-u:\s+)(?:original(?-u:\s+)|subsequent(?-u:\s+))?spelling(?:(?-u:\s).*)?",
        r"|orig(?:inal|\.)(?-u:\s*)(?:orthography|spelling)",
        r"|(?:un)?justified(?-u:\s+)emendation|as(?-u:\s+)emended",
        r"|preoccupied|infrasubspecific|variant|original|variety(?-u:\s+)or(?-u:\s+)form",
        r"|inconsistently(?-u:\s+)binominal|nomen(?-u:\s+)\p{L}+",
        r"|placed(?-u:\s+)on(?-u:\s+)(?:the(?-u:\s+))?(?:official(?-u:\s+))?index.*",
        r"|(?:partially(?-u:\s+))?suppressed|rejected(?:(?-u:\s+)by(?-u:\s+)fiat)?",
        r"|new(?-u:\s+)(?:combination|name|replacement(?-u:\s+)name|status)|replacement(?-u:\s+)name",
        r"|unavailable(?:(?-u:\s+)name)?",
        r"|in(?-u:\s+)error|ex(?-u:\s+)errore|errore?(?-u:\s+)typographic(?:us|al)|sphalm",
        r"|status(?-u:\s+)unclear|as(?-u:\s+)(?:var|subsp|ssp|f|form)",
        r")\.?$",
    ))
    .unwrap()
});

/// A name not published, as a manuscript marker after the authors says (`Grunow ms`): `(ms)`,
/// `(in litteris)`, `[unpublished thesis]`.
static MANUSCRIPT_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:ms|msc|ined|unpubl?|unpublished(?:(?-u:\s).*)?|in(?-u:\s+)(?:litt?|litteris|press|prep|preparation|sched|schedis|coll|herb|hort))\.?$",
    )
    .unwrap()
});

/// A note on the taxon concept rather than the name: `fide Smith 1943`, `teste Scudder 1882`,
/// `sensu Hamer et al., 1994`, `nec Breuning, 1927`.
static TAXONOMIC_NOTE_LEAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:fide|teste|vide|sensu|sec|auctt?|auctorum|non|nec|not|lapsus|misspelling|misapplied|misident)\b").unwrap()
});

/// "In part", as `pro parte` after the authors: `(partim)`, `(p.p.)`, `[in part]`, `(part)`.
static PRO_PARTE_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:partim|part|pars|p\.(?-u:\s*)p|pro(?-u:\s+)parte|in(?-u:\s+)part)\.?$")
        .unwrap()
});

/// Files a note found after an authorship by what it says: a status of the name
/// ([`NOMENCLATURAL_STATUS_NOTE`], [`MANUSCRIPT_NOTE`]), a note on the concept ([`TAXONOMIC_NOTE_LEAD`]), `extinct`, or
/// `pro parte` (doubtful, as [`strip_pro_parte`] has it). Anything else is left unparsed, a life
/// stage (`[L]`), a month (`(May)`), another citation (`(Jairajpuri & Ahmad, 1992)`): never an
/// author.
fn file_note_after_authorship(ctx: &mut ParseContext, content: &str, verbatim: &str) {
    let note = collapse_whitespace(java_trim(content));
    if note.eq_ignore_ascii_case("extinct") {
        ctx.name.extinct = true;
    } else if PRO_PARTE_NOTE.is_match(&note) {
        ctx.name.doubtful = true;
    } else if MANUSCRIPT_NOTE.is_match(&note) {
        ctx.name.manuscript = true;
        ctx.name.add_nomenclatural_note(&note);
    } else if NOMENCLATURAL_STATUS_NOTE.is_match(&note) {
        ctx.name.add_nomenclatural_note(&note);
    } else if TAXONOMIC_NOTE_LEAD.is_match(&note) {
        ctx.name.add_taxonomic_note(&note);
    } else {
        ctx.set_pending_unparsed(java_trim(verbatim));
    }
}

/// The year closes an author team, so what follows it is no author (#106). A bracket after it
/// ([`BRACKET_AFTER_YEAR`]) is filed by [`file_note_after_authorship`]: it was read as one more
/// author (`Lesson & incorrect subsequent spelling, 1842`), or after a basionym as the author of
/// the combination (`(Haitlinger, 2003) L.`). A word after it ([`WORD_AFTER_YEAR`]) is left
/// unparsed when it names a family group, or follows a comma and the year: after a basionym's
/// bracket any other word is the author of the combination. Not in a provisional name, whose phrase
/// takes it all: `Cruznema sp. Davies, 2011 (Waite Nematode Collection WNC 519)`.
fn stash_text_after_year(ctx: &mut ParseContext, s: String) -> String {
    if let Some(caps) = BRACKET_AFTER_YEAR.captures(&s) {
        let content = caps.get(3).or(caps.get(4)).map_or("", |m| m.as_str());
        // a number, an imprint year left over: "Lea, 1908 (09)", "Cook, 1985(1983?)"; or the
        // ex-author whose name the author made available, "Oken, 1817 (ex Cuvier)" (#128)
        if !content.chars().any(char::is_alphabetic)
            || INDET_MARKER_WORD.is_match(&caps[1])
            || EX_AUTHOR_BRACKET.is_match(content)
        {
            return s;
        }
        file_note_after_authorship(ctx, content, &caps[2]);
        return java_trim(&caps[1]).to_string();
    }
    if let Some(caps) = WORD_AFTER_YEAR.captures(&s) {
        let word = &caps[4];
        let after_comma = caps.get(2).is_some() && caps[3].is_empty();
        if (FAMILY_GROUP_ENDING.is_match(word)
            || (after_comma && !MANUSCRIPT_KEYWORD.is_match(word)))
            && !INDET_MARKER_WORD.is_match(&caps[1])
        {
            ctx.set_pending_unparsed(word);
            return java_trim(&caps[1]).to_string();
        }
    }
    s
}

/// Lower-case words in round brackets after the author of a name, at the end: `Pennisetum
/// setaceum (Forssk.) Chiov. (native)`, `Andreaea rothii ssp. falcata (Schimp.) Lindb. (huntii)`.
/// The author follows an epithet, so a bracket after a uninomial (`Acantharea (awaiting
/// allocation)`) is left alone, and so is one after a letter (`Acacia decurrens var. B (beta)`).
/// Group 1 what comes before the bracket, group 2 its content.
static TRAILING_LOWERCASE_BRACKET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*(?-u:\s)\p{Ll}[\p{Ll}\-.]*(?-u:\s+)(?:.*(?-u:\s))?(?:\p{Lu}[\p{L}'.\-]+|\(.*\)))(?-u:\s+)\((\p{Ll}[\p{Ll}\-]+(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+)*)\)(?-u:\s*)$").unwrap()
});

/// The same in a separately supplied authorship: `(Forssk.) Chiov. (native)`.
static TRAILING_LOWERCASE_BRACKET_OF_AUTHORSHIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*(?:\p{Lu}[\p{L}'.\-]+|\)))(?-u:\s+)\((\p{Ll}[\p{Ll}\-]+(?:(?-u:\s+)\p{Ll}[\p{Ll}\-]+)*)\)(?-u:\s*)$").unwrap()
});

/// What an author's own bracket may hold: `filius`, `fils`.
static AUTHOR_SUFFIX_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:fil|filius|fils|junior|senior|pater)$").unwrap());

/// A bracketed remark (`native`, `introduced`) or alternative epithet (`huntii`) after the authors
/// was glued to the last of them, its space removed: "Chiov.native" (#107). It is filed as a note
/// after the year is ([`file_note_after_authorship`]), mostly left unparsed.
fn stash_trailing_lowercase_bracket(ctx: &mut ParseContext, s: String) -> String {
    stash_lowercase_bracket(ctx, s, &TRAILING_LOWERCASE_BRACKET)
}

/// [`stash_trailing_lowercase_bracket`] for a separately supplied authorship, which starts with
/// the author.
fn stash_trailing_lowercase_bracket_of_authorship(ctx: &mut ParseContext, s: String) -> String {
    stash_lowercase_bracket(ctx, s, &TRAILING_LOWERCASE_BRACKET_OF_AUTHORSHIP)
}

fn stash_lowercase_bracket(ctx: &mut ParseContext, s: String, re: &Regex) -> String {
    let Some(caps) = re.captures(&s) else {
        return s;
    };
    if AUTHOR_SUFFIX_WORD.is_match(&caps[2]) || INDET_MARKER_WORD.is_match(&caps[1]) {
        return s;
    }
    let bracket = format!("({})", &caps[2]);
    file_note_after_authorship(ctx, &caps[2], &bracket);
    java_trim(&caps[1]).to_string()
}

// ---- Step 52: stripManuscriptMarker ----

/// Java MANUSCRIPT_MARKER (StripAndStash.java:277-279):
/// `\s*,?\s+(ined\.?|ms\.?|msc\.?|unpublished)\s*$`, `Pattern.CASE_INSENSITIVE` (no
/// `UNICODE_CHARACTER_CLASS`) -> `\s` ASCII-only. No `\p{...}`, no unescaped wildcard -> whole
/// pattern ASCII-scoped. No lookaround/backreference -> plain `regex` crate.
/// Rust-only, the markers of a name found in a letter or on a herbarium label rather than in print:
/// "in litt."/"in lit."/"in litteris", "i.l." (lower case only: "I.L." are initials), "in sched."/
/// "in schedis" — 640 ChecklistBank authorships, all read as authors by Java. Also before a year
/// (`Schwager ms., 1866`): [`MANUSCRIPT_MARKER_BEFORE_YEAR`].
static MANUSCRIPT_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)(?-u:\s*,?\s+({MS_MARKERS})\s*)$")).unwrap());

/// The alternatives of [`MANUSCRIPT_MARKER`] and [`STANDALONE_MS`].
const MS_MARKERS: &str = r"ined\.?|ms\.?|msc\.?|unpublished|unpubl\.?|in\s+litt(?:\.|eris)?|in\s+lit\.|in\s+sched(?:\.|is)|in\s+prep(?:\.|aration)?|in\s+(?:coll|herb|hort)\.|(?-i:i\.\s?l\.)";

/// A manuscript marker before the year: "Schwager ms., 1866", "Grunow in litteris, 1863".
static MANUSCRIPT_MARKER_BEFORE_YEAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)(?-u:\s*,?\s+({MS_MARKERS})\s*,?\s*(\d{{4}}[a-z]?)\s*)$"
    ))
    .unwrap()
});

/// A manuscript name another author published: "Kuroda MS in Kira, 1959", "(Busk ms in
/// Chimonides, 1987)". A plain "A in B" makes A the author, published within B's work; the
/// manuscript mark says A never published it, B did — the ex relation, "Kuroda ex Kira, 1959". Group
/// 1 = the author's last character, group 2 = the publisher's first letter.
static MANUSCRIPT_IN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([\p{L}.])(?-u:\s*,?\s+)(?:MS|ms|Ms|msc|MSC|ined)\.?(?-u:\s+)in(?-u:\s+)(\p{Lu})")
        .unwrap()
});

/// See [`MANUSCRIPT_IN`]: rewritten to the form the authorship parser reads as an ex citation of a
/// manuscript name, "A MS, B" ("Carpenter MS, Dall"), so neither the manuscript flag nor the
/// in-citation is set — the name is published.
/// Rust-only; run on the name string and a separate authorship.
pub(crate) fn manuscript_in_as_ex(s: &str) -> String {
    MANUSCRIPT_IN.replace_all(s, "${1} MS, ${2}").into_owned()
}

/// A manuscript marker of an author inside a bracket, closing it or before the bracket's "in"
/// citation: "(Parreyss, MS.)", "(Kuroda MS in Kira, 1959)", and "in litt." or "i.l." of a name
/// found in a letter, "(Menke in litt.)", "(Karny i.l. )" (#150). Java read "MS" as the initials of
/// "M.S.Parreyss". Group 1 = the author or year before it, group 2 = the marker with its
/// separator, group 3 = the marker, group 4 = what follows it.
static BRACKETED_MANUSCRIPT_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"([\p{Lu}\d][\p{L}\d.'\-]*)((?-u:\s*,?\s+)((?i:ms|msc|ined)\.?|(?i:in(?-u:\s+)litt?(?:eris|\.)?)|i\.(?-u:\s?)l\.))((?-u:\s*)\)|(?-u:\s+)in(?-u:\s))",
    )
    .unwrap()
});

/// An "ex" in a bracket: "(ex Kirby MS)", "(? ex Dej. MS)", "(ex. Sol. MS)".
static EX_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\bex\b)").unwrap());

/// See [`BRACKETED_MANUSCRIPT_MARKER`]: the marker is dropped from inside its bracket and sets
/// `manuscript` with the lower-cased marker as the note, as a trailing one does. Rust-only.
pub(crate) fn strip_bracketed_manuscript_marker(s: &str, name: &mut ParsedName) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for caps in BRACKETED_MANUSCRIPT_MARKER.captures_iter(s) {
        let marker = caps.get(2).unwrap();
        let before = &s[..marker.start()];
        let Some(open_at) = before.rfind('(') else {
            continue;
        };
        // inside the bracket, which opens the authorship or follows the epithet: not one between
        // an author and the year ("Doubleday (Boisd. MS) 1844"), nor an "(ex Kirby MS)", whose
        // ex-author reading is still open (#66)
        let inside = before.matches('(').count() > before.matches(')').count();
        let after_author = s[..open_at]
            .split_whitespace()
            .next_back()
            .is_some_and(|w| w.starts_with(|c: char| c.is_uppercase()));
        let ex_said = EX_WORD.is_match(&s[open_at..marker.start()]);
        // between an author and the year, the bracket names whose manuscript or letter the author
        // published the name from, as "Stephens (ex Kirby MS) 1828" says it: "Doubleday (Boisd.
        // MS) 1844", "Klug (Dej. in litt.) 1829" are Boisd. ex Doubleday and Dej. ex Klug
        if inside && after_author && !ex_said && open_at >= last && caps[4].trim_start() == ")" {
            out.push_str(&s[last..=open_at]);
            out.push_str("ex ");
            out.push_str(&s[open_at + 1..marker.start()]);
            out.push_str(&caps[4]);
            last = caps.get(4).unwrap().end();
            continue;
        }
        // "(W. Thompson, 1840, ex Forbes MS)": Forbes's manuscript, the name Thompson's, as the
        // zoologists write it (#166) — rewritten "(Forbes MS, W. Thompson, 1840)"; "MS" were the
        // initials of "M.S.Forbes", and are after a dotted author ("Cuv. MS"), so "ms". A bare "(ex
        // Kirby MS)" stays.
        if inside && ex_said && open_at >= last && caps[4].trim_start() == ")" {
            let content = &s[open_at + 1..marker.start()];
            if let Some((pre, post)) = content.rsplit_once(" ex ") {
                let pre = java_trim(pre).trim_end_matches(',');
                if pre.chars().any(char::is_uppercase) && !post.contains(" ex ") {
                    out.push_str(&s[last..=open_at]);
                    out.push_str(&format!("{} ms, {pre}", java_trim(post)));
                    out.push_str(&caps[4]);
                    last = caps.get(4).unwrap().end();
                    continue;
                }
            }
        }
        if !inside || after_author || ex_said {
            continue;
        }
        out.push_str(&s[last..marker.start()]);
        out.push_str(&caps[4]);
        last = caps.get(4).unwrap().end();
        name.manuscript = true;
        let tag = caps[3].to_lowercase();
        if !name
            .nomenclatural_note
            .as_deref()
            .is_some_and(|existing| contains_words(existing, &tag))
        {
            name.add_nomenclatural_note(&tag);
        }
    }
    out.push_str(&s[last..]);
    out
}

fn strip_bracketed_manuscript(ctx: &mut ParseContext, s: String) -> String {
    strip_bracketed_manuscript_marker(&s, &mut ctx.name)
}

/// Java `StripAndStash.stripManuscriptMarker` (StripAndStash.java:1542-1555). A trailing
/// manuscript marker ("ined."/"ms."/"msc."/"unpublished", any case, with an optional leading
/// comma) sets `manuscript = true` and APPENDS the LOWER-CASED tag to `nomenclaturalNote`
/// (`add_nomenclatural_note`) — spot-checked against the Java CLI oracle: "Acacia bicolor
/// Bojer ms." -> `manuscript=true`, `nomenclaturalNote="ms."`, working string "Acacia bicolor
/// Bojer". Runs AFTER `strip_in_author_citation` (step 48) so a trailing "Busk ms in
/// Chimonides, 1987" cleanly strips both (the in-author tail first, leaving "Busk ms" for this
/// step to finish).
fn strip_manuscript_marker(ctx: &mut ParseContext, s: String) -> String {
    strip_trailing_manuscript_marker(&s, &mut ctx.name)
}

/// [`strip_manuscript_marker`] for any authorship string — also run on a separately supplied
/// authorship, where Java only knew a marker that is the whole string ([`STANDALONE_MS`]), so
/// "Mill. ined." / "(Fr.) anon. ined." came out as the author "Mill.ined." / "anon.ined.", with no
/// manuscript flag.
pub(crate) fn strip_trailing_manuscript_marker(s: &str, name: &mut ParsedName) -> String {
    if let Some(caps) = MANUSCRIPT_MARKER_BEFORE_YEAR.captures(s) {
        let (marker, year) = (caps.get(1).unwrap(), caps.get(2).unwrap());
        let rest = strip_trailing_manuscript_marker(&s[..marker.end()], name);
        // the comma, or its absence, is evidence of the code
        let sep = if s[marker.end()..year.start()].contains(',') {
            ", "
        } else {
            " "
        };
        return format!("{rest}{sep}{}", year.as_str());
    }
    if let Some(caps) = MANUSCRIPT_MARKER.captures(s) {
        let whole = caps.get(0).unwrap();
        let tag = collapse_whitespace(&caps[1].to_lowercase());
        // "Nardo, 1847 ex Chiereghini ms": the manuscript is the ex-author's, the one before it
        // published the name, in the zoologists' order (#166) — written as "Stephens (ex Kirby MS)
        // 1828" is, so neither the flag nor the note is set
        if !tag.starts_with("ined") && tag != "unpublished" {
            if let Some(ex) = EX_MANUSCRIPT_AUTHOR.captures(java_trim(&s[..whole.start()])) {
                return format!("{} (ex {})", &ex[1], &ex[2]);
            }
        }
        name.manuscript = true;
        // once: sources repeat it in the separate authorship
        if !name
            .nomenclatural_note
            .as_deref()
            .is_some_and(|existing| contains_words(existing, &tag))
        {
            name.add_nomenclatural_note(&tag);
        }
        // "F.C.How ex ined." — the unpublished name is How's; a dangling "ex" would drop him
        let rest = java_trim(&s[..whole.start()]);
        return java_trim(DANGLING_EX.replace(rest, "").as_ref()).to_string();
    }
    s.to_string()
}

/// An authorship ending in "ex" and the author whose manuscript or letter a trailing marker cites:
/// "Nardo, 1847 ex Chiereghini", "Grateloup ex Mertens". Group 1 is what precedes, ending in an
/// author or a year, group 2 the ex-author.
static EX_MANUSCRIPT_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(.*(?:\p{Lu}[\p{L}.'\-]*|\d{4}\)?))(?-u:\s+)ex\.?(?-u:\s+)(\p{Lu}[^()\d]*?)$")
        .unwrap()
});

/// A trailing "ex" left without its author once a manuscript marker is removed. Rust-only.
static DANGLING_EX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\s+ex\.?)$").unwrap());

// ---------------------------------------------------------------------------------
// Batch 5 / 2e (steps 53-55, THE FINAL StripAndStash batch): suprarank prefix, leading
// infrageneric marker, phrase name. Landing this batch flips the golden-harness gate
// (`tests/parse_golden.rs`) from a deferred baseline print to a real `assert_eq!(…, 0)`
// over the 10 downstream-independent fields — see that file's own module doc.
//
// NOTE: Java's separate `stripAuthorshipMarkers` auxiliary-authorship reimplementation is
// NOT part of this ordered `run()` dispatch at all (see the investigation §4) — it is only
// ever invoked on the caller-supplied `authorship` string, from `pipeline::mod`'s
// aux-authorship path. It is NOT ported here (alongside these three steps); it's ported
// later in this same file, as its own separate, shorter, ordered step list — see
// `strip_authorship_markers` and the section doc comment above it (Phase 1 Slice 4 Task 4).
//
// This batch also extends `model::enums::Rank` with 18 new variants these three steps
// reference — the suprageneric family-group ranks for step 53, plus SUBGENUS and the
// botanical/zoological section/series pairs for step 54's `RANK_MARKER_MAP_INFRAGENERIC`
// subset + `BOT_TO_ZOOL` remap (see `Rank`'s own doc comment for the itemised list and
// exact Java source line references). Step 55 needs no new variants: SPECIES/SUBSPECIES/
// VARIETY/FORM already exist from earlier batches.
// ---------------------------------------------------------------------------------

// ---- Step 53: stripSupraRankPrefix ----

/// Java `SUPRA_RANK_MARKERS` (StripAndStash.java:1693-1701): the suprageneric
/// family-group rank markers `SUPRA_RANK_PREFIX` (below) can capture as its group 1,
/// mapped to the `Rank` they pin. MINIMAL port covering exactly the 8 distinct words the
/// regex's own alternation (`subfam(?:ily)?|subtrib(?:e)?|supertrib|infratrib|trib(?:e)?`)
/// can produce — a case-folded `match`, not a `HashMap`, following
/// `is_known_infraspecific_marker`'s (batch 1) precedent for a small fixed
/// string-to-value lookup. `word` must already be lower-cased by the caller (mirrors
/// Java's own `pm.group(1).toLowerCase()` immediately before the map lookup).
fn supra_rank_marker(word: &str) -> Option<Rank> {
    match word {
        "subfam" | "subfamily" => Some(Rank::Subfamily),
        "trib" | "tribe" | "tribus" => Some(Rank::Tribe),
        "subtrib" | "subtribe" | "subtribus" => Some(Rank::Subtribe),
        "supertrib" | "supertribe" | "supertribus" => Some(Rank::Supertribe),
        "infratrib" | "infratribe" | "infratribus" => Some(Rank::Infratribe),
        "subfamilia" => Some(Rank::Subfamily),
        "fam" | "family" | "familia" => Some(Rank::Family),
        "superfam" | "superfamily" | "superfamilia" => Some(Rank::Superfamily),
        _ => None,
    }
}

/// Java SUPRA_RANK_PREFIX (StripAndStash.java:1725-1729):
/// `^(?:[\p{Lu}][\p{L}]{2,}\s+)?(subfam(?:ily)?|subtrib(?:e)?|supertrib|infratrib|trib(?:e)?)\.?\s+(?=[\p{Lu}])`,
/// (plus an optional `notho` prefix on the marker, #167),
/// `Pattern.UNICODE_CHARACTER_CLASS | Pattern.CASE_INSENSITIVE` -> keep default Unicode
/// `\s`, add `(?i)`. Trailing LOOKAHEAD `(?=[\p{Lu}])` (the following capitalised name is
/// checked but not consumed, so it stays in the returned remainder) -> needs `fancy_regex`
/// (the `regex` crate has no lookaround at all). No nested/ambiguous quantifiers anywhere
/// in this pattern (the leading family-group is merely optional, not repeated) — no ReDoS
/// exposure to weigh, unlike some of the batch 2d fancy_regex patterns.
static SUPRA_RANK_PREFIX: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r"(?i)^(?:([\p{Lu}][\p{L}]{2,})\s+)?((?:notho)?(?:(?:sub|super)?fam(?:ily|ilia)?|(?:sub|super|infra)?trib(?:e|us)?))\.?\s+(?=([\p{Lu}][\p{L}]*))",
    )
    .unwrap()
});

/// Java `StripAndStash.stripSupraRankPrefix` (StripAndStash.java:1557-1570). A leading
/// "<Family> <suprageneric-rank-marker> <Name> [Author …]" ("Poaceae subtrib.
/// Scolochloinae Soreng") — or a bare marker with no family prefix ("subtrib.
/// Scolochloinae Soreng") — pins `ctx.name.rank` from the marker and strips BOTH the
/// optional family prefix and the marker itself (`s[whole.end()..]`, not just past the
/// marker), leaving the inner uninomial (plus any trailing author) for the rest of the
/// pipeline to parse. Unconditional overwrite: Java's `ctx.name.setRank(r)` here carries
/// no "only if unset" guard, unlike step 54's `code` handling below. Both the bare-marker
/// and family-prefixed forms spot-checked against the Java CLI oracle: "subtrib.
/// Scolochloinae Soreng" and "Poaceae subtrib. Scolochloinae Soreng" both come back
/// `rank=SUBTRIBE`, `uninomial=Scolochloinae` (the family prefix, when present, is
/// discarded entirely, not preserved anywhere in the parsed output).
/// A family-group name by its ending: a family, subfamily, tribe or subtribe of either code.
/// Two letters are a stem: Apidae, Suidae, Boinae, Apini, Poeae.
fn is_family_group(word: &str) -> bool {
    [
        "aceae", "oidea", "idae", "odae", "oideae", "eae", "inae", "ini",
    ]
    .iter()
    .any(|e| word.len() >= e.len() + 2 && word.ends_with(e))
}

fn strip_supra_rank_prefix(ctx: &mut ParseContext, s: String) -> String {
    if let Ok(Some(caps)) = SUPRA_RANK_PREFIX.captures(&s) {
        let marker = caps.get(2).unwrap().as_str().to_lowercase();
        let epithet = caps.get(3).unwrap().as_str();
        // "tribus" is new here, and taken only before a capital ("Tribus chareae" is no tribe
        // the parser can tell)
        if marker == "tribus" && !epithet.starts_with(char::is_uppercase) {
            return s;
        }
        // the markers Java did not know, only before a name: "Ausidae fam. nov.", "Aus family Smith"
        let new_marker = matches!(
            marker.as_str(),
            "fam"
                | "family"
                | "familia"
                | "superfam"
                | "superfamily"
                | "superfamilia"
                | "subfamilia"
                | "subtribus"
                | "supertribe"
                | "supertribus"
                | "infratribe"
                | "infratribus"
        );
        if new_marker
            && (!epithet.starts_with(char::is_uppercase)
                || epithet.len() < 3
                || caps.get(1).is_some() && !is_family_group(epithet))
        {
            return s;
        }
        // Within a genus a tribe is no tribe: Fries's tribus of Agaricus are unranked
        // subdivisions of the genus (ICN Art. F.4.1, "Agaricus trib. Pholiota Fr."), as are
        // Hampe's of Hypnum. Only a family-group name before or after the marker makes it one.
        if let Some(genus) = caps.get(1) {
            if !is_family_group(genus.as_str()) && !is_family_group(epithet) {
                let rest = &s[caps.get(0).unwrap().end()..];
                match marker.as_str() {
                    "trib" | "tribe" => return format!("{} tr. {rest}", genus.as_str()),
                    "subtrib" | "subtribe" => return format!("{} subtr. {rest}", genus.as_str()),
                    // with no family-group name "tribus" is a species epithet ("Erionota
                    // tribus Evans, 1941")
                    "tribus" => return s,
                    _ => {}
                }
            }
        }
        // a nothotaxon's marker, IPNI's "nothosubtrib. Pachynyctocereinae" (#167)
        let notho = marker.strip_prefix("notho");
        if let Some(r) = supra_rank_marker(notho.unwrap_or(&marker)) {
            ctx.name.rank = r;
            if notho.is_some() {
                ctx.name.add_notho(NamePart::Generic);
            }
            let whole = caps.get(0).unwrap();
            return java_trim(&s[whole.end()..]).to_string();
        }
    }
    s
}

// ---- Step 54: stripLeadingInfragenericMarker ----

/// Java `RankUtils.RANK_MARKER_MAP_INFRAGENERIC` (RankUtils.java:90-106) — MINIMAL subset
/// port covering exactly the 13 distinct words `LEADING_INFRAGEN_MARKER` (below) can
/// capture as its group 1. The full Java map also auto-derives an entry for every
/// non-GENUS `Rank::isGenusGroup()` constant's own marker text
/// (`RankUtils.buildRankMarkerMap`) plus a handful of unrelated explicit aliases
/// (`supraser`, …) that this regex's own alternation can never produce — out of scope
/// here per this port's "add only what these steps need" brief. Case-folded `match`, same
/// style as `supra_rank_marker` above; `word` must already be lower-cased by the caller.
fn infrageneric_marker_rank(word: &str) -> Option<Rank> {
    match word {
        "subg" | "subgen" | "subgenus" => Some(Rank::Subgenus),
        "sect" | "section" => Some(Rank::SectionBotany),
        "subsect" | "subsection" => Some(Rank::SubsectionBotany),
        "supersect" | "suprasect" => Some(Rank::SupersectionBotany),
        "ser" | "series" => Some(Rank::SeriesBotany),
        "subser" | "subseries" => Some(Rank::SubseriesBotany),
        // Mottram's lineae of the cacti ("linea Parodiae Mottram"), until gbif/name-parser#107
        // adds the rank (#143); only opening the name, elsewhere "linea" is an epithet
        "linea" => Some(Rank::InfragenericName),
        _ => None,
    }
}

/// Java `BOT_TO_ZOOL` (StripAndStash.java:1706-1712): botanical-flavoured infrageneric
/// ranks that have a same-NAMED zoological counterpart at a DIFFERENT nominal level
/// (zoological "section"/"series" sit between order and family, not inside a genus — see
/// `Rank.java`'s own placement of `SECTION_ZOOLOGY`/`SERIES_ZOOLOGY` right after
/// suborder, versus `SECTION_BOTANY`/`SERIES_BOTANY` down in the genus-group block).
/// Applied when a leading rank marker is parsed under a caller-supplied ZOOLOGICAL code.
/// Ported as the COMPLETE 6-pair `match`, faithful to the Java literal even though
/// `SuperseriesBotany` (only reachable via a "supraser"/"superser" word — neither is one
/// of `LEADING_INFRAGEN_MARKER`'s 13 alternatives) can never actually be produced by THIS
/// step's own regex — same "port the whole literal, not a call-site-trimmed-down version"
/// precedent as `is_known_infraspecific_marker` (batch 1) and `DIGITS_ONLY` in
/// `stash_trailing_strain_code` (batch 1). The wildcard fallback is exact here, not a
/// faithfulness compromise: Java's own `Map.get()` likewise returns `null` for any `Rank`
/// key it doesn't list (i.e. `Subgenus`, which has no zoological counterpart at all).
fn bot_to_zool(rank: Rank) -> Option<Rank> {
    match rank {
        Rank::SectionBotany => Some(Rank::SectionZoology),
        Rank::SubsectionBotany => Some(Rank::SubsectionZoology),
        Rank::SupersectionBotany => Some(Rank::SupersectionZoology),
        Rank::SeriesBotany => Some(Rank::SeriesZoology),
        Rank::SubseriesBotany => Some(Rank::SubseriesZoology),
        Rank::SuperseriesBotany => Some(Rank::SuperseriesZoology),
        _ => None,
    }
}

/// Java LEADING_INFRAGEN_MARKER (StripAndStash.java:1716-1719):
/// `^(subg|subgen|subgenus|sect|section|subsect|subsection|supersect|suprasect|ser|series|subser|subseries)\.?\s+(?=[\p{Lu}])`,
/// `Pattern.UNICODE_CHARACTER_CLASS | Pattern.CASE_INSENSITIVE` -> keep default Unicode
/// `\s`, add `(?i)`. Trailing LOOKAHEAD (same reasoning as `SUPRA_RANK_PREFIX` above) ->
/// needs `fancy_regex`. No nested/ambiguous quantifiers -> no ReDoS exposure.
static LEADING_INFRAGEN_MARKER: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r"(?i)^(subg|subgen|subgenus|sect|section|subsect|subsection|supersect|suprasect|ser|series|subser|subseries|linea)\.?\s+(?=[\p{Lu}])",
    )
    .unwrap()
});

/// Java `StripAndStash.stripLeadingInfragenericMarker` (StripAndStash.java:1572-1593). A
/// leading infrageneric rank marker with NO genus prefix ("subgen. Trematostoma Sacc.",
/// "sect. Taeda") pins `ctx.name.rank` — remapped to its zoological counterpart via
/// `bot_to_zool` when `ctx.requested_code == ZOOLOGICAL` — and backfills `ctx.name.code`
/// from the (possibly-remapped) rank's own `Rank::code()` ONLY when no code was already
/// set: unlike step 53's unconditional rank overwrite just above, this mirrors Java's own
/// `if (r.getCode() != null && ctx.name.getCode() == null)` guard exactly. All three
/// shapes spot-checked against the Java CLI oracle: "subgen. Trematostoma Sacc." (no
/// caller code) -> `rank=SUBGENUS`, no `code` key at all (Subgenus carries none); "sect.
/// Foo Bar" (no caller code) -> `rank=SECTION_BOTANY`, `code=BOTANICAL` (backfilled from
/// `Rank::code()`); "sect. Taeda" WITH a caller-supplied ZOOLOGICAL code -> `rank=
/// SECTION_ZOOLOGY` (remapped, not SECTION_BOTANY).
fn strip_leading_infrageneric_marker(ctx: &mut ParseContext, s: String) -> String {
    if let Ok(Some(caps)) = LEADING_INFRAGEN_MARKER.captures(&s) {
        let marker = caps.get(1).unwrap().as_str().to_lowercase();
        if let Some(mut r) = infrageneric_marker_rank(&marker) {
            if ctx.requested_code == Some(NomCode::Zoological) {
                if let Some(zool) = bot_to_zool(r) {
                    r = zool;
                }
            }
            ctx.name.rank = r;
            ctx.infrageneric_rank_marker = true;
            if let Some(code) = r.code() {
                if ctx.name.code.is_none() {
                    ctx.name.code = Some(code);
                }
            }
            let whole = caps.get(0).unwrap();
            return java_trim(&s[whole.end()..]).to_string();
        }
    }
    s
}

// ---- Step 55: stashPhraseName ----

/// Java `PHRASE_RANK_MARKERS` (StripAndStash.java:1661-1668): recognised infraspecific
/// markers that introduce a phrase name, mapped to the `Rank` they pin. Complete port —
/// unlike its two siblings above, every key this (small, `Map.of`-literal) map lists is
/// directly reachable, no call-site-unreachable subset to trim. Case-folded `match`;
/// `word` must already be lower-cased by the caller.
fn phrase_rank_marker(word: &str) -> Option<Rank> {
    match word {
        "sp" | "spec" => Some(Rank::Species),
        "subsp" | "ssp" => Some(Rank::Subspecies),
        "var" => Some(Rank::Variety),
        "form" | "f" => Some(Rank::Form),
        _ => None,
    }
}

/// Java GENUS_SUBGENUS_TEST (StripAndStash.java:352-353):
/// `^[\p{Lu}][\p{Ll}]+\s+\([\p{Lu}][\p{Ll}]+\)$`, NO flags (so Java's own `\s` here is
/// ASCII-only, unlike its Unicode-flagged `PHRASE_GENUS_SUBGENUS` sibling right below).
/// Has `\p{Lu}`/`\p{Ll}` -> only the `\s` atom is ASCII-scoped (not the whole pattern).
static GENUS_SUBGENUS_TEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{Lu}][\p{Ll}]+(?-u:\s+)\([\p{Lu}][\p{Ll}]+\)$").unwrap());

/// Java PHRASE_GENUS_SUBGENUS (StripAndStash.java:280-282):
/// `^([\p{Lu}][\p{Ll}]+)\s+\(([\p{Lu}][\p{Ll}]+)\)$`, `Pattern.UNICODE_CHARACTER_CLASS` ->
/// keep default Unicode `\s`, ported verbatim.
static PHRASE_GENUS_SUBGENUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([\p{Lu}][\p{Ll}]+)\s+\(([\p{Lu}][\p{Ll}]+)\)$").unwrap());

// `AUTHOR_START`/`find_author_start` (Java StripAndStash.java:283-285 / 1650-1657) are
// NOT redeclared here: Java's own `findAuthorStart` is already SHARED between an earlier
// step (`stripQuotedCultivar`, StripAndStash.java:1035, batch 2b) and this step
// (StripAndStash.java:1609) — both call the exact same method — so batch 2b's port of
// both already lives earlier in this file and is reused verbatim below.

/// Java PHRASE_NAME (StripAndStash.java:1677-1689), `Pattern.UNICODE_CHARACTER_CLASS` ->
/// keep default Unicode `\s`/`\d` throughout, no ASCII scoping needed anywhere in this
/// pattern.
///
/// **THE LAST remaining Java possessive quantifier in `StripAndStash`** (`[^(]*+`, meant
/// to lock the phrase's leading non-paren run so a greedy `[^(]*` can't backtrack past the
/// first '(' looking for a balanced-parens match that isn't there). Determination: this
/// pattern has NO lookaround and NO backreference anywhere — unlike every other
/// possessive-bearing pattern ported so far (`STRAIN_DESIGNATION`,
/// `PERIOD_SEPARATED_REFERENCE`, …), which all needed `fancy_regex` for an unrelated
/// reason (a backreference or lookaround elsewhere in the same pattern) and so kept their
/// possessive/atomic quantifiers verbatim on that backtracking engine — so this pattern
/// needs only the plain `regex` crate. Per this port's rule (see
/// `strip_comma_prefixed_reference`'s doc comment, batch 2d): possessive quantifiers are
/// DROPPED on patterns that live on the linear `regex` crate, since that engine has no
/// backtracking at all and so cannot exhibit the catastrophic-backtracking failure mode a
/// possessive quantifier guards against — **the possessive is DROPPED here too** (`[^(]*+`
/// ported as plain `[^(]*`). This is not merely "safe because this engine doesn't
/// backtrack": the quantified class itself (`[^(]`, "any char but a literal '('") has
/// exactly ONE possible stopping point for greedy OR possessive alike — right before the
/// first literal '(' remaining in the string, since the class can never itself consume
/// that '(' — so there is no ambiguous partition here for ANY engine, even a backtracking
/// one, to waste time re-trying. Dropping `*+` to `*` is a provably meaning- AND
/// performance-preserving restructuring, stronger than "merely safe on this engine".
/// Built via `concat!` mirroring Java's own `"..." + "..."` layout, one alternative per
/// line, so it stays directly diffable against `StripAndStash.java`.
static PHRASE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^([\p{Lu}][\p{Ll}]+(?:\s+\([\p{Lu}][\p{Ll}]+\))?(?:\s+[\p{Ll}]+)?(?:\s+\([\p{Lu}][^()]*\))?(?:\s+(?:[\p{Lu}][\p{L}.\-]+|&|et|ex))*)",
        r"\s+(sp|spec|subsp|ssp|var|form|f)\.?",
        r"\s+(",
        r#"[\p{Lu}A-Z\d'"][^(]*\(.+\)[^$]*?"#,
        r#"|['"](?:\p{L}'\p{L}|[^'"])+['"]"#,
        r")\s*$",
    ))
    .unwrap()
});

/// A binomial (group 1) and its author (group 2).
static SPECIES_WITH_AUTHOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{Lu}\p{Ll}+(?-u:\s+)(?:\(\p{Lu}\p{Ll}+\)(?-u:\s+))?\p{Ll}[\p{Ll}\-]+)(?-u:\s+)(\(?\p{Lu}.*)$")
        .unwrap()
});

/// Java `StripAndStash.stashPhraseName` (StripAndStash.java:1595-1644). BOLD/specimen-style
/// "phrase names" name an unidentified/undescribed taxon by a genus (optionally a species)
/// plus a rank marker plus a free-text "phrase" distinguishing the specimen/population,
/// e.g. "Prostanthera sp. Somersbey (B.J.Conn 4024)" — the phrase is stashed on
/// `ctx.name.phrase` once a recognised rank marker is found. For a bare-genus SPECIES-level
/// shape the verbatim rank marker is kept ON the phrase ("sp.
/// Somersbey (B.J.Conn 4024)", per the verbatim-phrase rule, so the formatter
/// round-trips it without re-synthesising "sp."); every other shape (a "Genus species"
/// binomial, a non-species marker, a subgenus/author prefix) keeps the bare marker-stripped
/// phrase as the Java oracle did. The working string is rewritten into one of four shapes
/// depending on the Latin prefix, so NameTokens sees a clean indet
/// name. All four shapes spot-checked against the Java CLI oracle:
///   - a trailing author span after the epithet(s) ("Baeckea Benth. sp. Bygalorie (ABC
///     123)" -> working "Baeckea sp. Benth.") -> the marker is spliced BEFORE that author
///     span so the author still trails as the species author for AuthorshipParser;
///     rank is NOT pinned here — oracle confirms the eventual `rank=SPECIES`
///     comes from downstream re-reading the reinserted "sp." marker, not from this step.
///   - a bare genus (no species) with a marker OTHER than "sp."/"spec." ("Grevillea
///     subsp. 'Short Leaf'" -> `rank=SUBSPECIES`, working "Grevillea") -> rank pinned
///     directly, marker dropped entirely.
///   - a "Genus (Subgenus)" prefix ("Acacia (Botrycephalae) sp. Bygalorie (P.G.Wilson
///     2585)" -> `rank=SPECIES`, `infragenericEpithet=Botrycephalae`, working "Acacia")
///     -> rank pinned, the subgenus extracted directly onto
///     `ctx.name.infrageneric_epithet` and dropped from the working string, leaving the
///     bare genus for AuthorshipSplit's own subgenus-defaulting.
///   - anything else, i.e. a bare genus with a "sp."/"spec." marker, or a full "Genus
///     species" prefix ("Prostanthera sp. Somersbey (B.J.Conn 4024)" -> working
///     "Prostanthera sp.", rank left untouched by this step) -> the marker is appended
///     back verbatim ("Genus[ species] marker.").
fn stash_phrase_name(ctx: &mut ParseContext, s: String) -> String {
    let Some(caps) = PHRASE_NAME.captures(&s) else {
        return s;
    };
    let prefix = collapse_whitespace(caps.get(1).unwrap().as_str());
    let marker = caps.get(2).unwrap().as_str();
    let phrase = collapse_whitespace(caps.get(3).unwrap().as_str());
    let Some(rank) = phrase_rank_marker(&marker.to_lowercase()) else {
        return s;
    };

    // Java re-trims `prefix` via `.trim()` at each of the three call sites below
    // (`.contains(" ")`, `GENUS_SUBGENUS_TEST`, `PHRASE_GENUS_SUBGENUS`) even though
    // `prefix` was already fully collapsed-and-trimmed by `collapse_whitespace` above — a
    // defensive no-op given that, so it is not repeated at each site here.
    // The author of a species before an infraspecific phrase is the species': "Acacia mutabilis R.Br.
    // subsp. Young River (G.F.Craig 2052)". Put after the marker, as below, "R." was read as the
    // letter of the subspecies.
    if rank != Rank::Species {
        if let Some(caps) = SPECIES_WITH_AUTHOR.captures(&prefix) {
            ctx.pending_specific_author = Some(caps[2].to_string());
            ctx.name.rank = rank;
            ctx.name.type_ = NameType::Informal;
            ctx.name.phrase = Some(phrase);
            return caps[1].to_string();
        }
    }
    let author_start = find_author_start(&prefix);
    let prefix_is_genus_only = !prefix.contains(' ');

    // Verbatim-phrase rule: a bare-genus species-level provisional
    // ("Prostanthera sp. Somersbey (B.J.Conn 4024)") is an informal name, and its phrase
    // must carry the verbatim rank marker just like NameTokens' indet capture — so the
    // formatter renders it back ("Genus sp. <phrase>") without re-synthesising a marker.
    // Gated to the genus-only SPECIES shape: a "Genus species" prefix is a Parsed binomial
    // (out of scope — keeps the bare voucher phrase), and a non-species marker (subsp./var./
    // f.) is NOT recognised by the formatter's species-only phrase guard, so keeping it in the
    // phrase would double it; those keep the marker-stripped phrase and the synthesised rank.
    ctx.name.phrase = Some(if prefix_is_genus_only && rank == Rank::Species {
        format!("{marker}. {phrase}")
    } else {
        phrase
    });
    let prefix_is_genus_plus_subgenus = GENUS_SUBGENUS_TEST.is_match(&prefix);

    if let Some(author_start) = author_start {
        // Splice the marker BEFORE the author span so it trails as the species author for
        // AuthorshipParser to pick up; rank is intentionally left
        // untouched here — the reinserted "marker." drives the rank downstream instead.
        format!(
            "{} {marker}. {}",
            java_trim(&prefix[..author_start]),
            java_trim(&prefix[author_start..]),
        )
    } else if prefix_is_genus_only && rank != Rank::Species {
        ctx.name.rank = rank;
        prefix
    } else if prefix_is_genus_plus_subgenus {
        ctx.name.rank = rank;
        match PHRASE_GENUS_SUBGENUS.captures(&prefix) {
            Some(gm) => {
                ctx.name.infrageneric_epithet = Some(gm.get(2).unwrap().as_str().to_string());
                gm.get(1).unwrap().as_str().to_string()
            }
            None => prefix,
        }
    } else {
        format!("{prefix} {marker}.")
    }
}

// ===================================================================================
// stripAuthorshipMarkers (Phase 1 Slice 4 Task 4): the auxiliary-authorship-path
// reimplementation. Strips a SUBSET of the annotations `run()` above strips from the
// embedded scientific name — reusing several of the SAME pattern constants — from a
// separately-supplied authorship string (the `authorship` parameter of
// `nameparser::parse`/`Pipeline::run`), applying their flags/notes directly onto a
// `ParsedName`. Called only from `pipeline::mod`'s aux-authorship path, on the
// caller-supplied authorship string, before it is tokenised and handed to
// `AuthorshipParser::parse`.
//
// Unlike `run()` above, this path has no `ParseContext` (no working string of its own to
// thread `pending_unparsed`/`pending_year` state through) — its only output is the
// cleaned string, plus side effects applied directly onto `name`. It is therefore NOT
// part of the `run()` dispatcher above and has its own, shorter, ordered list of steps
// (Java `StripAndStash.stripAuthorshipMarkers`, StripAndStash.java:409-525): standalone
// manuscript marker (early return) -> sic-with-comment / sic / corrig -> question-mark
// repair -> win-1252 repair -> hort./hortus ex-placeholder normalisation (CV_EX and the
// bare "ht." marker are DELIBERATELY omitted — Java's aux version calls only HORT_EX/
// HORTUS_EX, not the full 4-step `normaliseHortExPlaceholder` chain) -> leading
// homonym-citation parens (early return) -> parenthesised taxonomic note -> bracketed
// nom-note -> bare nom-note -> taxonomic-note tail.
// ===================================================================================

/// Java STANDALONE_MS (StripAndStash.java:39-40): `(?i)^(?:ined|ms|msc|unpublished)\.?$`,
/// no `UNICODE_CHARACTER_CLASS`. Already fully anchored (`^…$`) so Java's `.matches()`
/// call is identical to `.find()`/`is_match` here. No `\s`/`\d`/`\w`/`\b`/`\p{...}` atoms
/// at all -> nothing to scope, ported verbatim. Only used by `strip_authorship_markers`
/// (a manuscript marker supplied as the WHOLE separate authorship, e.g. authorship="ined."
/// — a marker glued onto an embedded author, "Monterosato ms.", is a different case,
/// handled by `strip_manuscript_marker`/`MANUSCRIPT_MARKER` in the main `run()` dispatch).
static STANDALONE_MS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)^(?:{MS_MARKERS})$")).unwrap());

/// Java LEADING_HOMONYM_PAREN (StripAndStash.java:113-114): `^\(\s*(?:non|nec|not)\b`,
/// `Pattern.CASE_INSENSITIVE`. Has `\s`/`\b`, no `\p{...}`, no unescaped wildcard -> whole
/// pattern ASCII-scoped (leading `^` left outside the wrap, per convention — same as
/// `CANDIDATUS_PREFIX`). No lookaround/backreference -> plain `regex` crate.
static LEADING_HOMONYM_PAREN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\((?-u:\s*)(?:non|nec|not)\b").unwrap());

/// Java PAREN_NOTE (StripAndStash.java:108-109):
/// `\(\s*((?:auctt?|sensu|sec)\b[^)]*)\)\s*`, `Pattern.CASE_INSENSITIVE`, plus "auctorum" (see
/// [`TAX_NOTE`]). `[^)]` is a
/// NEGATED custom class -> stays OUTSIDE any `(?-u:…)` (`BRACKETED_TAX_NOTE`/
/// `SIC_WITH_COMMENT` precedent) -> atom-only `\s`/`\b` scoping. UNANCHORED (no leading/
/// trailing `^`/`$`) — unlike its `BRACKETED_TAX_NOTE`/`PAREN_TAX_NOTE` siblings in the
/// main `run()` dispatch, this note can sit ANYWHERE in the aux authorship string (e.g.
/// "(auct.) Rolfe" — a leading note with a trailing real author), not just at the end. No
/// lookaround/backreference -> plain `regex` crate.
static PAREN_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\((?-u:\s*)((?:auctt?|auctorum|sensu|sec|vide|synonym)\b[^)]*|(?-i:s\.(?-u:\s*)(?:str|s|l|lat|ampl)\.?))(?-u:\s*)\)(?-u:\s*)",
    )
    .unwrap()
});

/// One of [`run`]'s steps applied to a separately supplied authorship: on a copy padded with a
/// leading space, since several patterns expect whitespace before the annotation they strip (on
/// the name string the name itself precedes it).
fn on_authorship(
    ctx: &mut ParseContext,
    s: String,
    step: fn(&mut ParseContext, String) -> String,
) -> String {
    java_trim(&step(ctx, format!(" {s}"))).to_string()
}

/// [`run`]'s steps that apply to a separately supplied authorship as much as to an authorship on
/// the name string, and that come before [`strip_authorship_markers`]'s: a bracket left open after
/// the year, coded diacritics (`Mu:2ller`), uncertain authors (`?`,
/// `or`, `/`), imprint years, hyphens and homoglyphs, angle-bracketed placeholders, HTML, `hort.`,
/// the extinct dagger and a bracketed synonym (`[= Grislea L. 1753]`). In `run`'s order.
pub(crate) fn strip_authorship_leading_steps(ctx: &mut ParseContext, s: String) -> String {
    let steps: [fn(&mut ParseContext, String) -> String; 29] = [
        repair_citation_shapes,
        strip_leading_rank_label,
        close_bracket_after_year,
        repair_colon_diacritics,
        flag_uncertain_authorship,
        strip_imprint_years,
        settle_ex_citation,
        normalise_hyphens,
        replace_homoglyphs,
        strip_angle_bracket_authorship,
        strip_html,
        normalise_hort_ex_placeholder,
        stash_authorship_trailing_qualifier,
        stash_authorship_bracketed_rank_note,
        split_glued_year_of_authorship,
        pipe_to_ampersand,
        split_glued_particle,
        split_glued_note,
        normalise_manuscript_word,
        move_leading_manuscript_marker,
        unbracket_manuscript_marker,
        strip_sine_note,
        strip_extinct_dagger,
        stash_synonym_bracket,
        split_note_from_basionym_bracket,
        split_second_citation,
        stash_trailing_bracket_author_of_authorship,
        unquote_note,
        unbracket_in_citation,
    ];
    steps
        .into_iter()
        .fold(s, |s, step| on_authorship(ctx, s, step))
}

/// [`run`]'s steps for a separately supplied authorship that come after
/// [`strip_authorship_markers`]'s and before the in-citation split: `pro parte`, `pro sp.`, the
/// Approved Lists, `mihi`, colon concept references, `s.lat.`/`s.s.`, aggregate suffixes, the page
/// and `in press`. In `run`'s order.
pub(crate) fn strip_authorship_trailing_steps(ctx: &mut ParseContext, s: String) -> String {
    let steps: [fn(&mut ParseContext, String) -> String; 11] = [
        strip_pro_parte,
        strip_pro_sp_annotation,
        strip_approved_lists,
        strip_mihi,
        strip_colon_concept_reference,
        strip_species_status_note,
        strip_sensu_lato_remainder,
        strip_sensu_stricto_ss,
        strip_aggregate_suffix,
        strip_published_page,
        strip_in_press,
    ];
    steps
        .into_iter()
        .fold(s, |s, step| on_authorship(ctx, s, step))
}

/// [`run`]'s publication-reference steps for a separately supplied authorship, after the
/// in-citation split: IPNI-style, period-separated and comma-prefixed references, the text after
/// the year and a lower-case bracket after the authors.
pub(crate) fn strip_authorship_reference_steps(ctx: &mut ParseContext, s: String) -> String {
    let steps: [fn(&mut ParseContext, String) -> String; 5] = [
        strip_ipni_citation,
        strip_period_separated_reference,
        strip_comma_prefixed_reference,
        stash_text_after_year,
        stash_trailing_lowercase_bracket_of_authorship,
    ];
    steps
        .into_iter()
        .fold(s, |s, step| on_authorship(ctx, s, step))
}

/// Java `StripAndStash.stripAuthorshipMarkers(String authorship, ParsedName name)`
/// (StripAndStash.java:409-525). See the section doc comment above for the step order.
/// Strips inline annotations from an externally-supplied authorship string and applies
/// any flags they imply directly onto `name`. Returns the cleaned authorship, ready for
/// `Tokenizer::tokenize` (`crate::token::tokenize`).
pub(crate) fn strip_authorship_markers(authorship: &str, name: &mut ParsedName) -> String {
    let mut s = java_trim(authorship).to_string();
    if s.is_empty() {
        return s;
    }
    // A standalone manuscript marker as the WHOLE authorship is a manuscript flag and note, not
    // an author — as the same marker after a name: "Eucnidoideae ined.".
    if STANDALONE_MS.is_match(&s) {
        return strip_trailing_manuscript_marker(&format!(" {s}"), name);
    }
    if let Some(caps) = SIC_WITH_COMMENT.captures(&s) {
        name.original_spelling = Some(true);
        name.add_taxonomic_note(&collapse_whitespace(caps.get(1).unwrap().as_str()));
        let m = caps.get(0).unwrap();
        s = format!("{}{}", &s[..m.start()], &s[m.end()..]);
    }
    if let Some(caps) = SIC.captures(&s) {
        name.original_spelling = Some(true);
        s = remove_sic(&s, &caps);
    }
    {
        let padded = format!(" {s}");
        if let Ok(Some(_)) = CORRIG.find(&padded) {
            name.original_spelling = Some(false);
            let stripped = fancy_replace_all(&CORRIG, &padded, |_| String::new());
            s = collapse_whitespace(&stripped);
        }
    }
    // "?" inside a word — transcription artefact for a missing letter ("Istv?nffi"). Strip
    // the ? and glue the surrounding word parts; Pipeline flags it (`lost_letter_words`).
    s = remove_replacement_characters(repair_lost_apostrophe(Some(name), s));
    if s.contains('?') {
        s = remove_qmarks_between_letters(s);
    }
    s = repair_win1252_artefacts_name(name, s);
    // the "agamosp. nov." of a new species. Padded: the marker needs whitespace before it
    if s.contains("agamo") || s.contains("microsp") {
        s = java_trim(&strip_apomict_prefix(name, format!(" {s}"))).to_string();
    }
    // "Hort."/"hortus(a)" horticultural placeholder, lower-cased to the canonical "hort.".
    // Deliberately omits `CV_EX`/`HT_MARKER` (see the section doc comment).
    s = fancy_replace_all(&HORT_EX, &s, |_| "hort.".to_string());
    s = fancy_replace_all(&HORTUS_EX, &s, |_| "hort.".to_string());
    // "Anon"/"anon" -> "anon." and a glued "etal" -> "et al.", as on the name string (step 37).
    // Padded: their patterns need whitespace before the word, and here it often starts the
    // string ("Anon. 1837").
    s = java_trim(&normalise_glued_et_al_str(&normalise_anon_str(&format!(
        " {s}"
    ))))
    .to_string();

    // The notes this authorship carries are collected in source order and added once, at the
    // end, so the whole of it can be checked against the note the name string already gave:
    // sources often repeat the note in both columns, not always identically
    // ("Hemicycla gaudryi auctt. (non d'Orbigny, 1839)" + "auctt. (non d'Orbigny, 1839)").
    let mut notes: Vec<String> = Vec::new();
    let mut tail_notes: Vec<String> = Vec::new();

    // Trailing bracketed notes, peeled off right to left: "[non Vierh.]", "[auct. misspelling]"
    // (the name string's step 39) and "(non Salisb.)" (step 40). Without this the tokenizer
    // dropped the brackets and "non Vierh." was read as an author. Any author in front is kept
    // ("Focke [non Salisb.]"). A lone bracketed keyword is first unwrapped ("[sensu] Schmidt,
    // 1878").
    s = unwrap_keyword_only_bracket(&s);
    s = move_homonym_note_behind_year(&s);
    s = peel_bracketed_tax_notes(s, &mut tail_notes);

    // A leading parenthesised homonym citation "(non/nec/not ...)" followed by more text makes
    // the whole authorship a misapplied/taxonomic note rather than a basionym — capture it
    // verbatim, no author left.
    if LEADING_HOMONYM_PAREN.is_match(&s) {
        notes.push(collapse_whitespace(&s));
        s.clear();
    }

    // Parenthesised taxonomic note "(auct.)"/"(sensu ...)"/"(sec ...)" — the parens mark a
    // note, not a basionym. Capture the inner text as the taxonomic note, drop the parens,
    // and keep any real author beside them: "(auct.) Rolfe" -> author Rolfe + note "auct.";
    // "(sensu X, 1878) Y, 1992" -> author "Y, 1992" + note "sensu X, 1878".
    if let Some(caps) = PAREN_NOTE.captures(&s) {
        let inner = java_trim(caps.get(1).unwrap().as_str());
        let norm = WHITESPACE.replace_all(inner, " ").into_owned();
        notes.push(normalise_leading_auct(&norm));
        let whole = caps.get(0).unwrap();
        let (start, end) = (whole.start(), whole.end());
        s = java_trim(&format!("{}{}", &s[..start], &s[end..])).to_string();
    }

    // A quoted attributed author leading it, as on the name string.
    if let Some(caps) = AUTHORSHIP_QUOTED_ATTRIBUTED.captures(&s) {
        s = format!("{} MS, {}", &caps[1], &caps[2]);
    }

    // A bracketed quoted spelling after the author, as on the name string.
    if let Ok(Some(caps)) = AUTHORSHIP_QUOTED_SPELLING.captures(&s) {
        name.add_nomenclatural_note(caps.get(2).unwrap().as_str());
        s = java_trim(caps.get(1).unwrap().as_str()).to_string();
    }

    // Bracketed nom-notes "(nom. nud.)"/"[nom. cons.]" in the auxiliary authorship —
    // extract into nomenclaturalNote and drop from the string before tokenisation.
    s = java_trim(&unbracket_nova_note(s)).to_string();
    if let Some((before, notes)) = split_status_notes(&s) {
        name.add_nomenclatural_note(&normalise_nom_note(notes));
        s = before.to_string();
    }
    if let Some(caps) = find_bracketed_nom_note(&s) {
        let raw = java_trim(caps.get(1).unwrap().as_str()).to_string();
        if MANUSCRIPT_KEYWORD.is_match(&raw) {
            name.manuscript = true;
        }
        let norm = normalise_nom_note(&raw);
        name.add_nomenclatural_note(&norm);
        let match_start = caps.get(0).unwrap().start();
        s = java_trim(&s[..match_start]).to_string();
    }

    // Bare nomenclatural notes ("nom. illeg.", "comb. nov.", "sp. nov.", …) in the
    // auxiliary authorship — same extraction as `run()`'s `strip_nom_note`, so a
    // separately-supplied authorship behaves like the equivalent tail on a full name.
    // Matched against a space-padded copy so a note anchored at the very START of the
    // string ("nom. illeg.") is caught too — NOM_NOTE requires a leading whitespace.
    let padded_nom = format!(" {s}");
    if let Ok(Some(caps)) = NOM_NOTE.captures(&padded_nom) {
        let raw = java_trim(caps.get(1).unwrap().as_str()).to_string();
        let whole = caps.get(0).unwrap();
        let before = java_trim(&padded_nom[..whole.start()]).to_string();
        let after = java_trim(&padded_nom[whole.end()..]);
        // a comma and a capital after the note start the authors only when the note leads, see
        // `strip_nom_note`
        let authors_after_comma = after
            .strip_prefix(',')
            .map(java_trim)
            .filter(|t| t.starts_with(char::is_uppercase));
        if !raw.is_empty() && is_author_of_note(&before, after) {
            name.add_nomenclatural_note(&format!("{} {after}", normalise_nom_note(&raw)));
            s = before.trim_end_matches(',').to_string();
        } else if !raw.is_empty()
            && (authors_after_comma.is_none() || before.is_empty())
            && !cites_authors_again(&before, after)
        {
            let norm = normalise_nom_note(&raw);
            name.add_nomenclatural_note(&norm);
            let after = authors_after_comma.unwrap_or(after).to_string();
            s = if after.is_empty() {
                before
            } else {
                format!("{before} {after}")
            };
            s = java_trim(&s).to_string();
            while s.ends_with(',') {
                s.pop();
                s = java_trim(&s).to_string();
            }
            if MANUSCRIPT_KEYWORD.is_match(&raw) {
                name.manuscript = true;
            }
        }
    }

    s = strip_not_validly_published_note(&s, name);
    // a bracketed note stood before the nomenclatural one: "Mill. [non L.] nom. nud."
    s = peel_bracketed_tax_notes(s, &mut tail_notes);

    // Strip taxonomic-note tails (sensu, emend., auct., etc.) from the auxiliary
    // authorship string — same patterns `run()`'s `strip_tax_note` applies to the main
    // working string. Matched against a space-padded copy (same reasoning as NOM_NOTE
    // above).
    // Another note may stand in front of the one cut off: "s.l., incl. bubalinus".
    if let Some((authorship, note)) = super::preflight::cut_incertae_sedis(&s) {
        tail_notes.push(note);
        s = authorship.to_string();
    }
    let mut found = Vec::new();
    loop {
        let padded_tax = format!(" {}", lift_bracketed_notes(&s));
        let Some((_, group1_start)) = find_tax_note(&padded_tax, true) else {
            break;
        };
        let raw =
            java_trim(java_trim(&padded_tax[group1_start..]).trim_end_matches(',')).to_string();
        if raw.is_empty() {
            break;
        }
        let with_dots = INITIAL_DOT_SPACE.replace_all(&raw, "$1.$2");
        found.push(normalise_leading_auct(&with_dots));
        // Cut `s` right before group(1)'s content. Group(1) is a suffix of
        // `padded_tax` (TAX_NOTE's trailing `)$` anchors it to end-of-padded-string),
        // and `padded_tax` is `s` with exactly one ASCII-space byte prepended, so
        // slicing `padded_tax[..group1_start]` (which still carries that one leading
        // pad byte) and `java_trim`-ing it away yields exactly the same content as
        // Java's `s.substring(0, s.length() - m.group(1).length()).trim()` — without
        // needing any UTF-16-vs-UTF-8 length arithmetic or a same-string byte-offset
        // subtraction that could underflow.
        s = java_trim(&padded_tax[..group1_start]).to_string();
        while s.ends_with(',') {
            s.pop();
            s = java_trim(&s).to_string();
        }
    }
    notes.extend(found.into_iter().rev());
    notes.extend(tail_notes.into_iter().rev());
    // Within the authorship only an exact repeat is dropped ("(auct.) auct."): "sensu Pers. [non
    // sensu Pers.]" holds two different statements.
    notes.dedup();
    if let Some(note) = notes.into_iter().reduce(|a, b| format!("{a} {b}")) {
        name.taxonomic_note = Some(match name.taxonomic_note.take() {
            Some(existing) => merge_notes(existing, note),
            None => note,
        });
    }
    java_trim(&s).to_string()
}

/// Cuts the bracketed taxonomic notes off the end of an authorship and adds them to `notes`, the
/// last one first.
fn peel_bracketed_tax_notes(mut s: String, notes: &mut Vec<String>) -> String {
    while let Some(caps) = BRACKETED_TAX_NOTE
        .captures(&s)
        .or_else(|| PAREN_TAX_NOTE.captures(&s))
    {
        let collapsed = WHITESPACE.replace_all(java_trim(caps.get(1).unwrap().as_str()), " ");
        notes.push(normalise_leading_auct(&collapsed));
        s = java_trim(&s[..caps.get(0).unwrap().start()]).to_string();
        while s.ends_with(',') {
            s.pop();
            s = java_trim(&s).to_string();
        }
    }
    s
}

/// Lower-case "auctorum" and "not" are real epithets too (`Lobotes auctorum Günther, 1859`,
/// `Harnischia viridula subsp. auctorum`, Erwin's `Agra not Erwin, 2002`): right after the genus
/// (and any infrageneric) or after a rank marker they stay one — unless a genus-or-above rank hint
/// says the name is a monomial (`Colobodus auctorum`). After a species epithet or an author they
/// are the note (`Cucullia ledereri auctorum`, `Apseudes minutus Brown, 1956 not Claus, 1888`).
fn note_keyword_is_epithet(prefix: &str, rank: Option<Rank>) -> bool {
    let words: Vec<&str> = prefix
        .split_whitespace()
        .filter(|w| !w.starts_with('('))
        .collect();
    match words.as_slice() {
        [_genus] => !rank.is_some_and(|r| r.higher_than(Rank::SpeciesAggregate)),
        [.., last] => rank_of_marker(last.trim_end_matches('.')).is_some(),
        [] => false,
    }
}

/// Joins two taxonomic notes, unless one already holds the other word for word: the name's
/// "sensu Blackburn, 1900 not Spinola, 1844" already says the authorship's "sensu Blackburn", and
/// the authorship's "auct. non Vahl" says more than the name's "auct.". Java appended any note that
/// was not identical.
fn merge_notes(existing: String, note: String) -> String {
    if contains_words(&existing, &note) {
        existing
    } else if contains_words(&note, &existing) {
        note
    } else {
        format!("{existing} {note}")
    }
}

/// Does `haystack` contain `needle` as whole words — starting at a word start and ending before a
/// space, comma or semicolon (so "non L." is not found in "non L.f.")?
fn contains_words(haystack: &str, needle: &str) -> bool {
    haystack.match_indices(needle).any(|(i, _)| {
        let after = &haystack[i + needle.len()..];
        (i == 0 || haystack[..i].ends_with(' '))
            && (after.is_empty() || after.starts_with([' ', ',', ';']))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NameType;

    fn ctx(s: &str) -> ParseContext {
        ParseContext::new(s.to_string(), None, None, None)
    }

    /// Phase 1 Slice 2 Task 2 locked the dispatcher order down with every one of the 55
    /// steps a pure passthrough. Batches 1, 2b, 2c, 2d and 2e (steps 1-55, ALL of them as
    /// of this batch) now carry a faithful port, but a clean, unremarkable binomial should
    /// still round-trip untouched: none of steps 1-19's guard conditions (a trailing/glued
    /// "?", a quoted leading monomial, a "Missing "/lowercase-epithet prefix, Greek/star
    /// markers, a letter-subdivision marker, "str"/"strain", imprint-year brackets, "null"
    /// between epithets, Unicode hyphen/Win-1252/double-underscore artefacts, a trailing
    /// OTU code, serovar/serotype, an angle bracket, or HTML), steps 20-30's (a
    /// "Candidatus"/"Ca." prefix, a horticultural "ex" placeholder, a cultivar
    /// Group/grex/quoted epithet, an extinction dagger, a "t.infr." marker, a bracketed
    /// genus, "sic"/"corrig.", a synonymy bracket, or a nom/comb/orth/nomen/sp.nov./
    /// pro-syn. keyword), steps 31-44's (an authorship placeholder, a trailing " species",
    /// "pro parte"/"p.p.", a "(pro sp.)" annotation, "(Approved Lists YYYY)", "mihi",
    /// "Anon"/"anon", or any of the six taxonomic-note/aggregate-suffix keywords), steps
    /// 45-52's (a trailing page reference, "in press", a parenthesised or trailing
    /// "in"/"apud" citation, an IPNI/period-/comma-separated reference, or a manuscript
    /// marker), nor steps 53-55's (a suprarank/leading-infrageneric-rank prefix, or a
    /// phrase-name shape) fire on "Abies alba Mill.". This still locks the same invariant
    /// Task 2 established — a batch landing later can't silently leave a step half-wired —
    /// just now over the complete, fully-ported 55-step dispatcher rather than 55 no-ops.
    #[test]
    fn run_leaves_a_clean_binomial_untouched() {
        let mut c = ParseContext::new("Abies alba Mill.".to_string(), None, None, None);
        let before_working = c.working.clone();
        let before_name = c.name.clone();
        run(&mut c);
        assert_eq!(c.working, before_working);
        assert_eq!(c.name, before_name);
    }

    // ---- Doubled brackets ----

    #[test]
    fn doubled_brackets_are_collapsed() {
        let c = |s: &str| collapse_double_brackets(s.to_string());
        assert_eq!(
            c("Atheta ((Datomicra)) particula"),
            "Atheta (Datomicra) particula"
        );
        assert_eq!(c("Aus bus (((L.))) Mill."), "Aus bus (L.) Mill.");
        assert_eq!(c("Aus bus ( (Hudson, 1895) )"), "Aus bus (Hudson, 1895)");
        assert_eq!(c("Aus bus [[L.]] Mill."), "Aus bus [L.] Mill.");
        assert_eq!(c("Glenea ((G.) mitonoana"), "Glenea (G.) mitonoana");
        assert_eq!(
            c("(Leysser) ) Palisot de Beauvois"),
            "(Leysser) Palisot de Beauvois"
        );
        assert_eq!(c("Aus bus (L.)) Mill."), "Aus bus (L.) Mill.");
        assert_eq!(
            c("Aus bus Smith, 1900 [nomen nudum]]"),
            "Aus bus Smith, 1900 [nomen nudum]"
        );
    }

    #[test]
    fn nested_brackets_enclosing_more_are_kept() {
        for s in [
            "Abies alba Mill.",
            "Calycella citrina ((Hedw.) Fr.) Boud.",
            "Acanthisitta chloris ( (Sparrman), 1787) chloris",
            "Ageniella serrula ((Fox), 1897)",
            "((Citrus unshiu x Citrus sinensis) x Citrus reticulata) x Citrus reticulata",
            "Influenza A virus (A/Finland/657/2009(H1N1))",
            "Aus ([Bus]) cus",
        ] {
            assert_eq!(collapse_double_brackets(s.to_string()), s);
        }
    }

    // ---- Step 1: flagUncertainAuthorship ----

    #[test]
    fn trailing_qmark_is_stripped_and_flags_doubtful() {
        let mut c = ctx("x");
        let out = flag_uncertain_authorship(&mut c, "Aus bus Smith ?".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert!(c.name.doubtful);
        assert!(c
            .name
            .warnings
            .contains(&warnings::QUESTION_MARKS_REMOVED.to_string()));
    }

    #[test]
    fn qmark_glued_to_author_word_flags_uncertain_without_stripping() {
        // Spot-checked against the Java CLI oracle: "Aus bus Sess?" keeps the literal
        // "Sess?" through StripAndStash — the "?" is dropped later by the tokenizer,
        // not here.
        let mut c = ctx("x");
        let out = flag_uncertain_authorship(&mut c, "Aus bus Sess?".to_string());
        assert_eq!(out, "Aus bus Sess?");
        assert!(c.name.doubtful);
        assert!(c
            .name
            .warnings
            .contains(&warnings::UNCERTAIN_AUTHORSHIP.to_string()));
    }

    #[test]
    fn or_joined_alternative_authors_flag_uncertain_without_stripping() {
        let mut c = ctx("x");
        let out = flag_uncertain_authorship(&mut c, "Aus bus Jarocki or Schinz, 1900".to_string());
        assert_eq!(out, "Aus bus Jarocki or Schinz, 1900");
        assert!(c.name.doubtful);
        assert!(c
            .name
            .warnings
            .contains(&warnings::UNCERTAIN_AUTHORSHIP.to_string()));
    }

    #[test]
    fn slash_joined_alternative_authors_flag_uncertain_without_stripping() {
        let mut c = ctx("x");
        let out = flag_uncertain_authorship(&mut c, "Aus bus Smith/Jones, 1900".to_string());
        assert_eq!(out, "Aus bus Smith/Jones, 1900");
        assert!(c.name.doubtful);
        for s in ["Aus bus Smith/de Vries", "Aus bus de Vries/Smith"] {
            let mut c = ctx("x");
            flag_uncertain_authorship(&mut c, s.to_string());
            assert!(c.name.doubtful, "{s}");
        }
    }

    #[test]
    fn a_slash_between_lower_case_words_is_no_uncertain_author() {
        for s in [
            "Acalitus sp. brevitarsus/phyllereus",
            "Festuca rubra/arenaria",
            "Barbus sp. (big mouth/big eye)",
        ] {
            let mut c = ctx("x");
            flag_uncertain_authorship(&mut c, s.to_string());
            assert!(!c.name.doubtful, "{s}");
            assert!(c.name.warnings.is_empty(), "{s}");
        }
    }

    #[test]
    fn qmark_after_an_abbreviated_author_flags_uncertain() {
        for s in [
            "Mikania attenuata DC.?",
            "Bidens rosaefolius H.B.K.?",
            " d'Orb.?",
        ] {
            let mut c = ctx("x");
            assert_eq!(flag_uncertain_authorship(&mut c, s.to_string()), s);
            assert!(c.name.doubtful, "{s}");
            assert!(c
                .name
                .warnings
                .contains(&warnings::UNCERTAIN_AUTHORSHIP.to_string()));
        }
    }

    #[test]
    fn qmark_after_an_epithet_or_the_genus_is_no_uncertain_author() {
        for s in [
            "Abies alba?",
            "Abies?",
            "Abies alba var. nana?",
            "Abies? alba",
        ] {
            let mut c = ctx("x");
            assert_eq!(flag_uncertain_authorship(&mut c, s.to_string()), s);
            assert!(!c.name.doubtful, "{s}");
            assert!(c.name.warnings.is_empty(), "{s}");
        }
    }

    #[test]
    fn clean_name_is_not_flagged() {
        let mut c = ctx("x");
        let out = flag_uncertain_authorship(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.doubtful);
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 2: extractGenericAuthor ----

    #[test]
    fn infrageneric_author_before_marker_is_extracted() {
        let mut c = ctx("x");
        let out =
            extract_generic_author(&mut c, "Cordia (Adans.) Kuntze sect. Salimori".to_string());
        assert_eq!(out, "Cordia sect. Salimori");
        assert_eq!(
            c.pending_generic_author,
            Some("(Adans.) Kuntze".to_string())
        );
    }

    #[test]
    fn no_infrageneric_marker_leaves_string_untouched() {
        let mut c = ctx("x");
        let out = extract_generic_author(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.pending_generic_author, None);
    }

    // ---- Step 3: stripQuotedMonomial ----

    #[test]
    fn single_quoted_leading_monomial_is_unquoted_and_flagged_doubtful() {
        let mut c = ctx("x");
        let out = strip_quoted_monomial(&mut c, "'Prosthète' Hesse, 1861".to_string());
        assert_eq!(out, "Prosthète Hesse, 1861");
        assert!(c.name.doubtful);
    }

    #[test]
    fn double_quoted_monomial_with_no_trailing_text() {
        let mut c = ctx("x");
        let out = strip_quoted_monomial(&mut c, "\"Foo\"".to_string());
        assert_eq!(out, "Foo");
        assert!(c.name.doubtful);
    }

    #[test]
    fn unquoted_name_is_untouched() {
        let mut c = ctx("x");
        let out = strip_quoted_monomial(&mut c, "Abies alba".to_string());
        assert_eq!(out, "Abies alba");
        assert!(!c.name.doubtful);
    }

    // ---- Step 4: applyMissingGenusPlaceholder ----

    #[test]
    fn inferred_missing_genus_gets_placeholder_type_and_warning() {
        let mut c = ctx("x");
        let out =
            apply_missing_genus_placeholder(&mut c, "denheyeri Eghbalian, Path, 2017".to_string());
        assert_eq!(out, "? denheyeri Eghbalian, Path, 2017");
        assert_eq!(c.name.type_, NameType::Placeholder);
        assert!(c
            .name
            .warnings
            .contains(&warnings::MISSING_GENUS.to_string()));
    }

    #[test]
    fn explicit_missing_prefix_gets_placeholder_type_but_no_warning() {
        let mut c = ctx("x");
        let out = apply_missing_genus_placeholder(
            &mut c,
            "Missing penchinati Bourguignat, 1870".to_string(),
        );
        assert_eq!(out, "? penchinati Bourguignat, 1870");
        assert_eq!(c.name.type_, NameType::Placeholder);
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn quoted_question_prefix_gets_placeholder_type_but_no_warning() {
        let mut c = ctx("x");
        let out = apply_missing_genus_placeholder(&mut c, "\"? gryphoidis".to_string());
        assert_eq!(out, "? gryphoidis");
        assert_eq!(c.name.type_, NameType::Placeholder);
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn particle_led_epithet_shape_is_not_treated_as_missing_genus() {
        // "van" is a surname particle (AuthorParticles) — a particle-led input is an
        // author name, not an epithet whose genus went missing, even though it matches
        // MISSING_GENUS_EPITHET's shape (lowercase word + capitalised word).
        let mut c = ctx("x");
        let out = apply_missing_genus_placeholder(&mut c, "van Berg".to_string());
        assert_eq!(out, "van Berg");
        assert_eq!(c.name.type_, NameType::Scientific);
    }

    #[test]
    fn note_keyword_led_epithet_shape_is_not_treated_as_missing_genus() {
        let mut c = ctx("x");
        let out = apply_missing_genus_placeholder(&mut c, "sensu Author".to_string());
        assert_eq!(out, "sensu Author");
        assert_eq!(c.name.type_, NameType::Scientific);
    }

    #[test]
    fn clean_capitalised_name_is_untouched() {
        let mut c = ctx("x");
        let out = apply_missing_genus_placeholder(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.type_, NameType::Scientific);
    }

    // ---- Step 5: stripInfraRankLetters ----

    #[test]
    fn greek_letter_marker_between_epithets_is_collapsed_to_a_space() {
        let mut c = ctx("x");
        let out = strip_infra_rank_letters(&mut c, "Foo bar \u{03B1} baz".to_string());
        assert_eq!(out, "Foo bar baz");
    }

    #[test]
    fn apl_alpha_lookalike_marker_is_also_collapsed() {
        let mut c = ctx("x");
        let out = strip_infra_rank_letters(&mut c, "Foo bar \u{237A} baz".to_string());
        assert_eq!(out, "Foo bar baz");
    }

    #[test]
    fn star_marker_between_epithets_is_collapsed_to_a_space() {
        let mut c = ctx("x");
        let out = strip_infra_rank_letters(&mut c, "Foo bar *** baz".to_string());
        assert_eq!(out, "Foo bar baz");
    }

    #[test]
    fn no_infra_rank_letter_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_infra_rank_letters(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 6: normaliseLetterSubdivisionMarker ----

    #[test]
    fn letter_subdivision_marker_is_rewritten_to_the_synthetic_token() {
        let mut c = ctx("x");
        let out = normalise_letter_subdivision_marker(
            &mut c,
            "Graphis scripta L. a.b pulverulenta".to_string(),
        );
        assert_eq!(out, "Graphis scripta L. infrasubdivision pulverulenta");
    }

    #[test]
    fn real_rank_marker_shaped_like_a_single_letter_is_left_alone() {
        // "f." is itself a real rank marker (forma) — must be left for the normal
        // rank-marker path, not rewritten to the synthetic subdivision token (confirmed
        // against the Java CLI oracle: this input parses with rank=FORM, not OTHER).
        let mut c = ctx("x");
        let out = normalise_letter_subdivision_marker(
            &mut c,
            "Graphis scripta L. f. pulverulenta".to_string(),
        );
        assert_eq!(out, "Graphis scripta L. f. pulverulenta");
    }

    #[test]
    fn non_matching_shape_is_untouched() {
        let mut c = ctx("x");
        let out = normalise_letter_subdivision_marker(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 7: repairQuestionMarkInWord ----

    #[test]
    fn qmark_inside_a_word_is_removed() {
        // flagged by Pipeline, once it knows where the word ended up (#104)
        let mut c = ctx("x");
        let out = repair_question_mark_in_word(&mut c, "Aus bus Istv?nffi".to_string());
        assert_eq!(out, "Aus bus Istvnffi");
        assert_eq!(
            lost_letter_words("Aus bus Istv?nffi"),
            vec![("Istvnffi".to_string(), "Istv?nffi".to_string())]
        );
    }

    #[test]
    fn no_internal_qmark_is_untouched() {
        let mut c = ctx("x");
        let out = repair_question_mark_in_word(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.doubtful);
    }

    // ---- Step 8: stripStrainDesignation ----

    #[test]
    fn quoted_strain_designation_becomes_a_phrase() {
        let mut c = ctx("x");
        let out =
            strip_strain_designation(&mut c, "Aphanizomenon flos-aquae str .'Aph K2'".to_string());
        assert_eq!(out, "Aphanizomenon flos-aquae str.");
        assert_eq!(c.name.phrase, Some("Aph K2".to_string()));
        assert_eq!(c.name.type_, NameType::Informal);
    }

    #[test]
    fn strain_designation_with_lowercase_prefix_is_untouched() {
        // The prefix before the marker must start with an uppercase letter (a plausible
        // genus); a lowercase-led prefix is junk, never touched.
        let mut c = ctx("x");
        let out = strip_strain_designation(&mut c, "foo str .'Aph K2'".to_string());
        assert_eq!(out, "foo str .'Aph K2'");
        assert_eq!(c.name.phrase, None);
    }

    #[test]
    fn no_strain_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_strain_designation(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 9: stashTrailingStrainCode ----

    #[test]
    fn trailing_rna_code_becomes_a_phrase() {
        let mut c = ctx("x");
        let out = stash_trailing_strain_code(&mut c, "Candida albicans RNA_CTR0-3".to_string());
        assert_eq!(out, "Candida albicans");
        assert_eq!(c.name.phrase, Some("RNA_CTR0-3".to_string()));
        assert_eq!(c.name.type_, NameType::Informal);
    }

    #[test]
    fn trailing_short_rna_code_becomes_a_phrase() {
        let mut c = ctx("x");
        let out = stash_trailing_strain_code(&mut c, "Armillaria ostoyae RNA1".to_string());
        assert_eq!(out, "Armillaria ostoyae");
        assert_eq!(c.name.phrase, Some("RNA1".to_string()));
    }

    #[test]
    fn clean_binomial_with_no_trailing_code_is_untouched() {
        let mut c = ctx("x");
        let out = stash_trailing_strain_code(&mut c, "Abies alba".to_string());
        assert_eq!(out, "Abies alba");
        assert_eq!(c.name.phrase, None);
    }

    // gbif/name-parser-rust#16 — the digit-leading code alternative and its three guards.

    #[test]
    fn trailing_digit_leading_code_becomes_a_phrase() {
        for (input, head, code) in [
            ("Prunus domestica 6", "Prunus domestica", "6"),
            ("Prunus domestica 5a", "Prunus domestica", "5a"),
            ("Prunus domestica 6/12", "Prunus domestica", "6/12"),
            ("Abies alba 12", "Abies alba", "12"),
            ("Escherichia coli 18-41", "Escherichia coli", "18-41"),
            (
                "Acinetobacter baumannii 1237893",
                "Acinetobacter baumannii",
                "1237893",
            ),
            (
                "Actinomycetota bacterium 4327",
                "Actinomycetota bacterium",
                "4327",
            ),
            (
                "Lachnospiraceae bacterium 47-T17",
                "Lachnospiraceae bacterium",
                "47-T17",
            ),
            ("Trachelomonas strain T101", "Trachelomonas strain", "T101"),
        ] {
            let mut c = ctx("x");
            let out = stash_trailing_strain_code(&mut c, input.to_string());
            assert_eq!(out, head, "head for {input:?}");
            assert_eq!(
                c.name.phrase,
                Some(code.to_string()),
                "phrase for {input:?}"
            );
            assert_eq!(c.name.type_, NameType::Informal, "type for {input:?}");
        }
    }

    #[test]
    fn trailing_bare_year_is_left_for_the_authorship_parser() {
        // TRAILING_YEAR: a bare 1xxx/2xxx keeps its pre-#16 reading as a publication year.
        for input in ["Prunus domestica 1888", "Xanthomonas eucalypti 1974"] {
            let mut c = ctx("x");
            let out = stash_trailing_strain_code(&mut c, input.to_string());
            assert_eq!(out, input);
            assert_eq!(c.name.phrase, None);
        }
    }

    #[test]
    fn trailing_numeral_epithet_is_not_a_strain_code() {
        // TRAILING_NUMERAL_EPITHET: "7-maculatus" is an epithet the tokenizer glues into a
        // single WORD and NameTokens accepts; stashing it would lose the infraspecific name.
        let mut c = ctx("x");
        let out = stash_trailing_strain_code(&mut c, "Episyron rufipes 7-maculatus".to_string());
        assert_eq!(out, "Episyron rufipes 7-maculatus");
        assert_eq!(c.name.phrase, None);
    }

    #[test]
    fn indet_species_marker_head_is_left_to_name_tokens() {
        // is_indet_species_marker: "Allium species 1" is an indeterminate Allium, and
        // NameTokens keeps the marker in the phrase ("species 1"). Stripping the "1" here
        // would drop the marker and render "Allium 1".
        for input in ["Allium species 1", "Anopheles sp TIP1", "Allium spec 1"] {
            let mut c = ctx("x");
            let out = stash_trailing_strain_code(&mut c, input.to_string());
            assert_eq!(out, input, "for {input:?}");
            assert_eq!(c.name.phrase, None, "for {input:?}");
        }
    }

    #[test]
    fn a_full_stop_closing_the_string_is_not_part_of_the_code() {
        // The `\.?` tail: one trailing full stop is sentence punctuation, consumed but kept out
        // of the phrase. Without it `Prunus domestica 6.` stayed on the truncation path.
        for (input, head, code) in [
            ("Prunus domestica 6.", "Prunus domestica", "6"),
            ("Bacteroides caccae CAG21.", "Bacteroides caccae", "CAG21"),
        ] {
            let mut c = ctx("x");
            let out = stash_trailing_strain_code(&mut c, input.to_string());
            assert_eq!(out, head, "head for {input:?}");
            assert_eq!(
                c.name.phrase,
                Some(code.to_string()),
                "phrase for {input:?}"
            );
        }
    }

    #[test]
    fn a_dotted_bare_year_is_still_left_for_the_authorship_parser() {
        let mut c = ctx("x");
        let out = stash_trailing_strain_code(&mut c, "Prunus domestica 1888.".to_string());
        assert_eq!(out, "Prunus domestica 1888.");
        assert_eq!(c.name.phrase, None);
    }

    // ---- gbif/name-parser-rust#16: indeterminate "Genus <rank marker> CODE" ----

    #[test]
    fn a_rank_marker_in_the_epithet_slot_takes_the_whole_tail_as_the_phrase() {
        for (input, genus, phrase) in [
            ("Allium sect 1", "Allium", "sect 1"),
            ("Allium sect. 1", "Allium", "sect. 1"),
            ("Allium subg. 3", "Allium", "subg. 3"),
            ("Allium var 3", "Allium", "var 3"),
            ("Trachelomonas strain T101", "Trachelomonas", "strain T101"),
        ] {
            let mut c = ctx("x");
            let out = stash_trailing_rank_marker_code(&mut c, input.to_string());
            assert_eq!(out, genus, "head for {input:?}");
            assert_eq!(
                c.name.phrase,
                Some(phrase.to_string()),
                "phrase for {input:?}"
            );
            assert_eq!(c.name.type_, NameType::Informal, "type for {input:?}");
        }
    }

    #[test]
    fn the_rank_marker_step_sets_only_an_infraspecific_rank() {
        // An infraspecific marker's rank is applied…
        let mut c = ctx("x");
        stash_trailing_rank_marker_code(&mut c, "Allium var. 3".to_string());
        assert_eq!(c.name.rank, Rank::Variety);
        // …an infrageneric one's is not: at an infrageneric rank Assemble reads the lone
        // remaining word as the infrageneric EPITHET, leaving "Allium sect 1" with no genus.
        let mut c = ctx("x");
        let out = stash_trailing_rank_marker_code(&mut c, "Allium sect. 1".to_string());
        assert_eq!(out, "Allium");
        assert_eq!(c.name.phrase, Some("sect. 1".to_string()));
        assert_eq!(c.name.rank, Rank::Unranked);
    }

    #[test]
    fn the_rank_marker_step_leaves_real_epithets_and_indet_markers_alone() {
        for input in [
            // a real binomial + strain code — stash_trailing_strain_code's job, not this one
            "Bacteroides caccae CAG21",
            "Prunus domestica 6",
            // sp/spec/species belong to NameTokens
            "Allium species 1",
            "Allium sp. 1",
        ] {
            let mut c = ctx("x");
            let out = stash_trailing_rank_marker_code(&mut c, input.to_string());
            assert_eq!(out, input, "for {input:?}");
            assert_eq!(c.name.phrase, None, "for {input:?}");
        }
    }

    // ---- Step 10: stripImprintYears ----

    #[test]
    fn quoted_bracketed_imprint_year_is_stashed() {
        let mut c = ctx("x");
        let out = strip_imprint_years(&mut c, "Aus bus Storr, 1970 [\"1969\"]".to_string());
        assert_eq!(out, "Aus bus Storr, 1970");
        assert_eq!(c.pending_imprint_year, Some("1969".to_string()));
    }

    #[test]
    fn keyword_imprint_year_is_stashed() {
        let mut c = ctx("x");
        let out = strip_imprint_years(&mut c, "Aus bus Storr, 1970 (imprint 1969)".to_string());
        assert_eq!(out, "Aus bus Storr, 1970");
        assert_eq!(c.pending_imprint_year, Some("1969".to_string()));
    }

    #[test]
    fn alt_ampersand_year_is_stashed_when_an_earlier_year_exists() {
        let mut c = ctx("x");
        let out = strip_imprint_years(&mut c, "Aus bus Wagener, 1959 & 1961".to_string());
        assert_eq!(out, "Aus bus Wagener, 1959");
        assert_eq!(c.pending_imprint_year, Some("1961".to_string()));
    }

    #[test]
    fn alt_ampersand_year_is_not_stripped_without_an_earlier_year() {
        let mut c = ctx("x");
        let out = strip_imprint_years(&mut c, "Aus bus & 1961".to_string());
        assert_eq!(out, "Aus bus & 1961");
        assert_eq!(c.pending_imprint_year, None);
    }

    #[test]
    fn no_imprint_year_annotation_is_untouched() {
        let mut c = ctx("x");
        let out = strip_imprint_years(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.pending_imprint_year, None);
    }

    // ---- Step 11: stripNullBetweenEpithets ----

    #[test]
    fn bare_null_between_epithets_is_dropped_and_flags_doubtful() {
        let mut c = ctx("x");
        let out = strip_null_between_epithets(
            &mut c,
            "Austrorhynchus pectatus null pectatus".to_string(),
        );
        assert_eq!(out, "Austrorhynchus pectatus pectatus");
        assert!(c.name.doubtful);
        assert!(c
            .name
            .warnings
            .contains(&warnings::NULL_EPITHET.to_string()));
    }

    #[test]
    fn no_null_epithet_is_untouched() {
        let mut c = ctx("x");
        let out = strip_null_between_epithets(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.doubtful);
    }

    // ---- Step 12: normaliseHyphens ----

    #[test]
    fn en_dash_is_normalised_to_ascii_hyphen_and_flags_homoglyphs() {
        let mut c = ctx("x");
        let out = normalise_hyphens(&mut c, "Aus bus\u{2013}fer Mill.".to_string());
        assert_eq!(out, "Aus bus-fer Mill.");
        assert!(c.name.warnings.contains(&warnings::HOMOGLYHPS.to_string()));
    }

    #[test]
    fn all_five_unicode_hyphen_variants_are_normalised() {
        let mut c = ctx("x");
        let input = "a\u{2010}b\u{2011}c\u{2012}d\u{2013}e\u{2014}f";
        let out = normalise_hyphens(&mut c, input.to_string());
        assert_eq!(out, "a-b-c-d-e-f");
    }

    #[test]
    fn ascii_hyphen_alone_is_untouched_with_no_warning() {
        let mut c = ctx("x");
        let out = normalise_hyphens(&mut c, "Aus bus-fer Mill.".to_string());
        assert_eq!(out, "Aus bus-fer Mill.");
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 13: replaceHomoglyphs ----

    #[test]
    fn cyrillic_lookalike_is_folded_to_latin_and_flags_homoglyphs() {
        let mut c = ctx("x");
        let out = replace_homoglyphs(&mut c, "Aus \u{0430}bus".to_string()); // Cyrillic 'а'
        assert_eq!(out, "Aus abus");
        assert!(c.name.warnings.contains(&warnings::HOMOGLYHPS.to_string()));
    }

    /// The exact corpus shape this step used to leave untouched (see
    /// `tests/parse_golden.rs`'s now-empty `ALLOWLIST`): a specific epithet carrying U+017F
    /// LATIN SMALL LETTER LONG S folds to plain "s".
    #[test]
    fn long_s_in_specific_epithet_is_folded_and_flags_homoglyphs() {
        let mut c = ctx("x");
        let out = replace_homoglyphs(&mut c, "Musca dome\u{017F}tica Linnaeus 1758".to_string());
        assert_eq!(out, "Musca domestica Linnaeus 1758");
        assert!(c.name.warnings.contains(&warnings::HOMOGLYHPS.to_string()));
    }

    #[test]
    fn hybrid_marker_and_ae_ligature_are_not_homoglyphs_here_either() {
        let mut c = ctx("x");
        let out = replace_homoglyphs(&mut c, "Abies \u{00D7} Picea".to_string());
        assert_eq!(out, "Abies \u{00D7} Picea");
        assert!(c.name.warnings.is_empty());

        let mut c2 = ctx("x");
        let out2 = replace_homoglyphs(&mut c2, "Amphisb\u{00E6}na".to_string());
        assert_eq!(out2, "Amphisb\u{00E6}na");
        assert!(c2.name.warnings.is_empty());
    }

    #[test]
    fn plain_name_is_untouched_with_no_warning() {
        let mut c = ctx("x");
        let out = replace_homoglyphs(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 14: repairWin1252Artefacts ----

    #[test]
    fn inverted_exclamation_artefact_is_repaired_and_flags_homoglyphs() {
        let mut c = ctx("x");
        let out = repair_win1252_artefacts(&mut c, "Aus bus Plesn\u{00A1}k, 1900".to_string());
        assert_eq!(out, "Aus bus Plesnik, 1900");
        assert!(c.name.warnings.contains(&warnings::HOMOGLYHPS.to_string()));
    }

    #[test]
    fn all_six_win1252_artefacts_are_repaired() {
        let mut c = ctx("x");
        let input = "\u{00A1}\u{00A2}\u{00A3}\u{201A}\u{201E}\u{2030}";
        let out = repair_win1252_artefacts(&mut c, input.to_string());
        assert_eq!(out, "icLeae");
    }

    #[test]
    fn no_win1252_artefact_is_untouched_with_no_warning() {
        let mut c = ctx("x");
        let out = repair_win1252_artefacts(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn colon_coded_diacritics_are_restored() {
        let mut c = ctx("x");
        let out = repair_colon_diacritics(&mut c, "A:1ngstro:2m, Vondra:4c:3ek".to_string());
        assert_eq!(out, "Ångström, Vondráček");
        assert!(c.name.warnings.contains(&warnings::HOMOGLYHPS.to_string()));
    }

    #[test]
    fn a_colon_before_several_digits_or_no_letter_is_no_diacritic() {
        let mut c = ctx("x");
        let input = "Smith DOI:10.1234, names:864424, Mus:9";
        let out = repair_colon_diacritics(&mut c, input.to_string());
        assert_eq!(out, input);
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 15: normaliseDoubleUnderscores ----

    #[test]
    fn double_underscore_collapses_to_a_single_space() {
        let mut c = ctx("x");
        let out = normalise_double_underscores(&mut c, "Pseudocercospora__dendrobii".to_string());
        assert_eq!(out, "Pseudocercospora dendrobii");
    }

    #[test]
    fn triple_underscore_also_collapses_to_a_single_space() {
        let mut c = ctx("x");
        let out = normalise_double_underscores(&mut c, "Foo___bar".to_string());
        assert_eq!(out, "Foo bar");
    }

    #[test]
    fn single_underscore_is_untouched() {
        let mut c = ctx("x");
        let out = normalise_double_underscores(&mut c, "Foo_bar".to_string());
        assert_eq!(out, "Foo_bar");
    }

    // ---- Step 16: stashTrailingOtuCode ----

    #[test]
    fn trailing_otu_code_is_stashed_as_pending_unparsed() {
        let mut c = ctx("x");
        let out = stash_trailing_otu_code(&mut c, "Oxalis barrelieri XXZ_21243".to_string());
        assert_eq!(out, "Oxalis barrelieri");
        assert_eq!(c.pending_unparsed, Some("XXZ_21243".to_string()));
    }

    #[test]
    fn otu_code_extraction_is_skipped_when_pending_unparsed_already_set() {
        let mut c = ctx("x");
        c.pending_unparsed = Some("existing".to_string());
        let out = stash_trailing_otu_code(&mut c, "Oxalis barrelieri XXZ_21243".to_string());
        assert_eq!(out, "Oxalis barrelieri XXZ_21243");
        assert_eq!(c.pending_unparsed, Some("existing".to_string()));
    }

    #[test]
    fn single_word_input_is_untouched() {
        let mut c = ctx("x");
        let out = stash_trailing_otu_code(&mut c, "Abies".to_string());
        assert_eq!(out, "Abies");
        assert_eq!(c.pending_unparsed, None);
    }

    // ---- Step 17: stripSerovarSerotype ----

    #[test]
    fn a_named_serovar_of_a_binomial_is_kept_for_its_epithet() {
        let mut c = ctx("x");
        let out =
            strip_serovar_serotype(&mut c, "Leptospira interrogans serovar Fugis".to_string());
        assert_eq!(out, "Leptospira interrogans");
        assert_eq!(c.pending_serovar.as_deref(), Some("Fugis"));
        assert_eq!(c.name.rank, Rank::Serovar);
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn a_serotype_letter_and_its_strain_are_the_phrase() {
        let mut c = ctx("x");
        let out = strip_serovar_serotype(
            &mut c,
            "Aggregatibacter actinomycetemcomitans serotype d str. SA508".to_string(),
        );
        assert_eq!(out, "Aggregatibacter actinomycetemcomitans");
        assert_eq!(c.pending_serovar, None);
        assert_eq!(c.name.phrase.as_deref(), Some("d str. SA508"));
        assert_eq!(c.name.type_, NameType::Informal);
    }

    #[test]
    fn a_serotype_after_anything_but_a_binomial_is_stripped_with_a_warning() {
        let mut c = ctx("x");
        let out = strip_serovar_serotype(&mut c, "Leptospira sp. serovar Kenya".to_string());
        assert_eq!(out, "Leptospira sp.");
        assert_eq!(c.name.warnings, ["Removed: serovar Kenya"]);
    }

    #[test]
    fn no_serovar_annotation_is_untouched() {
        let mut c = ctx("x");
        let out = strip_serovar_serotype(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 18: stripAngleBracketAuthorship ----

    #[test]
    fn angle_bracketed_authorship_placeholder_is_stripped() {
        let mut c = ctx("x");
        let out =
            strip_angle_bracket_authorship(&mut c, "Doradidae <Unspecified Agent>".to_string());
        assert_eq!(out, "Doradidae");
        assert!(c.name.doubtful);
        assert!(c
            .name
            .warnings
            .contains(&warnings::AUTHORSHIP_REMOVED.to_string()));
        assert!(c
            .name
            .warnings
            .contains(&warnings::UNUSUAL_CHARACTERS.to_string()));
    }

    #[test]
    fn no_angle_bracket_is_untouched() {
        let mut c = ctx("x");
        let out = strip_angle_bracket_authorship(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.doubtful);
    }

    // ---- Step 19: stripHtml ----

    #[test]
    fn html_tags_are_stripped_keeping_text_content() {
        let mut c = ctx("x");
        let out = strip_html(&mut c, "<i>Aus bus</i> Smith".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert!(c.name.warnings.contains(&warnings::XML_TAGS.to_string()));
    }

    #[test]
    fn html_entities_are_decoded() {
        let mut c = ctx("x");
        let out = strip_html(&mut c, "Aus &amp; bus".to_string());
        assert_eq!(out, "Aus & bus");
        assert!(c
            .name
            .warnings
            .contains(&warnings::HTML_ENTITIES.to_string()));
    }

    #[test]
    fn whitespace_left_by_tag_removal_is_collapsed() {
        let mut c = ctx("x");
        let out = strip_html(&mut c, "Aus <br/> bus".to_string());
        assert_eq!(out, "Aus bus");
    }

    #[test]
    fn no_html_markup_is_untouched() {
        let mut c = ctx("x");
        let out = strip_html(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 20: stripCandidatus ----
    // All step-20/21/22/23/24/25/26/27/28/29/30 examples below spot-checked against the
    // Java CLI oracle (`name-parser-cli-4.2.0-SNAPSHOT-shaded.jar`), not just traced by
    // hand — same rigor batch 1's module doc describes.

    #[test]
    fn candidatus_prefix_is_stripped_and_flags_bacterial() {
        let mut c = ctx("x");
        let out = strip_candidatus(&mut c, "Candidatus Amesbacteria bacterium".to_string());
        assert_eq!(out, "Amesbacteria bacterium");
        assert!(c.name.candidatus);
        assert_eq!(c.name.code, Some(NomCode::Bacterial));
    }

    #[test]
    fn ca_abbreviation_prefix_is_stripped() {
        let mut c = ctx("x");
        let out = strip_candidatus(&mut c, "Ca. Halobonum".to_string());
        assert_eq!(out, "Halobonum");
        assert!(c.name.candidatus);
        assert_eq!(c.name.code, Some(NomCode::Bacterial));
    }

    #[test]
    fn quoted_candidatus_prefix_strips_leading_and_trailing_quote() {
        let mut c = ctx("x");
        let out = strip_candidatus(&mut c, "\"Candidatus Foo bar\"".to_string());
        assert_eq!(out, "Foo bar");
        assert!(c.name.candidatus);
    }

    #[test]
    fn no_candidatus_prefix_is_untouched() {
        let mut c = ctx("x");
        let out = strip_candidatus(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.candidatus);
        assert_eq!(c.name.code, None);
    }

    // ---- Step 21: normaliseHortExPlaceholder ----

    #[test]
    fn cv_ex_placeholder_is_normalised() {
        let mut c = ctx("x");
        let out = normalise_hort_ex_placeholder(&mut c, "Rosa foo cv. ex Smith".to_string());
        assert_eq!(out, "Rosa foo hort. ex Smith");
    }

    #[test]
    fn hort_ex_placeholder_is_normalised() {
        let mut c = ctx("x");
        let out = normalise_hort_ex_placeholder(&mut c, "Rosa foo Hort. ex Smith".to_string());
        assert_eq!(out, "Rosa foo hort. ex Smith");
    }

    #[test]
    fn hortus_ex_placeholder_is_normalised() {
        let mut c = ctx("x");
        let out = normalise_hort_ex_placeholder(&mut c, "Rosa foo hortus ex Smith".to_string());
        assert_eq!(out, "Rosa foo hort. ex Smith");
    }

    #[test]
    fn ht_marker_is_normalised() {
        let mut c = ctx("x");
        let out =
            normalise_hort_ex_placeholder(&mut c, "Gymnogramma alstoni ht.Birkenh.".to_string());
        assert_eq!(out, "Gymnogramma alstoni hort.Birkenh.");
    }

    #[test]
    fn no_hort_ex_placeholder_is_untouched() {
        let mut c = ctx("x");
        let out = normalise_hort_ex_placeholder(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 22: stripCultivarGroupGrex ----

    #[test]
    fn trailing_group_marker_sets_cultivar_group_rank() {
        let mut c = ctx("x");
        let out = strip_cultivar_group_grex(&mut c, "Brassica oleracea Capitata Group".to_string());
        assert_eq!(out, "Brassica oleracea");
        assert_eq!(c.name.cultivar_epithet, Some("Capitata".to_string()));
        assert_eq!(c.name.code, Some(NomCode::Cultivars));
        assert_eq!(c.name.rank, Rank::CultivarGroup);
    }

    #[test]
    fn trailing_grex_marker_sets_grex_rank() {
        let mut c = ctx("x");
        let out = strip_cultivar_group_grex(&mut c, "Paphiopedilum Maudiae grex".to_string());
        assert_eq!(out, "Paphiopedilum");
        assert_eq!(c.name.cultivar_epithet, Some("Maudiae".to_string()));
        assert_eq!(c.name.code, Some(NomCode::Cultivars));
        assert_eq!(c.name.rank, Rank::Grex);
    }

    #[test]
    fn trailing_gx_marker_also_sets_grex_rank() {
        let mut c = ctx("x");
        let out = strip_cultivar_group_grex(&mut c, "Paphiopedilum Maudiae gx".to_string());
        assert_eq!(out, "Paphiopedilum");
        assert_eq!(c.name.rank, Rank::Grex);
    }

    #[test]
    fn no_group_grex_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_cultivar_group_grex(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.cultivar_epithet, None);
    }

    // ---- Step 23: stripQuotedCultivar ----

    #[test]
    fn quoted_cultivar_at_end_with_explicit_cv_marker_is_captured() {
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(&mut c, "Acer campestre L. cv. 'nanum'".to_string());
        assert_eq!(out, "Acer campestre L.");
        assert_eq!(c.name.cultivar_epithet, Some("nanum".to_string()));
        assert_eq!(c.name.code, Some(NomCode::Cultivars));
        assert_eq!(c.name.rank, Rank::Cultivar);
        // Shape 1 never splits off a specific author (only shape 2/MID does) — the
        // Java oracle keeps "L." in the main combinationAuthorship for this shape.
        assert_eq!(c.pending_specific_author, None);
    }

    #[test]
    fn quoted_cultivar_at_end_without_cv_marker_is_captured() {
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(&mut c, "Acer pseudoplatanus L. 'Negenia'".to_string());
        assert_eq!(out, "Acer pseudoplatanus L.");
        assert_eq!(c.name.cultivar_epithet, Some("Negenia".to_string()));
    }

    #[test]
    fn quoted_cultivar_mid_string_splits_off_preceding_specific_author() {
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(
            &mut c,
            "Acer campestre L. cv. 'Elsrijk' Broerse".to_string(),
        );
        // Spot-checked against the Java CLI oracle: genus=Acer, specificEpithet=campestre,
        // specificAuthorship.combinationAuthorship=["L."], cultivarEpithet=Elsrijk,
        // combinationAuthorship=["Broerse"] — i.e. the reduced working string must read as
        // "Genus species CombinationAuthor" with "L." split off separately.
        assert_eq!(out, "Acer campestre Broerse");
        assert_eq!(c.name.cultivar_epithet, Some("Elsrijk".to_string()));
        assert_eq!(c.name.code, Some(NomCode::Cultivars));
        assert_eq!(c.name.rank, Rank::Cultivar);
        assert_eq!(c.pending_specific_author, Some("L.".to_string()));
    }

    #[test]
    fn quoted_cultivar_mid_string_without_cv_marker_and_without_preceding_author() {
        // No "cv." marker required for shape 2 — MID's own prefix is optional. No author
        // precedes the epithet here (just "Genus species"), so `find_author_start` finds
        // nothing to split off. Spot-checked: combinationAuthorship=["Pils."], no
        // specificAuthorship.
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(&mut c, "Verpericola megasoma \"Dall\" Pils.".to_string());
        assert_eq!(out, "Verpericola megasoma Pils.");
        assert_eq!(c.name.cultivar_epithet, Some("Dall".to_string()));
        assert_eq!(c.pending_specific_author, None);
    }

    #[test]
    fn unclosed_trailing_cultivar_quote_is_captured() {
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(&mut c, "Genus species 'albino".to_string());
        assert_eq!(out, "Genus species");
        assert_eq!(c.name.cultivar_epithet, Some("albino".to_string()));
        assert_eq!(c.name.code, Some(NomCode::Cultivars));
        assert_eq!(c.name.rank, Rank::Cultivar);
    }

    #[test]
    fn quote_preceded_by_bare_rank_marker_is_not_a_cultivar() {
        // "var." right before the quote with no explicit "cv." is a phrase-name shape,
        // not a cultivar — RANK_MARKER_SUFFIX guard must suppress the strip.
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(&mut c, "Genus species var. 'foo'".to_string());
        assert_eq!(out, "Genus species var. 'foo'");
        assert_eq!(c.name.cultivar_epithet, None);
    }

    #[test]
    fn no_quoted_cultivar_is_untouched() {
        let mut c = ctx("x");
        let out = strip_quoted_cultivar(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.cultivar_epithet, None);
    }

    // ---- Step 24: stripExtinctDagger ----

    #[test]
    fn dagger_glued_to_genus_is_stripped_and_flags_extinct() {
        let mut c = ctx("x");
        let out = strip_extinct_dagger(
            &mut c,
            "Henriksenopterix\u{2020} paucistriata (Henriksen, 1922)".to_string(),
        );
        assert_eq!(out, "Henriksenopterix paucistriata (Henriksen, 1922)");
        assert!(c.name.extinct);
    }

    #[test]
    fn alternate_dagger_glyph_is_also_stripped() {
        let mut c = ctx("x");
        let out = strip_extinct_dagger(&mut c, "Foo \u{271D}bar".to_string());
        assert_eq!(out, "Foo bar");
        assert!(c.name.extinct);
    }

    #[test]
    fn no_dagger_is_untouched() {
        let mut c = ctx("x");
        let out = strip_extinct_dagger(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.extinct);
    }

    // ---- Step 25: stripTinfrMarker ----

    #[test]
    fn tinfr_marker_between_species_and_infraspecific_epithet_is_stripped() {
        let mut c = ctx("x");
        let out = strip_tinfr_marker(&mut c, "Hieracium alpinum t.infr. foobarum".to_string());
        assert_eq!(out, "Hieracium alpinum foobarum");
    }

    #[test]
    fn tinfr_marker_directly_after_a_bare_genus_is_also_stripped() {
        let mut c = ctx("x");
        let out = strip_tinfr_marker(&mut c, "Hieracium t.infr. foobarum".to_string());
        assert_eq!(out, "Hieracium foobarum");
    }

    #[test]
    fn no_tinfr_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_tinfr_marker(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 26: stripDoubtfulGenusBrackets ----

    #[test]
    fn bracketed_genus_followed_by_epithet_is_unbracketed_and_flags_doubtful() {
        let mut c = ctx("x");
        let out = strip_doubtful_genus_brackets(&mut c, "[Acontia] chia".to_string());
        assert_eq!(out, "Acontia chia");
        assert!(c.name.doubtful);
        assert!(c
            .name
            .warnings
            .contains(&warnings::DOUBTFUL_GENUS.to_string()));
    }

    #[test]
    fn bracketed_genus_alone_is_unbracketed() {
        let mut c = ctx("x");
        let out = strip_doubtful_genus_brackets(&mut c, "[Dexia]".to_string());
        assert_eq!(out, "Dexia");
        assert!(c.name.doubtful);
    }

    #[test]
    fn no_leading_bracket_is_untouched() {
        let mut c = ctx("x");
        let out = strip_doubtful_genus_brackets(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.doubtful);
    }

    // ---- Step 27: stripSicAndCorrig ----

    #[test]
    fn bracketed_sic_with_comment_flags_true_and_stashes_squished_comment() {
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(&mut c, "Aus bus Storr [sic, porphyria]".to_string());
        assert_eq!(out, "Aus bus Storr");
        assert_eq!(c.name.original_spelling, Some(true));
        // the comment is a note (#105); Java stashed "(sic,porphyria)" as unparsed
        assert_eq!(c.name.taxonomic_note.as_deref(), Some("porphyria"));
        assert_eq!(c.pending_unparsed, None);
    }

    #[test]
    fn multi_word_sic_comment_is_a_note_with_its_spaces() {
        // Java squished "multiple words here" to an unparsed "(sic,multiplewordshere)"; a note
        // keeps its words apart, and a semicolon separates as a comma does (#105)
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(&mut c, "Foo bar [sic; multiple  words here]".to_string());
        assert_eq!(out, "Foo bar");
        assert_eq!(
            c.name.taxonomic_note.as_deref(),
            Some("multiple words here")
        );
    }

    #[test]
    fn plain_sic_without_comment_flags_true() {
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(
            &mut c,
            "Ameiva plei (sic) Duméril & Bibron, 1839".to_string(),
        );
        assert_eq!(out, "Ameiva plei Duméril & Bibron, 1839");
        assert_eq!(c.name.original_spelling, Some(true));
        assert_eq!(c.pending_unparsed, None);
    }

    #[test]
    fn bare_corrig_marker_flags_false() {
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(&mut c, "Aus bus corrig. Peters, 1878".to_string());
        assert_eq!(out, "Aus bus Peters, 1878");
        assert_eq!(c.name.original_spelling, Some(false));
    }

    #[test]
    fn bracketed_corrig_marker_flags_false() {
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(&mut c, "Aus bus (corrig.) Smith".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert_eq!(c.name.original_spelling, Some(false));
    }

    #[test]
    fn leading_standalone_corrig_is_stripped_via_the_pad_harness() {
        // The exact Phase 0 lesson: CORRIG's bare alternative needs an actual preceding
        // whitespace char, supplied by the call site's leading-space pad — a leading
        // "corrig." with nothing before it must still strip.
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(&mut c, "corrig. Peters, 1878".to_string());
        assert_eq!(out, "Peters, 1878");
        assert_eq!(c.name.original_spelling, Some(false));
    }

    #[test]
    fn no_sic_or_corrig_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_sic_and_corrig(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.original_spelling, None);
    }

    // ---- Step 28: stashSynonymBracket ----

    #[test]
    fn trailing_synonym_bracket_is_stashed_verbatim_with_brackets() {
        let mut c = ctx("x");
        let out = stash_synonym_bracket(&mut c, "Aus bus [= Grislea L. 1753]".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.pending_unparsed, Some("[= Grislea L. 1753]".to_string()));
        assert!(c.name.doubtful);
    }

    #[test]
    fn dangling_commas_before_the_bracket_are_all_stripped() {
        let mut c = ctx("x");
        let out = stash_synonym_bracket(&mut c, "Aus bus,, [= Grislea L. 1753]".to_string());
        assert_eq!(out, "Aus bus");
    }

    #[test]
    fn no_synonym_bracket_is_untouched() {
        let mut c = ctx("x");
        let out = stash_synonym_bracket(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.pending_unparsed, None);
        assert!(!c.name.doubtful);
    }

    // ---- Shared helper: normaliseNomNote ----

    #[test]
    fn normalise_nom_note_adds_a_closing_dot_to_an_abbreviated_note() {
        assert_eq!(normalise_nom_note("nom nud"), "nom nud.");
    }

    #[test]
    fn normalise_nom_note_leaves_a_full_word_suffix_without_an_added_dot() {
        assert_eq!(normalise_nom_note("orth error"), "orth error");
    }

    #[test]
    fn normalise_nom_note_strips_trailing_dots_from_spelled_out_nomen_forms() {
        assert_eq!(normalise_nom_note("nomen nudum..."), "nomen nudum");
    }

    #[test]
    fn normalise_nom_note_writes_its_and_in_latin() {
        for and in ["et", "&", "and"] {
            assert_eq!(
                normalise_nom_note(&format!("nom. {and} typ. cons")),
                "nom. et typ. cons."
            );
            // but not between authors
            assert_eq!(
                normalise_nom_note(&format!("nom. nov. pro Aus cus Smith {and} Jones")),
                "nom. nov. pro Aus cus Smith & Jones."
            );
        }
        assert_eq!(normalise_nom_note("nom.&typ. cons."), "nom. et typ. cons.");
    }

    // ---- Step 29: stripBracketedNomNote ----

    #[test]
    fn bracketed_nom_nud_note_overwrites_nomenclatural_note() {
        let mut c = ctx("x");
        let out = strip_bracketed_nom_note(
            &mut c,
            "Baccharis microphylla var. rhomboidea (nom. nud.)".to_string(),
        );
        assert_eq!(out, "Baccharis microphylla var. rhomboidea");
        assert_eq!(c.name.nomenclatural_note, Some("nom. nud.".to_string()));
    }

    #[test]
    fn bracketed_nom_illeg_note_is_stashed() {
        let mut c = ctx("x");
        let out =
            strip_bracketed_nom_note(&mut c, "Barbula obscura Sull. (nom. illeg.)".to_string());
        assert_eq!(out, "Barbula obscura Sull.");
        assert_eq!(c.name.nomenclatural_note, Some("nom. illeg.".to_string()));
    }

    #[test]
    fn preexisting_note_is_kept() {
        // "Smith, sine descr. [nom. inval.]": a step before this one has set a note already
        let mut c = ctx("x");
        c.name.nomenclatural_note = Some("existing".to_string());
        let out = strip_bracketed_nom_note(&mut c, "Foo bar (nom. nud.)".to_string());
        assert_eq!(out, "Foo bar");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("existing nom. nud.".to_string())
        );
    }

    #[test]
    fn no_bracketed_nom_note_is_untouched() {
        let mut c = ctx("x");
        let out = strip_bracketed_nom_note(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.nomenclatural_note, None);
    }

    // ---- Step 30: stripNomNote ----

    #[test]
    fn sp_nov_on_a_bare_monomial_appends_note_and_keeps_a_bare_sp_marker() {
        // Spot-checked against the Java CLI oracle: genus=Abies (no specificEpithet),
        // type=INFORMAL, nomenclaturalNote="sp. nov." — the SP_NOV_PREFIX +
        // SINGLE_TITLE_WORD override reduces the working string to "Abies sp." so the
        // indet-species handling still recognises it downstream.
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Abies sp. nov.".to_string());
        assert_eq!(out, "Abies sp.");
        assert_eq!(c.name.nomenclatural_note, Some("sp. nov.".to_string()));
        assert!(!c.name.manuscript);
    }

    #[test]
    fn sp_nov_ined_also_sets_manuscript_true() {
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Abies sp. nov. ined.".to_string());
        assert_eq!(out, "Abies sp.");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("sp. nov. ined.".to_string())
        );
        assert!(c.name.manuscript);
    }

    #[test]
    fn sp_nov_on_a_full_binomial_does_not_trigger_the_bare_sp_override() {
        // `before` is "Abies alba" (two words) — SINGLE_TITLE_WORD must fail, so the
        // override does not fire; the note is still appended normally.
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Abies alba Sp. nov.".to_string());
        assert_eq!(out, "Abies alba");
        assert_eq!(c.name.nomenclatural_note, Some("Sp. nov.".to_string()));
    }

    #[test]
    fn gen_nov_pins_genus_rank_when_unranked() {
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Fooxus gen. nov.".to_string());
        assert_eq!(out, "Fooxus");
        assert_eq!(c.name.nomenclatural_note, Some("gen. nov.".to_string()));
        assert_eq!(c.name.rank, Rank::Genus);
    }

    #[test]
    fn var_nov_pins_variety_rank() {
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Foovar var. nov.".to_string());
        assert_eq!(out, "Foovar");
        assert_eq!(c.name.rank, Rank::Variety);
    }

    #[test]
    fn fam_nov_pins_family_rank() {
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Foofam fam. nov.".to_string());
        assert_eq!(out, "Foofam");
        assert_eq!(c.name.rank, Rank::Family);
    }

    #[test]
    fn form_nov_pins_form_rank() {
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Fooform form. nov.".to_string());
        assert_eq!(out, "Fooform");
        assert_eq!(c.name.rank, Rank::Form);
    }

    #[test]
    fn rank_hint_does_not_override_an_already_set_rank() {
        let mut c = ctx("x");
        c.name.rank = Rank::Species;
        let out = strip_nom_note(&mut c, "Fooxus gen. nov.".to_string());
        assert_eq!(out, "Fooxus");
        assert_eq!(
            c.name.rank,
            Rank::Species,
            "an already-set rank must not be clobbered by the hint"
        );
    }

    #[test]
    fn nom_note_appends_to_an_existing_nomenclatural_note() {
        let mut c = ctx("x");
        c.name.nomenclatural_note = Some("existing".to_string());
        let out = strip_nom_note(&mut c, "Foo bar comb. nov.".to_string());
        assert_eq!(out, "Foo bar");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("existing comb. nov.".to_string())
        );
    }

    #[test]
    fn no_nom_note_keyword_is_untouched() {
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.nomenclatural_note, None);
        assert!(!c.name.manuscript);
    }

    #[test]
    fn nom_note_requires_a_leading_whitespace_and_does_not_fire_at_string_start() {
        // NOM_NOTE's leading `\s+` means a marker glued to the very start of the string
        // (no preceding name text at all) can never match — spot-checked: "Gen. nov.
        // Foobarus" parses "Gen." as an abbreviated genus, "nov" as a specific epithet,
        // NOT as a nom-note (rank stays SPECIES, not GENUS, on the Java oracle).
        let mut c = ctx("x");
        let out = strip_nom_note(&mut c, "Gen. nov. Foobarus".to_string());
        assert_eq!(out, "Gen. nov. Foobarus");
        assert_eq!(c.name.nomenclatural_note, None);
        assert_eq!(c.name.rank, Rank::Unranked);
    }

    #[test]
    fn nom_note_does_not_redos_on_dotted_abbrev_run() {
        // NOM_NOTE runs on fancy_regex (backtracking), so Java's possessive quantifier
        // (restored above, see the RULE comment) is load-bearing. A long run of dotted
        // lowercase "words" after "nomen" with no valid terminator in sight (no comma, no
        // uppercase, no closing paren, no end-of-string right after) used to force the
        // greedy `*` to re-partition the run exponentially before finally giving up —
        // reintroducing the exact catastrophic-backtracking shape Java's own `*+` exists
        // to prevent (proven: ~11ms and a backtrack-limit no-match with plain `*` on just
        // 20 repeats; microseconds with `*+` restored). This must complete promptly
        // regardless of how long the dotted run is.
        let mut c = ctx("x");
        let input = "Aus bus nomen ".to_string() + &"a.".repeat(30) + "#";
        let start = std::time::Instant::now();
        let out = strip_nom_note(&mut c, input.clone());
        let elapsed = start.elapsed();
        assert!(
            elapsed.as_millis() < 200,
            "strip_nom_note took {elapsed:?} on a dotted-abbrev run — possessive quantifier regressed"
        );
        // The trailing "#" satisfies none of NOM_NOTE's terminator lookaheads, so the
        // whole pattern never matches here (same as any other non-matching input) — the
        // string comes back untouched, no note stashed.
        assert_eq!(out, input);
        assert_eq!(c.name.nomenclatural_note, None);
    }

    // ---- Step 31: stripAuthorshipPlaceholders ----

    #[test]
    fn trailing_not_given_is_stripped_and_flags_authorship_removed() {
        let mut c = ctx("x");
        let out = strip_authorship_placeholders(&mut c, "Aus bus Smith Not given".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert!(c
            .name
            .warnings
            .contains(&warnings::AUTHORSHIP_REMOVED.to_string()));
    }

    #[test]
    fn not_applicable_is_case_insensitive() {
        let mut c = ctx("x");
        let out = strip_authorship_placeholders(&mut c, "Aus bus not applicable".to_string());
        assert_eq!(out, "Aus bus");
        assert!(c
            .name
            .warnings
            .contains(&warnings::AUTHORSHIP_REMOVED.to_string()));
    }

    #[test]
    fn no_placeholder_keyword_is_untouched() {
        let mut c = ctx("x");
        let out = strip_authorship_placeholders(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 32: stripTrailingSpeciesWord ----

    #[test]
    fn trailing_species_word_is_dropped() {
        let mut c = ctx("x");
        let out = strip_trailing_species_word(&mut c, "Abies species".to_string());
        assert_eq!(out, "Abies");
    }

    #[test]
    fn trailing_species_word_with_dot_is_dropped() {
        let mut c = ctx("x");
        let out = strip_trailing_species_word(&mut c, "Abies species.".to_string());
        assert_eq!(out, "Abies");
    }

    #[test]
    fn real_binomial_ending_in_an_epithet_is_not_mistaken_for_the_placeholder() {
        // TRAILING_SPECIES_WORD_TEST only fires on a bare "Title word" + " species[.]"
        // shape — a genuine binomial like "Genus species alba" must be left alone.
        let mut c = ctx("x");
        let out = strip_trailing_species_word(&mut c, "Genus species alba".to_string());
        assert_eq!(out, "Genus species alba");
    }

    #[test]
    fn no_trailing_species_word_is_untouched() {
        let mut c = ctx("x");
        let out = strip_trailing_species_word(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 33: stripProParte ----

    #[test]
    fn trailing_pro_parte_is_stripped_and_flags_doubtful() {
        let mut c = ctx("x");
        let out = strip_pro_parte(&mut c, "Aus bus Smith, pro parte".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert!(c.name.doubtful);
    }

    #[test]
    fn abbreviated_p_p_form_is_also_stripped() {
        let mut c = ctx("x");
        let out = strip_pro_parte(&mut c, "Aus bus Smith, p.p.".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert!(c.name.doubtful);
    }

    #[test]
    fn no_pro_parte_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_pro_parte(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.doubtful);
    }

    // ---- Step 34: stripProSpAnnotation ----

    #[test]
    fn pro_sp_annotation_is_stripped_silently() {
        let mut c = ctx("x");
        let out = strip_pro_sp_annotation(&mut c, "Aus bus (pro sp.)".to_string());
        assert_eq!(out, "Aus bus");
        assert!(!c.name.doubtful);
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn pro_hyb_variant_without_a_dot_is_also_stripped() {
        let mut c = ctx("x");
        let out = strip_pro_sp_annotation(&mut c, "Aus bus (pro hyb)".to_string());
        assert_eq!(out, "Aus bus");
    }

    #[test]
    fn no_pro_sp_annotation_is_untouched() {
        let mut c = ctx("x");
        let out = strip_pro_sp_annotation(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 35: stripApprovedLists ----

    #[test]
    fn approved_lists_annotation_becomes_the_nomenclatural_note() {
        let mut c = ctx("x");
        let out = strip_approved_lists(&mut c, "Aus bus Smith (Approved Lists 1980)".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert_eq!(
            c.name.nomenclatural_note.as_deref(),
            Some("Approved Lists 1980")
        );
    }

    #[test]
    fn no_approved_lists_annotation_is_untouched() {
        let mut c = ctx("x");
        let out = strip_approved_lists(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 36: stripMihi ----

    #[test]
    fn trailing_mihi_is_stripped_and_flags_authorship_removed() {
        let mut c = ctx("x");
        let out = strip_mihi(&mut c, "Aus bus mihi".to_string());
        assert_eq!(out, "Aus bus");
        assert!(c
            .name
            .warnings
            .contains(&warnings::AUTHORSHIP_REMOVED.to_string()));
    }

    #[test]
    fn mid_string_mihi_is_stripped_and_the_surrounding_text_splices_together() {
        let mut c = ctx("x");
        let out = strip_mihi(&mut c, "Aus bus mihi. Smith".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert!(c
            .name
            .warnings
            .contains(&warnings::AUTHORSHIP_REMOVED.to_string()));
    }

    #[test]
    fn both_occurrences_of_mihi_are_stripped() {
        let mut c = ctx("x");
        let out = strip_mihi(&mut c, "Genus species mihi var. epithet mihi".to_string());
        assert_eq!(out, "Genus species var. epithet");
    }

    #[test]
    fn mihi_glued_to_a_preceding_word_is_not_a_false_positive() {
        // "mihilaris" contains "mihi" as a substring but MIHI_TEST's `\bmihi\b` requires
        // a word boundary on both sides — a boundary fails mid-word ("mihi"+"laris"), so
        // this must never be touched, matching the Java CLI oracle's parse of "Aus
        // mihilaris bus" (specificEpithet="mihilaris", untouched, no warning).
        let mut c = ctx("x");
        let out = strip_mihi(&mut c, "Aus mihilaris bus".to_string());
        assert_eq!(out, "Aus mihilaris bus");
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn leading_mihi_with_no_preceding_whitespace_is_not_stripped_by_this_step_in_isolation() {
        // MIHI_TEST's loose `\bmihi\b` gate matches "mihi Aus bus" (mihi is present as a
        // whole word), but MIHI itself additionally requires a LEADING `\s+` before
        // "mihi" — at absolute string-start there is no preceding character at all, so
        // MIHI never matches here and the structural-equality guard (`after != before`)
        // correctly suppresses the warning. (In the FULL run() pipeline this exact input
        // is rewritten by the earlier-running `apply_missing_genus_placeholder`, step 4,
        // into "? mihi Aus bus" first — which DOES have leading whitespace before "mihi"
        // and so IS stripped, confirmed against the Java CLI oracle; this test isolates
        // step 36's own boundary requirement independent of that upstream interaction.)
        let mut c = ctx("x");
        let out = strip_mihi(&mut c, "mihi Aus bus".to_string());
        assert_eq!(out, "mihi Aus bus");
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn no_mihi_is_untouched() {
        let mut c = ctx("x");
        let out = strip_mihi(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.warnings.is_empty());
    }

    // ---- Step 37: normaliseAnon ----

    #[test]
    fn title_case_anon_is_normalised_to_lower_case_with_a_dot() {
        let mut c = ctx("x");
        let out = normalise_anon(&mut c, "Aus bus Anon.".to_string());
        assert_eq!(out, "Aus bus anon.");
    }

    #[test]
    fn bare_lower_case_anon_is_also_normalised() {
        let mut c = ctx("x");
        let out = normalise_anon(&mut c, "Aus bus anon".to_string());
        assert_eq!(out, "Aus bus anon.");
    }

    #[test]
    fn already_normalised_anon_is_left_alone() {
        // ANON_LOWER's negative lookahead `(?!\.)` excludes an "anon" already followed
        // by a dot, and ANON_UPPER requires the literal capital "Anon" — neither fires,
        // so this is idempotent.
        let mut c = ctx("x");
        let out = normalise_anon(&mut c, "Aus bus anon.".to_string());
        assert_eq!(out, "Aus bus anon.");
    }

    #[test]
    fn no_anon_keyword_is_untouched() {
        let mut c = ctx("x");
        let out = normalise_anon(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
    }

    // ---- Step 38: stripColonConceptReference ----

    #[test]
    fn colon_concept_reference_appends_to_taxonomic_note() {
        let mut c = ctx("x");
        let out = strip_colon_concept_reference(
            &mut c,
            "Vespa emarginata Linnaeus, 1758: Fabricius, 1793".to_string(),
        );
        assert_eq!(out, "Vespa emarginata Linnaeus, 1758");
        assert_eq!(c.name.taxonomic_note, Some("Fabricius, 1793".to_string()));
    }

    #[test]
    fn colon_concept_reference_appends_to_an_existing_note() {
        let mut c = ctx("x");
        c.name.taxonomic_note = Some("existing".to_string());
        let out = strip_colon_concept_reference(&mut c, "Aus bus: Fabricius, 1793".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(
            c.name.taxonomic_note,
            Some("existing Fabricius, 1793".to_string())
        );
    }

    #[test]
    fn sanctioning_author_colon_form_without_a_year_is_not_a_concept_reference() {
        // No ", YYYY" after the colon (a sanctioning-author citation, e.g. "Boletus
        // versicolor L. : Fr.") must NOT be captured here — spot-checked against the
        // Java CLI oracle: this form surfaces as `sanctioningAuthor`, a wholly different
        // mechanism, and StripAndStash leaves it untouched.
        let mut c = ctx("x");
        let out = strip_colon_concept_reference(
            &mut c,
            "Vespa emarginata Linnaeus, 1758 : Fr.".to_string(),
        );
        assert_eq!(out, "Vespa emarginata Linnaeus, 1758 : Fr.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    #[test]
    fn no_colon_is_untouched() {
        let mut c = ctx("x");
        let out = strip_colon_concept_reference(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    // ---- Shared helper: normaliseLeadingAuct ----

    #[test]
    fn normalise_leading_auct_lowercases_single_t_form() {
        assert_eq!(normalise_leading_auct("Auct. europ."), "auct. europ.");
    }

    #[test]
    fn normalise_leading_auct_lowercases_double_t_form() {
        assert_eq!(normalise_leading_auct("Auctt. europ."), "auctt. europ.");
    }

    #[test]
    fn normalise_leading_auct_leaves_all_caps_form_untouched() {
        // Both LEADING_AUCT/LEADING_AUCTT are case-sensitive against the EXACT literal
        // "Auct"/"Auctt" (capital A, lower rest) — an all-caps "AUCTT." matches neither.
        assert_eq!(normalise_leading_auct("AUCTT. europ."), "AUCTT. europ.");
    }

    #[test]
    fn normalise_leading_auct_leaves_already_lower_case_form_untouched() {
        assert_eq!(normalise_leading_auct("auctt. europ."), "auctt. europ.");
    }

    // ---- Step 39: stripBracketedTaxNote ----

    #[test]
    fn bracketed_auctt_note_appends_to_taxonomic_note() {
        let mut c = ctx("x");
        let out = strip_bracketed_tax_note(
            &mut c,
            "Eunoa bus Smith [auctt. misspelling for Eunoe]".to_string(),
        );
        assert_eq!(out, "Eunoa bus Smith");
        assert_eq!(
            c.name.taxonomic_note,
            Some("auctt. misspelling for Eunoe".to_string())
        );
    }

    #[test]
    fn bracketed_tax_note_lowercases_a_leading_title_case_auct() {
        let mut c = ctx("x");
        let out = strip_bracketed_tax_note(&mut c, "Aus bus [Auct. europ.]".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("auct. europ.".to_string()));
    }

    #[test]
    fn bracketed_tax_note_collapses_internal_whitespace_runs() {
        let mut c = ctx("x");
        let out = strip_bracketed_tax_note(&mut c, "Aus bus [sensu   Miller   1990]".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("sensu Miller 1990".to_string()));
    }

    #[test]
    fn bracketed_tax_note_appends_to_an_existing_note() {
        let mut c = ctx("x");
        c.name.taxonomic_note = Some("existing".to_string());
        let out = strip_bracketed_tax_note(&mut c, "Aus bus [non Foo]".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("existing non Foo".to_string()));
    }

    #[test]
    fn no_bracketed_tax_note_is_untouched() {
        let mut c = ctx("x");
        let out = strip_bracketed_tax_note(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    // ---- Step 40: stripParenTaxNote ----

    #[test]
    fn paren_non_homonym_citation_appends_to_taxonomic_note() {
        let mut c = ctx("x");
        let out = strip_paren_tax_note(&mut c, "Aus bus Smith (non Foo, 1850)".to_string());
        assert_eq!(out, "Aus bus Smith");
        assert_eq!(c.name.taxonomic_note, Some("non Foo, 1850".to_string()));
    }

    #[test]
    fn paren_nec_and_not_variants_are_also_captured() {
        let mut c = ctx("x");
        let out = strip_paren_tax_note(&mut c, "Aus bus (nec Jones, 1900)".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("nec Jones, 1900".to_string()));
    }

    #[test]
    fn paren_tax_note_appends_to_an_existing_note() {
        let mut c = ctx("x");
        c.name.taxonomic_note = Some("existing".to_string());
        let out = strip_paren_tax_note(&mut c, "Aus bus (non Foo, 1850)".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(
            c.name.taxonomic_note,
            Some("existing non Foo, 1850".to_string())
        );
    }

    #[test]
    fn no_paren_tax_note_is_untouched() {
        let mut c = ctx("x");
        let out = strip_paren_tax_note(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    // ---- Step 41: stripSensuLatoRemainder ----

    #[test]
    fn sensu_lato_marker_with_trailing_junk_appends_note_and_stashes_unparsed() {
        let mut c = ctx("x");
        let out = strip_sensu_lato_remainder(
            &mut c,
            "Asplenium trichomanes L. s.lat. - Asplen trich".to_string(),
        );
        assert_eq!(out, "Asplenium trichomanes L.");
        assert_eq!(c.name.taxonomic_note, Some("s.lat.".to_string()));
        assert_eq!(c.pending_unparsed, Some("- Asplen trich".to_string()));
    }

    #[test]
    fn sensu_lato_remainder_appends_to_an_existing_note() {
        let mut c = ctx("x");
        c.name.taxonomic_note = Some("existing".to_string());
        let out = strip_sensu_lato_remainder(&mut c, "Aus bus s.str. junk here".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("existing s.str.".to_string()));
    }

    #[test]
    fn uppercase_author_initials_are_not_mistaken_for_a_sensu_lato_marker() {
        let mut c = ctx("x");
        let out = strip_sensu_lato_remainder(&mut c, "Aus bus Mill. S.L. Schultes".to_string());
        assert_eq!(out, "Aus bus Mill. S.L. Schultes");
        assert_eq!(c.name.taxonomic_note, None);
    }

    #[test]
    fn bare_trailing_sensu_lato_with_no_junk_is_not_matched_here() {
        // SENSU_LATO_REMAINDER requires a MANDATORY non-empty trailing remainder after
        // the marker — a bare trailing "s.l." with nothing following is left for
        // `strip_tax_note` (step 43) instead.
        let mut c = ctx("x");
        let out = strip_sensu_lato_remainder(&mut c, "Aus bus s.l.".to_string());
        assert_eq!(out, "Aus bus s.l.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    // ---- Step 42: stripSensuStrictoSS ----

    #[test]
    fn trailing_ss_with_no_junk_appends_literal_note_and_stashes_nothing() {
        let mut c = ctx("x");
        let out = strip_sensu_stricto_ss(&mut c, "Aus bus s.s.".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("s.s.".to_string()));
        assert_eq!(c.pending_unparsed, None);
    }

    #[test]
    fn trailing_ss_with_junk_appends_note_and_stashes_the_trimmed_junk() {
        let mut c = ctx("x");
        let out = strip_sensu_stricto_ss(&mut c, "Aus bus s.s. extra text here".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("s.s.".to_string()));
        assert_eq!(c.pending_unparsed, Some("extra text here".to_string()));
    }

    #[test]
    fn sensu_stricto_ss_appends_to_an_existing_note() {
        let mut c = ctx("x");
        c.name.taxonomic_note = Some("existing".to_string());
        let out = strip_sensu_stricto_ss(&mut c, "Aus bus s.s.".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("existing s.s.".to_string()));
    }

    #[test]
    fn no_sensu_stricto_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_sensu_stricto_ss(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.taxonomic_note, None);
        assert_eq!(c.pending_unparsed, None);
    }

    // ---- Step 43: stripTaxNote ----

    #[test]
    fn emend_with_a_dot_overwrites_taxonomic_note() {
        let mut c = ctx("x");
        let out = strip_tax_note(
            &mut c,
            "Chlorobium phaeobacteroides Pfennig, 1968 emend. Imhoff, 2003".to_string(),
        );
        assert_eq!(out, "Chlorobium phaeobacteroides Pfennig, 1968");
        assert_eq!(
            c.name.taxonomic_note,
            Some("emend. Imhoff, 2003".to_string())
        );
    }

    #[test]
    fn emend_without_a_dot_is_also_matched() {
        let mut c = ctx("x");
        let out = strip_tax_note(
            &mut c,
            "Chlorobium phaeobacteroides Pfennig, 1968 emend Imhoff, 2003".to_string(),
        );
        assert_eq!(out, "Chlorobium phaeobacteroides Pfennig, 1968");
        assert_eq!(
            c.name.taxonomic_note,
            Some("emend Imhoff, 2003".to_string())
        );
    }

    #[test]
    fn fide_keyword_is_captured() {
        let mut c = ctx("x");
        let out = strip_tax_note(
            &mut c,
            "Eulima excellens Verkrüzen fide Paetel, 1887".to_string(),
        );
        assert_eq!(out, "Eulima excellens Verkrüzen");
        assert_eq!(c.name.taxonomic_note, Some("fide Paetel, 1887".to_string()));
    }

    #[test]
    fn nec_keyword_captures_a_trailing_parenthesised_citation() {
        let mut c = ctx("x");
        let out = strip_tax_note(
            &mut c,
            "Procamallanus (Spirocamallanus) soodi Lakshmi & Kumari, 2001 nec (Gupta & Masood, 1988)"
                .to_string(),
        );
        assert_eq!(
            out,
            "Procamallanus (Spirocamallanus) soodi Lakshmi & Kumari, 2001"
        );
        assert_eq!(
            c.name.taxonomic_note,
            Some("nec (Gupta & Masood, 1988)".to_string())
        );
    }

    #[test]
    fn non_keyword_is_captured() {
        let mut c = ctx("x");
        let out = strip_tax_note(
            &mut c,
            "Membranipora minuscula Canu, 1911 non Hincks, 1882".to_string(),
        );
        assert_eq!(out, "Membranipora minuscula Canu, 1911");
        assert_eq!(c.name.taxonomic_note, Some("non Hincks, 1882".to_string()));
    }

    #[test]
    fn bare_trailing_auct_is_captured_and_lower_cased() {
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus auct.".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("auct.".to_string()));
    }

    #[test]
    fn title_case_auct_and_auctt_are_lower_cased() {
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus Auct.".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("auct.".to_string()));

        let mut c2 = ctx("x");
        let out2 = strip_tax_note(&mut c2, "Aus bus Auctt.".to_string());
        assert_eq!(out2, "Aus bus");
        assert_eq!(c2.name.taxonomic_note, Some("auctt.".to_string()));
    }

    #[test]
    fn lower_case_sensu_lato_marker_is_matched_case_sensitively() {
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus s.l.".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("s.l.".to_string()));
    }

    #[test]
    fn uppercase_author_initials_do_not_match_the_sensu_lato_branch() {
        // The inline `(?-i:…)` case-sensitive carve-out means "S.L." (capital, author
        // initials) is never mistaken for the lower-case sensu-lato marker — spot-checked
        // against the Java CLI oracle: "Aus bus Mill. S.L." ends up with the initials
        // folded into the author string (authors=["Mill.S.L."]), no taxonomicNote at all.
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus Mill. S.L.".to_string());
        assert_eq!(out, "Aus bus Mill. S.L.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    #[test]
    fn initial_dot_space_collapses_a_bare_initial_before_a_lowercase_word() {
        // group 2 of INITIAL_DOT_SPACE requires an ALL-LOWERCASE word (>= 4 letters) —
        // spot-checked against the Java CLI oracle: "non F. europaeus" collapses the gap
        // ("F. europaeus" -> "F.europaeus") because "europaeus" is all lower-case.
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus non F. europaeus".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("non F.europaeus".to_string()));
    }

    #[test]
    fn initial_dot_space_does_not_collapse_before_a_capitalised_surname() {
        // Conversely a capitalised surname like "Schmidt" does NOT satisfy `[\p{Ll}]`
        // (lower-case only) as the word after the dot, so the space survives — spot-
        // checked against the Java CLI oracle: "sensu F. Schmidt" keeps its space.
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus sensu F. Schmidt".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("sensu F. Schmidt".to_string()));
    }

    #[test]
    fn multi_letter_abbreviations_keep_their_space() {
        // INITIAL_DOT_SPACE only collapses a SINGLE capital letter before the dot (a
        // genuine author initial) — "ss." (two letters) must keep its trailing space so
        // abbreviated taxonomic keywords render verbatim, per the Java source's own
        // comment on `stripTaxNote`.
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus ss. auct. europ.".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("ss. auct. europ.".to_string()));
    }

    #[test]
    fn sec_according_to_and_excl_alternatives_are_all_matched() {
        let mut c1 = ctx("x");
        assert_eq!(
            strip_tax_note(&mut c1, "Aus bus sec. Smith 1990".to_string()),
            "Aus bus"
        );
        assert_eq!(c1.name.taxonomic_note, Some("sec. Smith 1990".to_string()));

        let mut c2 = ctx("x");
        assert_eq!(
            strip_tax_note(&mut c2, "Aus bus according to Smith".to_string()),
            "Aus bus"
        );
        assert_eq!(
            c2.name.taxonomic_note,
            Some("according to Smith".to_string())
        );

        let mut c3 = ctx("x");
        assert_eq!(
            strip_tax_note(&mut c3, "Aus bus excl. var. minor".to_string()),
            "Aus bus"
        );
        assert_eq!(c3.name.taxonomic_note, Some("excl. var. minor".to_string()));
    }

    #[test]
    fn prepends_to_an_existing_note() {
        // The LAST of the six taxonomic-note steps: a note steps 38-43 already took came from
        // further right, so this one goes in front of it. Java overwrote it instead.
        let mut c = ctx("x");
        c.name.taxonomic_note = Some("existing".to_string());
        let out = strip_tax_note(&mut c, "Aus bus sensu Miller".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(
            c.name.taxonomic_note,
            Some("sensu Miller existing".to_string())
        );
    }

    #[test]
    fn multiple_dangling_commas_before_the_match_are_all_stripped() {
        // A single dangling comma right before the keyword is consumed by TAX_NOTE's own
        // leading `,?`; a SECOND comma (e.g. a doubled ",,") is left over and must be
        // peeled off by the trailing `while (s.endsWith(","))` loop — spot-checked
        // against the Java CLI oracle: "Aus bus,, sensu Miller" -> taxonomicNote "sensu
        // Miller" with a clean "Aus bus" genus/species (no comma artefacts survive).
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus,, sensu Miller".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("sensu Miller".to_string()));
    }

    #[test]
    fn captured_text_case_is_preserved_verbatim_except_for_the_auct_normalisation() {
        // TAX_NOTE's `(?i)` only affects MATCHING, not the captured text itself — spot-
        // checked against the Java CLI oracle: "Aus bus SENSU Smith" keeps "SENSU"
        // upper-case in the note (only a leading "Auct"/"Auctt" gets normalised).
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Aus bus SENSU Smith".to_string());
        assert_eq!(out, "Aus bus");
        assert_eq!(c.name.taxonomic_note, Some("SENSU Smith".to_string()));
    }

    #[test]
    fn no_tax_note_keyword_is_untouched() {
        let mut c = ctx("x");
        let out = strip_tax_note(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.taxonomic_note, None);
    }

    // ---- Step 44: stripAggregateSuffix ----

    #[test]
    fn agg_suffix_sets_aggregate_and_strips_the_marker() {
        let mut c = ctx("x");
        let out = strip_aggregate_suffix(&mut c, "Achillea millefolium agg.".to_string());
        assert_eq!(out, "Achillea millefolium");
        assert!(c.aggregate);
    }

    #[test]
    fn species_group_suffix_is_also_recognised() {
        let mut c = ctx("x");
        let out = strip_aggregate_suffix(&mut c, "Achillea millefolium species group".to_string());
        assert_eq!(out, "Achillea millefolium");
        assert!(c.aggregate);
    }

    #[test]
    fn hyphenated_group_suffix_is_also_recognised() {
        let mut c = ctx("x");
        let out = strip_aggregate_suffix(&mut c, "Achillea millefolium-group".to_string());
        assert_eq!(out, "Achillea millefolium");
        assert!(c.aggregate);
    }

    #[test]
    fn no_aggregate_suffix_is_untouched() {
        let mut c = ctx("x");
        let out = strip_aggregate_suffix(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.aggregate);
    }

    // ---- Step 45: stripPublishedPage ----
    // Every case below spot-checked against the Java CLI oracle via the full parse pipeline
    // (the field values StripAndStash alone contributes match one-for-one).

    #[test]
    fn published_page_colon_space_digits_is_stashed() {
        let mut c = ctx("x");
        let out = strip_published_page(
            &mut c,
            "Anolis marmoratus girafus LAZELL 1964: 377".to_string(),
        );
        assert_eq!(out, "Anolis marmoratus girafus LAZELL 1964");
        assert_eq!(c.name.published_in_page, Some("377".to_string()));
    }

    #[test]
    fn published_page_glued_colon_is_also_recognised() {
        let mut c = ctx("x");
        let out = strip_published_page(
            &mut c,
            "Recilia truncatus Dash & Viraktamath, 1998a:29".to_string(),
        );
        assert_eq!(out, "Recilia truncatus Dash & Viraktamath, 1998a");
        assert_eq!(c.name.published_in_page, Some("29".to_string()));
    }

    #[test]
    fn published_page_extra_spaced_colon_is_also_recognised() {
        let mut c = ctx("x");
        let out = strip_published_page(
            &mut c,
            "Recilia truncatus Dash & Viraktamath, 1998a : 29".to_string(),
        );
        assert_eq!(out, "Recilia truncatus Dash & Viraktamath, 1998a");
        assert_eq!(c.name.published_in_page, Some("29".to_string()));
    }

    #[test]
    fn published_page_range_with_en_dash_is_kept_verbatim() {
        let mut c = ctx("x");
        let out = strip_published_page(&mut c, "Foo bar Author, 1900: 12\u{2013}18".to_string());
        assert_eq!(out, "Foo bar Author, 1900");
        assert_eq!(c.name.published_in_page, Some("12\u{2013}18".to_string()));
    }

    #[test]
    fn published_page_with_p_dot_after_a_year() {
        let mut c = ctx("x");
        let out = strip_published_page(&mut c, "Aus bus Girault 1913, p.244".to_string());
        assert_eq!(out, "Aus bus Girault 1913");
        assert_eq!(c.name.published_in_page, Some("244".to_string()));
        let mut c = ctx("x");
        let out = strip_published_page(&mut c, "Aus bus Smith p. 44".to_string());
        assert_eq!(out, "Aus bus Smith p. 44");
        assert_eq!(c.name.published_in_page, None);
    }

    #[test]
    fn page_in_brackets_is_dropped_or_the_page_by_what_the_brackets_hold() {
        let mut c = ctx("x");
        let out = strip_published_page(&mut c, "Aus bus (McMurrich 1889, p. 111)".to_string());
        assert_eq!(out, "Aus bus (McMurrich 1889)");
        assert_eq!(c.name.published_in_page, None);
        let mut c = ctx("x");
        let out = strip_published_page(&mut c, "Aus bus Hyl. (1943 p. 155)".to_string());
        assert_eq!(out, "Aus bus Hyl. (1943)");
        assert_eq!(c.name.published_in_page, Some("155".to_string()));
    }

    #[test]
    fn no_published_page_is_untouched() {
        let mut c = ctx("x");
        let out = strip_published_page(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.published_in_page, None);
    }

    // ---- Step 46: stripInPress ----

    #[test]
    fn documented_example_in_press_sets_manuscript_and_appends_nomenclatural_note() {
        let mut c = ctx("x");
        let out = strip_in_press(&mut c, "Abies alba Mill. in press".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, Some("in press".to_string()));
    }

    #[test]
    fn in_press_is_case_insensitive_and_always_stashes_the_lowercase_literal() {
        let mut c = ctx("x");
        let out = strip_in_press(&mut c, "Abies alba Mill. In Press.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, Some("in press".to_string()));
    }

    #[test]
    fn in_press_appends_to_an_existing_nomenclatural_note() {
        let mut c = ctx("x");
        c.name.nomenclatural_note = Some("nom. illeg.".to_string());
        let out = strip_in_press(&mut c, "Abies alba Mill. in press".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("nom. illeg. in press".to_string())
        );
    }

    #[test]
    fn no_in_press_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_in_press(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, None);
    }

    // ---- Step 47: stripInAuthorInParens ----

    #[test]
    fn in_author_in_parens_moves_the_publication_year_onto_a_yearless_basionym() {
        let mut c = ctx("x");
        let out = strip_in_author_in_parens(
            &mut c,
            "Hypsicera femoralis (Geoffroy in Fourcroy, 1785)".to_string(),
        );
        assert_eq!(out, "Hypsicera femoralis (Geoffroy, 1785)");
        assert_eq!(c.name.published_in, Some("Fourcroy, 1785".to_string()));
        assert_eq!(c.name.published_in_year, Some(1785));
    }

    #[test]
    fn in_author_in_parens_apud_variant_is_also_recognised() {
        let mut c = ctx("x");
        let out =
            strip_in_author_in_parens(&mut c, "Foo bar (Smith apud Jones, 1900) Mill.".to_string());
        assert_eq!(out, "Foo bar (Smith, 1900) Mill.");
        assert_eq!(c.name.published_in, Some("Jones, 1900".to_string()));
    }

    #[test]
    fn in_author_in_parens_does_not_double_up_a_year_the_basionym_already_has() {
        let mut c = ctx("x");
        let out =
            strip_in_author_in_parens(&mut c, "Foo bar (Smith, 1780 in Jones, 1900)".to_string());
        assert_eq!(out, "Foo bar (Smith, 1780)");
        assert_eq!(c.name.published_in, Some("Jones, 1900".to_string()));
    }

    #[test]
    fn in_author_in_parens_appends_to_an_existing_published_in() {
        let mut c = ctx("x");
        c.name.set_published_in("Earlier ref, 1700");
        let out = strip_in_author_in_parens(
            &mut c,
            "Hypsicera femoralis (Geoffroy in Fourcroy, 1785)".to_string(),
        );
        assert_eq!(out, "Hypsicera femoralis (Geoffroy, 1785)");
        assert_eq!(
            c.name.published_in,
            Some("Earlier ref, 1700 Fourcroy, 1785".to_string())
        );
        assert_eq!(
            c.name.published_in_year,
            Some(1785),
            "the year must be re-derived from the full COMBINED publishedIn string"
        );
    }

    #[test]
    fn plain_parenthesised_basionym_without_in_author_is_untouched() {
        let mut c = ctx("x");
        let out =
            strip_in_author_in_parens(&mut c, "Hypsicera femoralis (Geoffroy, 1785)".to_string());
        assert_eq!(out, "Hypsicera femoralis (Geoffroy, 1785)");
        assert_eq!(c.name.published_in, None);
    }

    // ---- Step 48: stripInAuthorCitation ----

    #[test]
    fn documented_example_busk_in_chimonides_sets_published_in_and_year() {
        let mut c = ctx("x");
        let out = strip_in_author_citation(&mut c, "Busk in Chimonides, 1987".to_string());
        assert_eq!(out, "Busk");
        assert_eq!(c.name.published_in, Some("Chimonides, 1987".to_string()));
        assert_eq!(c.name.published_in_year, Some(1987));
        assert_eq!(c.pending_year, Some("1987".to_string()));
        assert!(c.pending_year_from_publication);
    }

    #[test]
    fn apud_variant_is_also_recognised() {
        let mut c = ctx("x");
        let out = strip_in_author_citation(&mut c, "Small apud Britton & Wilson".to_string());
        assert_eq!(out, "Small");
        assert_eq!(c.name.published_in, Some("Britton & Wilson".to_string()));
    }

    #[test]
    fn trailing_sentence_period_after_closing_paren_is_dropped() {
        let mut c = ctx("x");
        let out =
            strip_in_author_citation(&mut c, "Foo bar Author in Kirchner (1988).".to_string());
        assert_eq!(out, "Foo bar Author");
        assert_eq!(c.name.published_in, Some("Kirchner (1988)".to_string()));
    }

    #[test]
    fn period_after_an_author_abbreviation_is_kept_not_dropped() {
        let mut c = ctx("x");
        let out = strip_in_author_citation(
            &mut c,
            "Papillaria  fuscescens (Hook.) Jaeg. fo. gracilis Card. in Fleisch.".to_string(),
        );
        assert_eq!(
            out,
            "Papillaria  fuscescens (Hook.) Jaeg. fo. gracilis Card."
        );
        assert_eq!(c.name.published_in, Some("Fleisch.".to_string()));
    }

    #[test]
    fn paren_year_takes_precedence_for_pending_year_while_published_in_year_takes_the_last_match() {
        // publishedInYear and pending_year are DISTINCT extractions (see IN_AUTHOR_PAREN_YEAR/
        // IN_AUTHOR_YEAR's doc comments): the former is set_published_in's own "last
        // year-shaped match in the combined string" rule, the latter is
        // set_pending_publication_year's "parenthesised year tried first" rule. Oracle-verified
        // this input yields publishedInYear=1990 but a combinationAuthorship year of 1988 (the
        // pending_year, applied by the Pipeline stage).
        let mut c = ctx("x");
        let out = strip_in_author_citation(
            &mut c,
            "Foo bar Author in Kirchner (1988), 1990".to_string(),
        );
        assert_eq!(out, "Foo bar Author");
        assert_eq!(
            c.name.published_in,
            Some("Kirchner (1988), 1990".to_string())
        );
        assert_eq!(c.name.published_in_year, Some(1990));
        assert_eq!(
            c.pending_year,
            Some("1988".to_string()),
            "the parenthesised year must win over the trailing bare year for pending_year"
        );
    }

    #[test]
    fn no_in_author_tail_is_untouched() {
        let mut c = ctx("x");
        let out = strip_in_author_citation(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.published_in, None);
        assert_eq!(c.pending_year, None);
    }

    #[test]
    fn lowercase_word_after_in_is_not_mistaken_for_an_author() {
        // "in obscurity" — the word after "in"/"apud" must start with an uppercase letter;
        // oracle-verified this whole string survives untouched into the raw authorship text.
        let mut c = ctx("x");
        let out = strip_in_author_citation(&mut c, "Foo bar Smith in obscurity".to_string());
        assert_eq!(out, "Foo bar Smith in obscurity");
        assert_eq!(c.name.published_in, None);
    }

    // ---- Step 49: stripIpniCitation ----

    #[test]
    fn documented_ipni_example_sets_published_in_and_year() {
        let mut c = ctx("x");
        let out = strip_ipni_citation(
            &mut c,
            "Foo bar Kirchn., Annals and Magazine of Natural History (1988).".to_string(),
        );
        assert_eq!(out, "Foo bar Kirchn.");
        assert_eq!(
            c.name.published_in,
            Some("Annals and Magazine of Natural History (1988)".to_string())
        );
        assert_eq!(c.name.published_in_year, Some(1988));
        assert_eq!(c.pending_year, Some("1988".to_string()));
    }

    #[test]
    fn embedded_nom_illeg_note_is_extracted_and_the_reference_is_resquished() {
        let mut c = ctx("x");
        let out = strip_ipni_citation(
            &mut c,
            "Foo bar Kirchn., Taxon nom. illeg. (1988).".to_string(),
        );
        assert_eq!(out, "Foo bar Kirchn.");
        assert_eq!(c.name.nomenclatural_note, Some("nom. illeg.".to_string()));
        assert_eq!(c.name.published_in, Some("Taxon (1988)".to_string()));
    }

    #[test]
    fn embedded_pro_syn_note_with_in_obs_prefix_is_extracted() {
        let mut c = ctx("x");
        let out = strip_ipni_citation(
            &mut c,
            "Foo bar Kirchn., Taxon in obs., pro syn. (1988).".to_string(),
        );
        assert_eq!(out, "Foo bar Kirchn.");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("in obs., pro syn.".to_string())
        );
        assert_eq!(c.name.published_in, Some("Taxon (1988)".to_string()));
    }

    #[test]
    fn embedded_comb_nov_note_is_extracted() {
        let mut c = ctx("x");
        let out = strip_ipni_citation(
            &mut c,
            "Foo bar Kirchn., Taxon comb. nov. (1988).".to_string(),
        );
        assert_eq!(out, "Foo bar Kirchn.");
        assert_eq!(c.name.nomenclatural_note, Some("comb. nov.".to_string()));
        assert_eq!(c.name.published_in, Some("Taxon (1988)".to_string()));
    }

    #[test]
    fn ipni_appends_the_embedded_note_to_an_existing_nomenclatural_note() {
        let mut c = ctx("x");
        c.name.nomenclatural_note = Some("earlier note".to_string());
        let out = strip_ipni_citation(
            &mut c,
            "Foo bar Kirchn., Taxon nom. illeg. (1988).".to_string(),
        );
        assert_eq!(out, "Foo bar Kirchn.");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("earlier note nom. illeg.".to_string())
        );
    }

    #[test]
    fn ipni_overwrites_rather_than_appends_an_existing_published_in() {
        let mut c = ctx("x");
        c.name.set_published_in("Stale ref, 1700");
        let out = strip_ipni_citation(
            &mut c,
            "Foo bar Kirchn., Annals and Magazine of Natural History (1988).".to_string(),
        );
        assert_eq!(out, "Foo bar Kirchn.");
        assert_eq!(
            c.name.published_in,
            Some("Annals and Magazine of Natural History (1988)".to_string()),
            "stripIpniCitation calls the plain setPublishedIn — it must OVERWRITE, not append"
        );
    }

    #[test]
    fn no_ipni_citation_is_untouched() {
        let mut c = ctx("x");
        let out = strip_ipni_citation(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.published_in, None);
    }

    // ---- Step 50: stripPeriodSeparatedReference ----

    #[test]
    fn clean_year_reference_overwrites_published_in_and_propagates_the_year() {
        let mut c = ctx("x");
        let out = strip_period_separated_reference(
            &mut c,
            "Foo bar Smith. Annals of Botany 1988".to_string(),
        );
        assert_eq!(out, "Foo bar Smith");
        assert_eq!(
            c.name.published_in,
            Some("Annals of Botany 1988".to_string())
        );
        assert_eq!(c.name.published_in_year, Some(1988));
        assert_eq!(c.pending_year, Some("1988".to_string()));
        assert!(!c
            .name
            .warnings
            .contains(&warnings::NOMENCLATURAL_REFERENCE.to_string()));
    }

    #[test]
    fn page_range_reference_flags_nomenclatural_reference_and_does_not_propagate_the_year() {
        // Oracle-verified: the reference must ALSO contain a connector word ("of" here) —
        // "Zootaxa 4759: 1658-1662" alone (no connector) never matches PERIOD_SEPARATED_
        // REFERENCE at all, since the pattern's trailing `\s+(?:of|in|...)#\s+.*` suffix is
        // mandatory, not optional.
        let mut c = ctx("x");
        let out = strip_period_separated_reference(
            &mut c,
            "Foo bar Smith. Annals of Zootaxa 1658-1662, 1988".to_string(),
        );
        assert_eq!(out, "Foo bar Smith");
        assert_eq!(
            c.name.published_in,
            Some("Annals of Zootaxa 1658-1662, 1988".to_string())
        );
        assert_eq!(c.name.published_in_year, Some(1988));
        assert!(c
            .name
            .warnings
            .contains(&warnings::NOMENCLATURAL_REFERENCE.to_string()));
        assert_eq!(
            c.pending_year, None,
            "a page-range reference must NOT propagate a pending year"
        );
    }

    #[test]
    fn author_particle_list_is_not_mistaken_for_a_reference() {
        // "Yin, Z.W. de Beer & Wingf." — a comma (not a period) follows "Yin", so this never
        // reaches PERIOD_SEPARATED_REFERENCE's leading `[\p{Lu}][\p{L}]{2,}\.` anchor at all;
        // oracle-verified the whole string survives into the raw (if mangled) authorship text.
        let mut c = ctx("x");
        let out = strip_period_separated_reference(
            &mut c,
            "Foo bar Yin, Z.W. de Beer & Wingf. Mycologia 2004".to_string(),
        );
        assert_eq!(out, "Foo bar Yin, Z.W. de Beer & Wingf. Mycologia 2004");
        assert_eq!(c.name.published_in, None);
    }

    #[test]
    fn no_period_separated_reference_is_untouched() {
        let mut c = ctx("x");
        let out = strip_period_separated_reference(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.published_in, None);
    }

    #[test]
    fn period_separated_reference_stays_linear_on_a_long_connector_free_run() {
        // PERIOD_SEPARATED_REFERENCE runs on fancy_regex (backtracking). A long run of
        // capitalised "words" after "Smith. " with NO connector word anywhere (so the
        // pattern's mandatory trailing `\s+(?:of|in|...)\s+.*` suffix never matches) forces
        // the filler `*+` group to consume the whole run and then fail the suffix. This is a
        // LINEARITY guard, not proof of an averted cliff: as the static's doc NOTE explains
        // and a scratch-crate spike measured directly, this pattern's `\s+ <word>` filler
        // makes every partition unambiguous, so plain greedy `*` is ALSO linear here (~735µs
        // vs `*+`'s ~735µs on a 640-word run) — unlike NOM_NOTE, where the possessive is
        // genuinely load-bearing. The `*+` is kept for faithfulness + defence-in-depth; this
        // test simply pins that the step stays fast regardless of run length.
        let mut c = ctx("x");
        let mut input = "Foo bar Smith.".to_string();
        for i in 0..60 {
            input.push_str(&format!(" Wordxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx{i}"));
        }
        let start = std::time::Instant::now();
        let out = strip_period_separated_reference(&mut c, input.clone());
        let elapsed = start.elapsed();
        assert!(
            elapsed.as_millis() < 500,
            "strip_period_separated_reference took {elapsed:?} on a connector-free run"
        );
        // No connector word anywhere -> the pattern's mandatory suffix never matches, so the
        // string comes back untouched, same as any other non-matching input.
        assert_eq!(out, input);
        assert_eq!(c.name.published_in, None);
    }

    // ---- Step 51: stripCommaPrefixedReference ----

    #[test]
    fn documented_comma_prefixed_reference_overwrites_published_in_and_flags_the_warning() {
        let mut c = ctx("x");
        let out = strip_comma_prefixed_reference(
            &mut c,
            "Foo bar Smith, Journal of Botany 1988".to_string(),
        );
        assert_eq!(out, "Foo bar Smith");
        assert_eq!(
            c.name.published_in,
            Some("Journal of Botany 1988".to_string())
        );
        assert!(c
            .name
            .warnings
            .contains(&warnings::NOMENCLATURAL_REFERENCE.to_string()));
    }

    #[test]
    fn comma_prefixed_reference_does_not_propagate_a_pending_year() {
        let mut c = ctx("x");
        strip_comma_prefixed_reference(&mut c, "Foo bar Smith, Journal of Botany 1988".to_string());
        assert_eq!(
            c.pending_year, None,
            "a comma-prefixed reference's year must never be propagated onto the authorship"
        );
    }

    #[test]
    fn comma_prefixed_reference_overwrites_rather_than_appends_an_existing_published_in() {
        let mut c = ctx("x");
        c.name.set_published_in("Stale ref, 1700");
        let out = strip_comma_prefixed_reference(
            &mut c,
            "Foo bar Miller & Jones, Annals and Magazine of Natural History (1988)".to_string(),
        );
        assert_eq!(out, "Foo bar Miller & Jones");
        assert_eq!(
            c.name.published_in,
            Some("Annals and Magazine of Natural History (1988)".to_string())
        );
    }

    #[test]
    fn author_particle_list_is_not_mistaken_for_a_comma_prefixed_reference_either() {
        // Same negative example as step 50's sibling test — "Z.W." can't open the captured
        // reference title (fails `[\p{Lu}][\p{Ll}]{2,}`), so this is never mistaken for a ref
        // by this step either.
        let mut c = ctx("x");
        let out = strip_comma_prefixed_reference(
            &mut c,
            "Foo bar Yin, Z.W. de Beer & Wingf. Mycologia 2004".to_string(),
        );
        assert_eq!(out, "Foo bar Yin, Z.W. de Beer & Wingf. Mycologia 2004");
        assert_eq!(c.name.published_in, None);
    }

    #[test]
    fn no_comma_prefixed_reference_is_untouched() {
        let mut c = ctx("x");
        let out = strip_comma_prefixed_reference(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.published_in, None);
        assert!(c.name.warnings.is_empty());
    }

    #[test]
    fn comma_prefixed_reference_does_not_redos_on_a_long_connector_free_run() {
        // COMMA_PREFIXED_REFERENCE runs on the plain `regex` crate (automaton-based, no
        // backtracking at all), so — unlike step 50's fancy_regex-based sibling — there is no
        // possessive quantifier to preserve and no ReDoS failure mode to guard against. Same
        // pathological input shape as step 50's regression test, so a future reader can see
        // both engines were checked, not just assumed.
        let mut c = ctx("x");
        let mut input = "Foo bar Smith,".to_string();
        for i in 0..300 {
            input.push_str(&format!(" Wordxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx{i}"));
        }
        let start = std::time::Instant::now();
        let out = strip_comma_prefixed_reference(&mut c, input.clone());
        let elapsed = start.elapsed();
        assert!(
            elapsed.as_millis() < 200,
            "strip_comma_prefixed_reference took {elapsed:?} on a connector-free run"
        );
        assert_eq!(out, input);
    }

    // ---- Step 52: stripManuscriptMarker ----

    #[test]
    fn trailing_ms_marker_sets_manuscript_and_appends_the_lowercased_tag() {
        let mut c = ctx("x");
        let out = strip_manuscript_marker(&mut c, "Acacia bicolor Bojer ms.".to_string());
        assert_eq!(out, "Acacia bicolor Bojer");
        assert!(c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, Some("ms.".to_string()));
    }

    #[test]
    fn ined_marker_with_leading_comma_is_also_recognised() {
        let mut c = ctx("x");
        let out = strip_manuscript_marker(&mut c, "Foo bar Author, ined.".to_string());
        assert_eq!(out, "Foo bar Author");
        assert!(c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, Some("ined.".to_string()));
    }

    #[test]
    fn unpublished_and_msc_markers_are_also_recognised() {
        let mut c1 = ctx("x");
        let out1 = strip_manuscript_marker(&mut c1, "Foo bar Author unpublished".to_string());
        assert_eq!(out1, "Foo bar Author");
        assert_eq!(c1.name.nomenclatural_note, Some("unpublished".to_string()));

        let mut c2 = ctx("x");
        let out2 = strip_manuscript_marker(&mut c2, "Foo bar Author msc".to_string());
        assert_eq!(out2, "Foo bar Author");
        assert_eq!(c2.name.nomenclatural_note, Some("msc".to_string()));
    }

    #[test]
    fn marker_case_is_lowercased_in_the_stashed_tag() {
        let mut c = ctx("x");
        let out = strip_manuscript_marker(&mut c, "Foo bar Author MS.".to_string());
        assert_eq!(out, "Foo bar Author");
        assert_eq!(c.name.nomenclatural_note, Some("ms.".to_string()));
    }

    #[test]
    fn manuscript_marker_appends_to_an_existing_nomenclatural_note() {
        let mut c = ctx("x");
        c.name.nomenclatural_note = Some("earlier note".to_string());
        let out = strip_manuscript_marker(&mut c, "Foo bar Author ms.".to_string());
        assert_eq!(out, "Foo bar Author");
        assert_eq!(
            c.name.nomenclatural_note,
            Some("earlier note ms.".to_string())
        );
    }

    #[test]
    fn manuscript_marker_after_in_author_strip_still_matches() {
        // "Busk ms in Chimonides, 1987" — in the real pipeline, strip_in_author_citation
        // (step 48) already consumed " in Chimonides, 1987" before this step runs, leaving
        // "Busk ms" for this step alone to finish (see the full-run test below).
        let mut c = ctx("x");
        let out = strip_manuscript_marker(&mut c, "Busk ms".to_string());
        assert_eq!(out, "Busk");
        assert!(c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, Some("ms".to_string()));
    }

    #[test]
    fn no_manuscript_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_manuscript_marker(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert!(!c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, None);
    }

    // ---- Batch 2d cross-step interaction (full `run()`) ----

    #[test]
    fn full_run_reads_a_manuscript_name_published_in_another_work_as_ex() {
        // "Busk ms in Chimonides, 1987": Busk's manuscript name, published by Chimonides — no
        // in-citation, no manuscript flag, but the ex citation the authorship parser reads
        // ("Carpenter MS, Dall"). Java (and Rust before #67) stripped the in-author tail first and
        // left "Busk ms" for the manuscript marker.
        let mut c = ctx("Aus bus Busk ms in Chimonides, 1987");
        run(&mut c);
        assert_eq!(c.working, "Aus bus Busk MS, Chimonides, 1987");
        assert!(!c.name.manuscript);
        assert_eq!(c.name.nomenclatural_note, None);
        assert_eq!(c.name.published_in, None);
    }

    // ---- Step 53: stripSupraRankPrefix ----

    #[test]
    fn bare_suprageneric_marker_pins_rank_and_strips_the_marker() {
        // Oracle-verified: "subtrib. Scolochloinae Soreng" -> rank=SUBTRIBE,
        // uninomial=Scolochloinae, authors=[Soreng].
        let mut c = ctx("x");
        let out = strip_supra_rank_prefix(&mut c, "subtrib. Scolochloinae Soreng".to_string());
        assert_eq!(out, "Scolochloinae Soreng");
        assert_eq!(c.name.rank, Rank::Subtribe);
    }

    #[test]
    fn family_prefixed_suprageneric_marker_strips_both_family_and_marker() {
        // Oracle-verified: "Poaceae subtrib. Scolochloinae Soreng" -> IDENTICAL parse to
        // the bare-marker form above (rank=SUBTRIBE, uninomial=Scolochloinae) — the
        // family prefix "Poaceae" is discarded entirely, not preserved anywhere.
        let mut c = ctx("x");
        let out =
            strip_supra_rank_prefix(&mut c, "Poaceae subtrib. Scolochloinae Soreng".to_string());
        assert_eq!(out, "Scolochloinae Soreng");
        assert_eq!(c.name.rank, Rank::Subtribe);
    }

    #[test]
    fn tribe_and_subfamily_markers_are_also_recognised() {
        // Oracle-verified: "trib. Triticeae Dumort." -> rank=TRIBE; "subfam. Pooideae" ->
        // rank=SUBFAMILY.
        let mut c1 = ctx("x");
        let out1 = strip_supra_rank_prefix(&mut c1, "trib. Triticeae Dumort.".to_string());
        assert_eq!(out1, "Triticeae Dumort.");
        assert_eq!(c1.name.rank, Rank::Tribe);

        let mut c2 = ctx("x");
        let out2 = strip_supra_rank_prefix(&mut c2, "subfam. Pooideae".to_string());
        assert_eq!(out2, "Pooideae");
        assert_eq!(c2.name.rank, Rank::Subfamily);
    }

    #[test]
    fn no_supra_rank_prefix_is_untouched() {
        let mut c = ctx("x");
        let out = strip_supra_rank_prefix(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.rank, Rank::Unranked);
    }

    // ---- Step 54: stripLeadingInfragenericMarker ----

    #[test]
    fn leading_infragen_marker_pins_rank_and_strips_the_marker() {
        // Oracle-verified: "subgen. Trematostoma Sacc." -> rank=SUBGENUS, no `code` key at
        // all in the wire output (Subgenus carries none — no backfill).
        let mut c = ctx("x");
        let out =
            strip_leading_infrageneric_marker(&mut c, "subgen. Trematostoma Sacc.".to_string());
        assert_eq!(out, "Trematostoma Sacc.");
        assert_eq!(c.name.rank, Rank::Subgenus);
        assert_eq!(c.name.code, None);
    }

    #[test]
    fn leading_infragen_marker_backfills_unset_code_from_the_ranks_own_code() {
        // Oracle-verified: "sect. Foo Bar" (no caller-supplied code) -> rank=SECTION_BOTANY,
        // code=BOTANICAL (backfilled — Subgenus above has no code, but SectionBotany does).
        let mut c = ctx("x");
        let out = strip_leading_infrageneric_marker(&mut c, "sect. Foo Bar".to_string());
        assert_eq!(out, "Foo Bar");
        assert_eq!(c.name.rank, Rank::SectionBotany);
        assert_eq!(c.name.code, Some(NomCode::Botanical));
    }

    #[test]
    fn leading_infragen_marker_no_trailing_dot_form_is_also_recognised() {
        // The marker's trailing dot is optional (`\.?`); "series" (no dot) must match too.
        let mut c = ctx("x");
        let out = strip_leading_infrageneric_marker(&mut c, "series Foo Bar".to_string());
        assert_eq!(out, "Foo Bar");
        assert_eq!(c.name.rank, Rank::SeriesBotany);
        assert_eq!(c.name.code, Some(NomCode::Botanical));
    }

    #[test]
    fn leading_infragen_marker_remaps_to_zoological_counterpart_under_zoological_code() {
        // Oracle-verified (via a ColDP TSV row with code=Zoological): "sect. Taeda" ->
        // rank=SECTION_ZOOLOGY (remapped from SECTION_BOTANY), not SECTION_BOTANY.
        let mut c = ParseContext::new("x".to_string(), None, None, Some(NomCode::Zoological));
        let out = strip_leading_infrageneric_marker(&mut c, "sect. Taeda".to_string());
        assert_eq!(out, "Taeda");
        assert_eq!(c.name.rank, Rank::SectionZoology);
        assert_eq!(c.name.code, Some(NomCode::Zoological));
    }

    #[test]
    fn leading_infragen_marker_subgenus_has_no_zoological_counterpart_to_remap_to() {
        // Oracle-verified (via a ColDP TSV row with code=Zoological): "subgen. Trematostoma
        // Sacc." -> rank stays SUBGENUS even under a caller-supplied ZOOLOGICAL code — Java's
        // BOT_TO_ZOOL map has no SUBGENUS entry, so `bot_to_zool` returns None and the rank
        // is left as-is (`r` unchanged, not remapped).
        let mut c = ParseContext::new("x".to_string(), None, None, Some(NomCode::Zoological));
        let out =
            strip_leading_infrageneric_marker(&mut c, "subgen. Trematostoma Sacc.".to_string());
        assert_eq!(out, "Trematostoma Sacc.");
        assert_eq!(c.name.rank, Rank::Subgenus);
    }

    #[test]
    fn leading_infragen_marker_does_not_overwrite_an_already_set_code() {
        // Java: `if (r.getCode() != null && ctx.name.getCode() == null)` — an existing
        // code (e.g. from an earlier step in the same run, such as strip_candidatus
        // setting BACTERIAL) must survive untouched, unlike step 53's unconditional rank
        // overwrite.
        let mut c = ctx("x");
        c.name.code = Some(NomCode::Bacterial);
        let out = strip_leading_infrageneric_marker(&mut c, "sect. Foo Bar".to_string());
        assert_eq!(out, "Foo Bar");
        assert_eq!(c.name.rank, Rank::SectionBotany, "rank is still pinned");
        assert_eq!(
            c.name.code,
            Some(NomCode::Bacterial),
            "a pre-existing code must not be overwritten"
        );
    }

    #[test]
    fn no_leading_infragen_marker_is_untouched() {
        let mut c = ctx("x");
        let out = strip_leading_infrageneric_marker(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.rank, Rank::Unranked);
        assert_eq!(c.name.code, None);
    }

    // ---- Step 55: stashPhraseName ----

    #[test]
    fn phrase_name_bare_genus_with_species_marker_sets_phrase_but_leaves_rank_untouched() {
        // "Prostanthera sp. Somersbey (B.J.Conn 4024)" -> phrase="sp. Somersbey (B.J.Conn
        // 4024)". Verbatim-phrase rule: a bare-genus SPECIES-level provisional keeps
        // the verbatim rank marker in the phrase (the Java oracle stashed the bare
        // "Somersbey (B.J.Conn 4024)"; here it is prefixed so the formatter round-trips it
        // without re-synthesising "sp."). The working rewrite is unchanged — the eventual
        // full-pipeline `rank=SPECIES` still comes from NameTokens re-reading the reinserted
        // "sp." marker, NOT from this step directly.
        let mut c = ctx("x");
        let out = stash_phrase_name(
            &mut c,
            "Prostanthera sp. Somersbey (B.J.Conn 4024)".to_string(),
        );
        assert_eq!(out, "Prostanthera sp.");
        assert_eq!(
            c.name.phrase,
            Some("sp. Somersbey (B.J.Conn 4024)".to_string())
        );
        assert_eq!(
            c.name.rank,
            Rank::Unranked,
            "bare genus + \"sp.\" marker must NOT pin rank directly in this step"
        );
    }

    #[test]
    fn phrase_name_bare_genus_with_non_species_marker_pins_rank_and_drops_the_marker() {
        // Oracle-verified: "Grevillea subsp. 'Short Leaf'" -> rank=SUBSPECIES,
        // phrase="'Short Leaf'" (quotes are part of the captured phrase text, not
        // stripped), uninomial reduces to the bare genus "Grevillea".
        let mut c = ctx("x");
        let out = stash_phrase_name(&mut c, "Grevillea subsp. 'Short Leaf'".to_string());
        assert_eq!(out, "Grevillea");
        assert_eq!(c.name.rank, Rank::Subspecies);
        assert_eq!(c.name.phrase, Some("'Short Leaf'".to_string()));
    }

    #[test]
    fn phrase_name_digit_leading_quoted_phrase_is_also_recognised() {
        // Oracle-verified: "Baeckea ssp. 2 (LJM 2019)" -> rank=SUBSPECIES,
        // phrase="2 (LJM 2019)" — group 3's first alternative allows a leading digit.
        let mut c = ctx("x");
        let out = stash_phrase_name(&mut c, "Baeckea ssp. 2 (LJM 2019)".to_string());
        assert_eq!(out, "Baeckea");
        assert_eq!(c.name.rank, Rank::Subspecies);
        assert_eq!(c.name.phrase, Some("2 (LJM 2019)".to_string()));
    }

    #[test]
    fn phrase_name_genus_plus_subgenus_extracts_infrageneric_epithet() {
        // Oracle-verified: "Acacia (Botrycephalae) sp. Bygalorie (P.G.Wilson 2585)" ->
        // rank=SPECIES, infragenericEpithet=Botrycephalae, uninomial reduces to "Acacia"
        // (the "(Botrycephalae)" parens are dropped from the working string entirely,
        // extracted onto a dedicated field instead).
        let mut c = ctx("x");
        let out = stash_phrase_name(
            &mut c,
            "Acacia (Botrycephalae) sp. Bygalorie (P.G.Wilson 2585)".to_string(),
        );
        assert_eq!(out, "Acacia");
        assert_eq!(c.name.rank, Rank::Species);
        assert_eq!(
            c.name.infrageneric_epithet,
            Some("Botrycephalae".to_string())
        );
        assert_eq!(
            c.name.phrase,
            Some("Bygalorie (P.G.Wilson 2585)".to_string())
        );
    }

    #[test]
    fn phrase_name_trailing_author_splices_the_marker_before_the_author() {
        // Oracle-verified: "Baeckea Benth. sp. Bygalorie (ABC 123)" -> working rewritten to
        // "Baeckea sp. Benth." (marker moved BEFORE the author span so it trails as the
        // species author for AuthorshipParser); rank untouched by this step
        // (same "downstream infers it from the reinserted marker" situation as the bare
        // "sp."-marker case above).
        let mut c = ctx("x");
        let out = stash_phrase_name(&mut c, "Baeckea Benth. sp. Bygalorie (ABC 123)".to_string());
        assert_eq!(out, "Baeckea sp. Benth.");
        assert_eq!(c.name.phrase, Some("Bygalorie (ABC 123)".to_string()));
        assert_eq!(c.name.rank, Rank::Unranked);
    }

    #[test]
    fn phrase_name_double_quoted_phrase_without_parens_is_also_recognised() {
        // "Prostanthera sp. \"Big Leaf\"" -> phrase="sp. \"Big Leaf\"" (quotes kept verbatim,
        // matching group 3's second, no-parens alternative; the verbatim-phrase rule
        // prefixes the "sp." marker onto this bare-genus SPECIES phrase — Java stashed just
        // "\"Big Leaf\"").
        let mut c = ctx("x");
        let out = stash_phrase_name(&mut c, "Prostanthera sp. \"Big Leaf\"".to_string());
        assert_eq!(out, "Prostanthera sp.");
        assert_eq!(c.name.phrase, Some("sp. \"Big Leaf\"".to_string()));
    }

    #[test]
    fn phrase_without_parens_or_quotes_is_not_recognised_as_a_phrase_name() {
        // Group 3 requires EITHER parens OR quotes in the phrase text; a bare trailing
        // author span with neither ("P.G.Wilson 2585 F.Muell.") must not match at all —
        // oracle-verified: this exact string parses via the ordinary (doubtful) authorship
        // path instead, with no `phrase` field set.
        let mut c = ctx("x");
        let out = stash_phrase_name(&mut c, "Baeckea sp. P.G.Wilson 2585 F.Muell.".to_string());
        assert_eq!(out, "Baeckea sp. P.G.Wilson 2585 F.Muell.");
        assert_eq!(c.name.phrase, None);
    }

    #[test]
    fn no_phrase_name_shape_is_untouched() {
        let mut c = ctx("x");
        let out = stash_phrase_name(&mut c, "Abies alba Mill.".to_string());
        assert_eq!(out, "Abies alba Mill.");
        assert_eq!(c.name.phrase, None);
        assert_eq!(c.name.rank, Rank::Unranked);
    }

    // ---- Batch 2e cross-step interaction (full `run()`) ----

    #[test]
    fn full_run_strips_a_leading_infrageneric_marker_and_backfills_the_code() {
        // Oracle-verified end-to-end: "sect. Taeda" -> rank=SECTION_BOTANY, code=BOTANICAL,
        // with none of steps 1-52 interfering before step 54 gets to it (a bare "sect."
        // prefix has a period right after it, so it doesn't trip step 4's
        // missing-genus-placeholder heuristic the way an unpunctuated word would).
        let mut c = ctx("sect. Taeda");
        run(&mut c);
        assert_eq!(c.working, "Taeda");
        assert_eq!(c.name.rank, Rank::SectionBotany);
        assert_eq!(c.name.code, Some(NomCode::Botanical));
    }

    #[test]
    fn full_run_stashes_a_phrase_name() {
        // End-to-end (StripAndStash's own contribution): "Prostanthera sp. Somersbey
        // (B.J.Conn 4024)" -> phrase="sp. Somersbey (B.J.Conn 4024)" (verbatim-phrase
        // contract: verbatim marker kept in the phrase), working rewritten to "Prostanthera
        // sp." — none of steps 1-52 interfere on this clean, capital-letter-led input before
        // step 55 gets to it.
        let mut c = ctx("Prostanthera sp. Somersbey (B.J.Conn 4024)");
        run(&mut c);
        assert_eq!(c.working, "Prostanthera sp.");
        assert_eq!(
            c.name.phrase,
            Some("sp. Somersbey (B.J.Conn 4024)".to_string())
        );
    }

    // ===================================================================================
    // strip_authorship_markers (Phase 1 Slice 4 Task 4) — the aux-authorship-path
    // reimplementation. `name()` builds a fresh `ParsedName` since this function has no
    // `ParseContext` of its own.
    // ===================================================================================

    fn name() -> ParsedName {
        ParsedName::default()
    }

    #[test]
    fn standalone_manuscript_marker_sets_manuscript_and_returns_empty() {
        let mut n = name();
        let out = strip_authorship_markers("ined.", &mut n);
        assert_eq!(out, "");
        assert!(n.manuscript);
    }

    #[test]
    fn standalone_manuscript_marker_matches_case_insensitively_without_the_dot() {
        let mut n = name();
        let out = strip_authorship_markers("MS", &mut n);
        assert_eq!(out, "");
        assert!(n.manuscript);
    }

    #[test]
    fn blank_authorship_returns_empty_without_touching_name() {
        let mut n = name();
        let out = strip_authorship_markers("   ", &mut n);
        assert_eq!(out, "");
        assert_eq!(n, ParsedName::default());
    }

    #[test]
    fn sic_with_comment_strips_and_flags_original_spelling_true() {
        let mut n = name();
        let out = strip_authorship_markers("L. (sic, misspelling)", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.original_spelling, Some(true));
    }

    #[test]
    fn plain_sic_flags_original_spelling_true() {
        let mut n = name();
        let out = strip_authorship_markers("L. (sic)", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.original_spelling, Some(true));
    }

    #[test]
    fn corrig_flags_original_spelling_false() {
        let mut n = name();
        let out = strip_authorship_markers("L. corrig.", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.original_spelling, Some(false));
    }

    #[test]
    fn question_mark_transcription_artefact_glues() {
        let mut n = name();
        let out = strip_authorship_markers("Istv?nffi", &mut n);
        assert_eq!(out, "Istvnffi");
    }

    #[test]
    fn win1252_artefact_is_repaired_with_a_homoglyphs_warning() {
        let mut n = name();
        let out = strip_authorship_markers("Plesn\u{00A1}k", &mut n);
        assert_eq!(out, "Plesnik");
        assert!(n.warnings.contains(&warnings::HOMOGLYHPS.to_string()));
    }

    #[test]
    fn hort_ex_placeholder_is_lowercased() {
        let mut n = name();
        let out = strip_authorship_markers("Hort. ex Voss", &mut n);
        assert_eq!(out, "hort. ex Voss");
    }

    #[test]
    fn hortus_ex_placeholder_is_lowercased() {
        let mut n = name();
        let out = strip_authorship_markers("hortus ex Someone", &mut n);
        assert_eq!(out, "hort. ex Someone");
    }

    #[test]
    fn cv_ex_is_deliberately_left_untouched() {
        // Unlike the main `run()` dispatch's `normalise_hort_ex_placeholder` (which also
        // handles CV_EX/HT_MARKER), the aux path calls ONLY HORT_EX/HORTUS_EX — see the
        // section doc comment.
        let mut n = name();
        let out = strip_authorship_markers("cv. ex Someone", &mut n);
        assert_eq!(out, "cv. ex Someone");
    }

    #[test]
    fn a_parenthesised_homonym_citation_is_the_whole_note() {
        // Unlike Java, the parens are dropped, as on the name string ("Aus bus (non Smith,
        // 1900)"), so the note a source repeats in both columns is recognised as the same.
        let mut n = name();
        let out = strip_authorship_markers("(non Smith, 1900)", &mut n);
        assert_eq!(out, "");
        assert_eq!(n.taxonomic_note, Some("non Smith, 1900".to_string()));
    }

    #[test]
    fn paren_note_splits_off_a_leading_note_and_keeps_the_trailing_author() {
        let mut n = name();
        let out = strip_authorship_markers("(auct.) Rolfe", &mut n);
        assert_eq!(out, "Rolfe");
        assert_eq!(n.taxonomic_note, Some("auct.".to_string()));
    }

    #[test]
    fn paren_note_keeps_a_leading_author_case_intact() {
        // The Java doc-comment example: "(sensu X, 1878) Y, 1992" -> author "Y, 1992" +
        // note "sensu X, 1878" (unchanged — only a leading "Auct"/"Auctt" is lower-cased).
        let mut n = name();
        let out = strip_authorship_markers("(sensu X, 1878) Y, 1992", &mut n);
        assert_eq!(out, "Y, 1992");
        assert_eq!(n.taxonomic_note, Some("sensu X, 1878".to_string()));
    }

    #[test]
    fn bracketed_nom_note_is_extracted_and_stripped() {
        let mut n = name();
        let out = strip_authorship_markers("L. (nom. cons.)", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.nomenclatural_note, Some("nom. cons.".to_string()));
    }

    #[test]
    fn bare_nom_note_is_extracted_and_stripped() {
        let mut n = name();
        let out = strip_authorship_markers("L. nom. illeg.", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.nomenclatural_note, Some("nom. illeg.".to_string()));
    }

    #[test]
    fn bare_nom_note_anchored_at_the_very_start_is_still_caught() {
        // NOM_NOTE itself requires a leading whitespace boundary — the space-padded copy
        // ("`padded_nom`") is what lets a note anchored at position 0 of `s` match at all.
        let mut n = name();
        let out = strip_authorship_markers("nom. illeg.", &mut n);
        assert_eq!(out, "");
        assert_eq!(n.nomenclatural_note, Some("nom. illeg.".to_string()));
    }

    #[test]
    fn bare_nom_note_with_ined_keyword_flags_manuscript() {
        let mut n = name();
        let out = strip_authorship_markers("L. sp. nov. ined.", &mut n);
        assert_eq!(out, "L.");
        assert!(n.manuscript);
    }

    #[test]
    fn tax_note_sensu_is_extracted_and_stripped() {
        let mut n = name();
        let out = strip_authorship_markers("L. sensu Smith", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.taxonomic_note, Some("sensu Smith".to_string()));
    }

    #[test]
    fn tax_note_initial_dot_space_is_collapsed() {
        // Doc-comment example on INITIAL_DOT_SPACE: "non F. europaeus" -> "non F.europaeus".
        let mut n = name();
        let out = strip_authorship_markers("L. non F. europaeus", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.taxonomic_note, Some("non F.europaeus".to_string()));
    }

    #[test]
    fn tax_note_leading_auct_title_case_is_lowercased() {
        let mut n = name();
        let out = strip_authorship_markers("L. Auct.", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.taxonomic_note, Some("auct.".to_string()));
    }

    #[test]
    fn tax_note_dedups_against_an_identical_existing_note() {
        // UNLIKE every other note-setter in this function, the final TAX_NOTE step dedups
        // rather than always appending — calling it twice with the same trailing note must
        // not double it up.
        let mut n = name();
        n.taxonomic_note = Some("sensu Smith".to_string());
        let out = strip_authorship_markers("L. sensu Smith", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.taxonomic_note, Some("sensu Smith".to_string()));
    }

    #[test]
    fn tax_note_appends_a_distinct_existing_note() {
        let mut n = name();
        n.taxonomic_note = Some("auct.".to_string());
        let out = strip_authorship_markers("L. sensu Smith", &mut n);
        assert_eq!(out, "L.");
        assert_eq!(n.taxonomic_note, Some("auct. sensu Smith".to_string()));
    }

    #[test]
    fn plain_authorship_with_no_markers_is_returned_verbatim() {
        let mut n = name();
        let out = strip_authorship_markers("Mill.", &mut n);
        assert_eq!(out, "Mill.");
        assert_eq!(n, ParsedName::default());
    }
}

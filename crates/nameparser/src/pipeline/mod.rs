// SPDX-License-Identifier: Apache-2.0
//! Java `org.gbif.nameparser.pipeline.Pipeline` — orchestrates the staged parsing
//! pipeline. Each stage mutates the shared [`ParseContext`].

pub(crate) mod assemble;
pub(crate) mod authorship_parser;
pub(crate) mod authorship_split;
pub(crate) mod blacklisted_epithets;
pub(crate) mod cjk_names;
pub(crate) mod code_inference;
pub(crate) mod context;
pub(crate) mod culture_collections;
pub(crate) mod double_surnames;
pub(crate) mod in_citation;
pub(crate) mod name_tokens;
pub(crate) mod preflight;
pub(crate) mod rank_markers;
pub(crate) mod stripandstash;

pub(crate) use context::ParseContext;

use std::sync::LazyLock;

use crate::rx::Regex;

use crate::model::name::split_gtdb_suffix;
use crate::model::{
    warnings, Authorship, CombinedAuthorship, NamePart, NameType, NomCode, ParseError, ParsedName,
    Rank, State,
};
use crate::pipeline::authorship_parser::AuthState;
use crate::token::tokenize;
use crate::unicode::{has_mojibake, is_fullwidth, java_trim, normalize_input, normalize_quotes};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Java `Pipeline.MAX_LENGTH`. Hard upper bound on the input length. Beyond this the
/// input is rejected as unparsable rather than parsed: real scientific names — even with
/// very large authorships — stay well under this (the longest known valid name is ~860
/// chars), and the regex-heavy pipeline has no execution timeout, so an unbounded input
/// is a denial-of-service risk (deep regex recursion can overflow the stack on the
/// caller's thread).
const MAX_LENGTH: usize = 1000;

/// Java `Pipeline.LONG_NAME_LENGTH`. Inputs longer than this still parse but carry a
/// [`warnings::LONG_NAME`] flag so callers can spot the unusual (but legitimate)
/// very-long names.
const LONG_NAME_LENGTH: usize = 250;

/// Java `Pipeline.GLUED_PHRASE`, compiled with `Pattern.UNICODE_CHARACTER_CLASS` — kept
/// as the `regex` crate's default Unicode-aware shorthand classes (per-pattern flag
/// rule: Unicode-flagged Java patterns keep Rust's default Unicode classes, not
/// `(?-u:…)` ASCII-scoped). `\p{Lu}`/`\p{Ll}` are already Unicode in both engines
/// regardless of that flag.
///
/// Pattern: Latin-style prefix glued to an all-caps / alphanumeric phrase suffix
/// ("OdontellidaeGEN", "GenusANIC_3"). Underscored prefixes ("Entodinium_1",
/// "Blattellinae_SB") are handled later in Assemble; this doesn't match those.
static GLUED_PHRASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([\p{Lu}][\p{Ll}]+)([\p{Lu}]{2,}[\p{Lu}\d_]*)$").unwrap());

/// A provisional name's separately supplied authorship joins its phrase, exactly as the embedded
/// form does (`Cantuaria sp. Forster, 1968` → phrase `sp. Forster, 1968`): an informal name with no
/// species epithet has no authorship slot of its own, so parsing it there lost it outright
/// (`Cantuaria sp.` + `Forster, 1968` came back as phrase `sp.`). A bracketed `[of … et al., 2023]`
/// source citation joins any designation's phrase, epithet or not — it is no authorship at all
/// (`Farrea occa n_ssp_NIWA_SO254` + `[of Dohrmann et al., 2023]`). Sources often repeat the
/// authorship in both columns, not always identically, so it is not appended when the phrase
/// already contains it ([`contains_ignoring_punctuation`]). Returns whether it was consumed.
fn append_authorship_to_phrase(authorship: &str, name: &mut ParsedName) -> bool {
    let a = java_trim(authorship);
    let is_citation = a.starts_with("[of ") && a.ends_with(']');
    if name.phrase.is_none()
        || name.type_ != NameType::Informal
        || (name.specific_epithet.is_some() && !is_citation)
    {
        return false;
    }
    join_phrase(a, name);
    true
}

/// The authorship without the name some sources repeat in front of it, `Lophira alata` + `Lophira
/// alata Banks ex Gaertn.f.`: the name became part of the first author.
fn without_repeated_name(name: &str, authorship: String) -> String {
    match java_trim(&authorship).strip_prefix(name) {
        Some(rest) if name.contains(' ') && rest.starts_with(char::is_whitespace) => {
            java_trim(rest).to_string()
        }
        _ => authorship,
    }
}

/// `authorship` at the end of the phrase, unless the phrase already holds it.
fn join_phrase(authorship: &str, name: &mut ParsedName) {
    let a = java_trim(authorship);
    if let Some(phrase) = &name.phrase {
        if !contains_ignoring_punctuation(phrase, a) {
            name.phrase = Some(format!("{phrase} {a}"));
        }
    }
}

/// `haystack` contains `needle` once both are reduced to their letters and digits — so
/// `sp. Forster, 1968` contains `Forster 1968`, and `sp.` contains `sp.`.
fn contains_ignoring_punctuation(haystack: &str, needle: &str) -> bool {
    let needle = letters(needle);
    needle.is_empty() || letters(haystack).contains(&needle)
}

/// Java `Pipeline.run`. Orchestrates the staged parsing pipeline: guards → normalize →
/// build [`ParseContext`] → split-glued-phrase → Preflight → StripAndStash → Tokenizer →
/// AuthorshipSplit → NameTokens → AuthorshipParser (embedded / autonym mid-author /
/// separately-supplied) → CodeInference (via `Assemble::finish`) → Assemble → pending
/// year/imprint-year/specific-author/generic-author application. Every stage is now
/// wired in (Phase 1 Slice 4 Task 4).
pub fn run(
    name: &str,
    authorship: Option<&str>,
    rank: Option<Rank>,
    code: Option<NomCode>,
) -> Result<ParsedName, ParseError> {
    // Java also null-checks `scientificName` here (`throw new
    // UnparsableNameException(NameType.OTHER, null)`); unreachable in Rust since `&str`
    // can never be null — only the empty-after-trim case below can actually occur.
    // Unicode space separators (NBSP & co) become ASCII spaces first, so the trim and every
    // later stage treat them as the word breaks they are; invisible format characters go and
    // fullwidth forms become ASCII (`normalize_input`). `name` itself stays raw for echoes.
    let spaced = normalize_input(name);
    let trimmed = java_trim(&spaced);
    if trimmed.is_empty() {
        return Err(ParseError::new(NameType::Other, None, name));
    }
    // Java measures length in UTF-16 code units. `str::len()` counts UTF-8 bytes (which
    // would over-count non-ASCII input relative to Java) so it's not used here;
    // `.chars().count()` (Unicode scalar count) is the closest faithful proxy available
    // without a UTF-16 dependency, and matches Java exactly outside the astral planes
    // (where it undercounts relative to Java's 2-code-units-per-codepoint, making Rust
    // marginally more permissive there, never a source of false rejections). The corpus
    // has no name anywhere near this bound, so the choice isn't exercised by the gate.
    if trimmed.chars().count() > MAX_LENGTH {
        return Err(ParseError::new(NameType::Other, None, name));
    }
    // The separately supplied authorship is tokenised and run through the same
    // regex-heavy authorship parser, so it carries the same DoS exposure — cap it too.
    // NB matches Java: the thrown error's `name` field is the scientific `name`, not the
    // (overlong) authorship string — Java's guard throws
    // `new UnparsableNameException(NameType.OTHER, scientificName)` here too.
    if let Some(a) = authorship {
        if java_trim(a).chars().count() > MAX_LENGTH {
            return Err(ParseError::new(NameType::Other, None, name));
        }
    }

    // Normalise the many unicode apostrophe / quote variants to ASCII (' and ") up front
    // so every parsed field (genus, epithets, authorship, unparsed) and both the name
    // and the separately supplied authorship come out with consistent ASCII
    // punctuation. `name` itself is kept raw/untouched (not even trimmed) for faithful
    // echo into `preflight::run` below, matching Java's `Preflight.run(scientificName,
    // ctx)` — that call passes `Pipeline.run`'s own original parameter, not the
    // trimmed+normalized local.
    // brackets doubled by the source are single ones, before Preflight reads them: `Atheta
    // ((incertae sedis)) cursor` is the placeholder `(incertae sedis)`
    let trimmed = stripandstash::collapse_double_brackets(normalize_quotes(trimmed));
    let fullwidth = name
        .chars()
        .chain(authorship.unwrap_or_default().chars())
        .any(is_fullwidth);
    // repaired up front (see `normalize_input`), but flagged: the source's encoding is broken
    let mojibake = has_mojibake(name) || authorship.is_some_and(has_mojibake);
    let authorship = authorship
        .map(|a| stripandstash::collapse_double_brackets(normalize_quotes(&normalize_input(a))))
        .map(|a| without_repeated_name(&trimmed, a));

    // The length of the name as a whole, whichever column its authorship came in — counted once
    // when the name string already repeats it.
    let full_length = trimmed.chars().count()
        + authorship
            .as_deref()
            .map(java_trim)
            .filter(|a| !a.is_empty() && !contains_ignoring_punctuation(&trimmed, a))
            .map_or(0, |a| a.chars().count() + 1);
    let mut ctx = ParseContext::new(trimmed.clone(), authorship, rank, code);
    ctx.lost_letters = stripandstash::lost_letter_words(&ctx.original);
    if let Some(a) = ctx.authorship_input.as_deref() {
        ctx.lost_letters.extend(stripandstash::lost_letter_words(a));
    }
    // folded up front (see `normalize_input`), but still flagged like the homoglyphs they are
    if fullwidth {
        ctx.name.add_warning(warnings::HOMOGLYHPS);
    }
    if mojibake {
        ctx.name.add_warning(warnings::UNUSUAL_CHARACTERS);
    }
    if full_length > LONG_NAME_LENGTH {
        ctx.name.add_warning(warnings::LONG_NAME);
    }
    split_glued_phrase_name(&mut ctx);
    stripandstash::strip_markup(&mut ctx);
    ctx.working = stripandstash::shorten_indet_label(std::mem::take(&mut ctx.working));
    // a genus in doubt, `Agrion (?) de Selys`, with the mark in the authorship column
    if let Some(author) = ctx
        .authorship_input
        .as_deref()
        .and_then(|a| java_trim(a).strip_prefix("(?)"))
        .filter(|_| !ctx.working.contains(char::is_whitespace))
        .map(str::to_string)
    {
        ctx.working.push_str(" (?)");
        ctx.authorship_input = Some(author);
    }

    // a taxon split off a placeholder that is no name itself leaves the placeholder as it was:
    // `Viruses incertae sedis`, `Mediterranean clade incertae sedis`
    preflight::run(name, &mut ctx).map_err(|e| match ctx.placeholder_tail {
        Some(_) => ParseError::new(NameType::Placeholder, None, name),
        None => e,
    })?;

    // 5.0.0: Preflight may RESCUE an anchored informal grouping ("Bartonella group",
    // "Vermistella-lineage") into a complete INFORMAL ParsedName instead of erroring — return it
    // as-is, skipping the tokenizer/classifier/assembler (there is nothing left to parse).
    if ctx.preflight_complete {
        if ctx.phrase_takes_authorship {
            if let Some(authorship) = ctx.authorship_input.take() {
                join_phrase(&authorship, &mut ctx.name);
            }
        }
        apply_placeholder_tail(&mut ctx);
        assemble::flag_indetermined(&mut ctx.name);
        return Ok(ctx.name);
    }

    // Java `Pipeline.run`: `StripAndStash.run(ctx); if (!hasLetter(ctx.working)) throw new
    // UnparsableNameException(NameType.OTHER, scientificName);` (Pipeline.java:70-73) — a
    // 4th inline guard, distinct from Preflight and from the 3 guards at the top of this
    // function, sitting between StripAndStash and the Tokenizer.
    stripandstash::run(&mut ctx);

    // The guard rejects any input left with no letters after Preflight + StripAndStash,
    // matching Java `Pipeline.java:70-73`. (Originally found via the Task 6 golden corpus:
    // `-,.#` — Java `Err(OTHER)` — before this guard existed at all.)
    if !has_letter(&ctx.working) {
        return Err(ParseError::new(NameType::Other, None, name));
    }

    // Java `Pipeline.run`: `ctx.tokens = Tokenizer.tokenize(ctx.working); int boundary =
    // AuthorshipSplit.findBoundary(ctx.tokens, ctx); NameTokens.classify(ctx, boundary);`
    // (`Pipeline.java:73-77`). `find_boundary` is a pure function of `ctx.tokens` +
    // `ctx.requested_rank` (no side effects); `classify` is the one that mutates `ctx.name`
    // + `ctx.mid_author_from`/`ctx.mid_author_to` + `ctx.aggregate` with the name-part
    // fields (Phase 1 Slice 3 Tasks 2-3).
    ctx.tokens = tokenize(&ctx.working);
    authorship_split::mend_rank_marker_commas(&mut ctx.tokens);
    let boundary = authorship_split::find_boundary(&ctx.tokens, &ctx);
    name_tokens::classify(&mut ctx, boundary);
    // a serovar of a genus, "Salmonella ser. Typhimurium": the uninomial is its genus, as in
    // "Navicula var. fasciata"
    if ctx.name.rank == Rank::Serovar && ctx.name.genus.is_none() {
        ctx.name.genus = ctx.name.uninomial.take();
    }
    if let Some(serovar) = ctx.pending_serovar.take() {
        if ctx.name.genus.is_some() && ctx.name.infraspecific_epithet.is_none() {
            ctx.name.infraspecific_epithet = Some(serovar);
            ctx.name.rank = Rank::Serovar;
        }
    }
    // A qualified genus (`?Sydonia alba`, `cf. Platypeltis croftii`) makes a name open
    // nomenclature, like the in-name `Sydonia? alba` / `Abies cf. alba`, and so does a qualified
    // uninomial (`?Monotremata`, `aff. Anthurium`, #192): anchored on itself, it is no longer the
    // flat Informal result of 5.x that lost the qualifier and the doubtful flag.
    if ctx.qualified_genus {
        ctx.name.type_ = NameType::Informal;
    }

    // Java `Pipeline.run`, `Pipeline.java:79-185` (the AuthorshipParser → Assemble back
    // end). Each of the three embedded/mid-author/aux authorship spans is parsed
    // independently into its own `AuthState`, applied onto `ctx.name` as it's produced,
    // and also kept around (as `Option<&AuthState>`) so the `codeState` fallback logic
    // below can pick whichever one actually carries a code signal.

    // Embedded trailing authorship: whatever AuthorshipSplit left after the name-part
    // tokens. `authState.unparsedFrom >= 0` records a remainder AuthorshipParser itself
    // couldn't place (Phase A's `hasUpperWord` guard on a malformed leading "(...)") —
    // specific to this path, since the separately-supplied authorship has no leftover
    // name material of its own to park.
    let mut auth_state: Option<AuthState> = None;
    if boundary < ctx.tokens.len() {
        let st = authorship_parser::parse(&ctx.tokens, boundary);
        apply_authorship(&mut ctx.name, &st);
        if st.unparsed_from >= 0 {
            ctx.name.state = State::Partial;
            // after what the name part left unparsed, not in its place: "Calamintha officinalis
            // f. brevifrons ilic, basionym"
            ctx.name.unparsed = match (ctx.name.unparsed.take(), st.unparsed_text.clone()) {
                (Some(own), Some(rest)) if !contains_ignoring_punctuation(&own, &rest) => {
                    Some(format!("{own} {rest}"))
                }
                (own, rest) => rest.or(own),
            };
        }
        auth_state = Some(st);
    }

    // An author span recorded mid-name by NameTokens, between the species epithet and the
    // infraspecific marker, is the species' authorship ("Festuca ovina L. subsp. guestfalica …" —
    // it used to be dropped). The authorship after the infraspecific epithet is the name's own.
    // An autonym has none of its own (ICN Art. 22.1/26.1): "Crepis arenaria (Pomel) Pomel subsp.
    // arenaria" is no subspecies by Pomel, so the span is its specific authorship too (#86; Java
    // made it the autonym's). One given after it is the name's, as written ("Pilocarpus
    // microphyllus Stapf ex Wardlew. var. microphyllus Rizzini").
    let mut species_state: Option<AuthState> = None;
    if ctx.mid_author_from >= 0 && ctx.name.specific_authorship.is_none() {
        let from = ctx.mid_author_from as usize;
        let to = ctx.mid_author_to as usize;
        let st = authorship_parser::parse(&ctx.tokens[from..to], 0);
        if st.combination.exists() || st.basionym.exists() {
            ctx.name.specific_authorship = Some(CombinedAuthorship {
                combination_authorship: st.combination.clone(),
                basionym_authorship: st.basionym.clone(),
            });
            species_state = Some(st);
        }
    }
    // So does a provisional infraspecific designation whose author stands before it ("Acacia
    // mutabilis Maslin subsp. Young River (G.F. Craig 2052)"): the phrase has no author of its own.
    let phrase_after_author = ctx.name.rank.is_infraspecific()
        && ctx.name.specific_epithet.is_some()
        && ctx.name.infraspecific_epithet.is_none()
        && ctx
            .name
            .combination_authorship
            .authors
            .first()
            .is_some_and(|author| {
                let phrase = ctx.name.phrase.as_deref().unwrap_or_default();
                let text = letters(&trimmed);
                match (text.find(&letters(author)), text.find(&letters(phrase))) {
                    (Some(a), Some(p)) => !phrase.is_empty() && a < p,
                    _ => false,
                }
            });
    if phrase_after_author && ctx.name.specific_authorship.is_none() {
        ctx.name.specific_authorship = Some(CombinedAuthorship {
            combination_authorship: std::mem::take(&mut ctx.name.combination_authorship),
            basionym_authorship: std::mem::take(&mut ctx.name.basionym_authorship),
        });
    }
    // A name string ending in its cultivar epithet ("Acer campestre L. cv. 'nanum'") can only
    // carry the species author, so it is the specific authorship too — the cultivar has none of
    // its own; given one ("… L. cv. 'Elsrijk' Broerse", or separately), that is the name's.
    let ends_in_cultivar = ctx
        .name
        .cultivar_epithet
        .as_deref()
        .is_some_and(|cv| letters(&trimmed).ends_with(&letters(cv)));
    if ends_in_cultivar
        && ctx.name.has_authorship()
        && ctx.name.specific_authorship.is_none()
        && ctx.pending_specific_author.is_none()
    {
        ctx.name.specific_authorship = Some(CombinedAuthorship {
            combination_authorship: std::mem::take(&mut ctx.name.combination_authorship),
            basionym_authorship: std::mem::take(&mut ctx.name.basionym_authorship),
        });
    }

    // Separately-supplied authorship: run the name string's annotation steps that apply to an
    // authorship on it too (uncertainty, imprint years, homoglyphs, HTML, the dagger, sic /
    // corrig, notes, pro parte, page, in press, references …) so its tokens are clean before
    // parsing, then re-tokenise and parse it independently — so an authorship parses alike in
    // either column.
    // An `in` / `apud` citation is split off exactly as on the name string (#20): the host
    // goes to `publishedIn` and its year becomes the pending, code-neutral publication year.
    // A reference the name string already gave is kept as it is: sources often repeat the
    // authorship in both columns, not always identically (`Hwass in Bruguiere, 1792` +
    // `Hwass in Bruguiere`), and appending the second copy would record the reference twice.
    // A sanctioning author found here is applied immediately (the embedded path's own
    // sanctioning author, applied further below, overwrites it — last-write-wins).
    let mut extra_state: Option<AuthState> = None;
    if let Some(authorship) = ctx.authorship_input.clone() {
        // The name string's own authorship, the trailing one.
        let own = auth_state
            .as_ref()
            .filter(|st| st.combination.exists() || st.basionym.exists());
        // a name string ending in its cultivar epithet holds only the species author, the column
        // the cultivar's own: no conflict ("Acer campestre L. cv. 'Elsrijk'" + "Broerse")
        let may_conflict = !ends_in_cultivar;
        let repeated = own.is_some()
            && !letters(&authorship).is_empty()
            && contains_ignoring_punctuation(&trimmed, &authorship);
        // On an autonym, a column repeating the species author the name string gives before its
        // rank marker is that species author again — VASCAN fills it so ("Amelanchier alnifolia
        // (Nuttall) Nuttall ex M. Roemer var. alnifolia" + "(Nuttall) Nuttall ex M. Roemer") — and
        // no authorship of the autonym. Any other infraspecific name may well have the species'
        // author as its own ("Aeonium × proliferum Bañares nothovar. glabrifolium" + "Bañares").
        let species_repeated = own.is_none()
            && ctx.name.is_autonym()
            && species_state.as_ref().is_some_and(|species| {
                let mut column = ctx.clone();
                parse_separate_authorship(&mut column, authorship.clone())
                    .is_some_and(|st| same_authorship(species, &st))
            });
        match own.filter(|_| repeated) {
            _ if species_repeated => {}
            // The name string repeats this authorship — sources fill both columns, not always
            // alike — so keep the name string's parse, which may well carry more: the year of
            // `Germar, 1848` + `Germar`, the brackets of `(Bloch, 1792)` + `Bloch 1792`, the
            // variety author of `… P.Willemet var. roxburghianus Müll.Arg.` + `P.Willemet`. The
            // column is parsed on a copy and only lends its spelling when it says the same
            // (`Mill` + `Mill.`), so nothing it carries is recorded twice.
            Some(own) => {
                let mut column = ctx.clone();
                if let Some(st) = parse_separate_authorship(&mut column, authorship) {
                    if same_authorship(own, &st) {
                        apply_authorship(&mut ctx.name, &st);
                        // what only the name string says: "Smith, 1900 [1901]" + "Smith, 1900",
                        // "L. : Fr." + "L."
                        keep_details(&mut ctx.name.combination_authorship, &own.combination);
                        keep_details(&mut ctx.name.basionym_authorship, &own.basionym);
                        extra_state = Some(st);
                    } else if may_conflict
                        && !holds_less(&st, own, ctx.name.published_in.as_deref())
                    {
                        // the column names the authorship of another part of the name: the
                        // species author of "Cyprinus carpio Linnaeus, 1758 ssp. murgo Dybowski,
                        // 1869" + "Linnaeus, 1758"
                        ctx.name.add_warning(warnings::AUTHORSHIP_CONFLICT);
                    }
                }
            }
            None => {
                // A note the name string already gave is not recorded twice: sources repeat
                // notes in both columns too ("Abies keralia spec. nov." + "spec. nov.").
                let notes = (
                    ctx.name.nomenclatural_note.clone(),
                    ctx.name.taxonomic_note.clone(),
                );
                // A separate authorship that wins replaces the name string's whole authorship,
                // so two citations are not mixed ("Aus bus (L.) Smith" + "Mill." kept the
                // basionym author L.); kept when the column holds none.
                let replaced = own.map(|_| {
                    (
                        std::mem::take(&mut ctx.name.combination_authorship),
                        std::mem::take(&mut ctx.name.basionym_authorship),
                    )
                });
                extra_state = parse_separate_authorship(&mut ctx, authorship);
                let column = extra_state
                    .as_ref()
                    .filter(|st| st.combination.exists() || st.basionym.exists());
                // Holding less than the name string, the column is no conflict; it leaves the
                // name string's authorship in place when that carries a year or brackets it lacks,
                // as a repeated one does ("(Valenciennes, 1826)" + "Achille Valenciennes"), and
                // wins when it only spells the same authors out ("John Erikss" + "John Eriksson").
                let less = match (own, column) {
                    (Some(own), Some(column)) => Some((
                        holds_less(column, own, ctx.name.published_in.as_deref()),
                        carries_more(own, column),
                    )),
                    _ => None,
                };
                match (less, column.is_some(), replaced) {
                    (Some((true, true)), _, Some((combination, basionym)))
                    | (_, false, Some((combination, basionym))) => {
                        ctx.name.combination_authorship = combination;
                        ctx.name.basionym_authorship = basionym;
                    }
                    (Some((false, _)), _, _) if may_conflict => {
                        ctx.name.add_warning(warnings::AUTHORSHIP_CONFLICT);
                    }
                    _ => {}
                }
                drop_repeated_note(&mut ctx.name.nomenclatural_note, notes.0);
                drop_repeated_note(&mut ctx.name.taxonomic_note, notes.1);
            }
        }
    }

    // Code inference (a sanctioning author, a revived name) and Assemble read the authorship the
    // name ends up with: the separately supplied one when it carries authors or a basionym (it is
    // applied last, so it wins), else the name string's own, else the species author before the
    // rank marker ("Orchis punctulata Steven ex Lindl. var."). Java 4.2.0 consulted a separate
    // authorship only when the name string had none, so both paths now read alike.
    let has_signal = |st: &&AuthState| !code_state_needs_fallback(Some(st));
    let code_state: Option<&AuthState> = extra_state
        .as_ref()
        .filter(has_signal)
        .or_else(|| auth_state.as_ref().filter(has_signal))
        .or_else(|| species_state.as_ref().filter(has_signal))
        .or(auth_state.as_ref())
        .or(extra_state.as_ref());

    // Year that came directly off the author span (e.g. "Linnaeus, 1771") is applied
    // BEFORE Assemble, whose zoological-section rule reads the author's year (#171). A year
    // extracted from a stripped publishedIn reference is just the publication year, so it's
    // applied AFTER Assemble instead (below).
    if ctx.pending_year.is_some()
        && !ctx.pending_year_from_publication
        && ctx.name.combination_authorship.exists()
        && ctx.name.combination_authorship.year.is_none()
    {
        ctx.name.combination_authorship.year = ctx.pending_year.clone();
    }

    move_misspelling_note(&mut ctx.name);
    assemble::finish(&mut ctx, code_state);
    reverse_zoological_ex(&mut ctx);

    if ctx.pending_year.is_some()
        && ctx.pending_year_from_publication
        && ctx.name.combination_authorship.exists()
        && ctx.name.combination_authorship.year.is_none()
    {
        ctx.name.combination_authorship.year = ctx.pending_year.clone();
    }

    // An imprint year stripped before authorship parsing belongs to the name's combination
    // authorship (sitting next to its publication year).
    if ctx.pending_imprint_year.is_some() && ctx.name.combination_authorship.imprint_year.is_none()
    {
        ctx.name.combination_authorship.imprint_year = ctx.pending_imprint_year.clone();
    }

    // The authors of the work an `in` citation names belong to the authorship that cites it, the
    // combination's or the basionym's — once it has authors, as an in-author follows an author.
    if let Some(team) = ctx.pending_in_authors.take() {
        if ctx.name.combination_authorship.has_authors_or_anon() {
            ctx.name.combination_authorship.in_authors = team;
        }
    }
    if let Some(team) = ctx.pending_basionym_in_authors.take() {
        if ctx.name.basionym_authorship.has_authors_or_anon() {
            ctx.name.basionym_authorship.in_authors = team;
        }
    }

    // Irregular authorships split off during stripping: the species author of a
    // below-species name ("…L. cv. 'Elsrijk' Broerse") and the genus author of an
    // infrageneric name ("Cordia (Adans.) Kuntze sect. …"). Parse and attach to their
    // dedicated slots.
    if let Some(specific_author) = ctx.pending_specific_author.clone() {
        let already = ctx
            .name
            .specific_authorship
            .as_ref()
            .is_some_and(CombinedAuthorship::has_authorship);
        if !already {
            if let Some(ca) = parse_combined_authorship(&specific_author) {
                ctx.name.specific_authorship = Some(ca);
            }
        }
    }
    if let Some(generic_author) = ctx.pending_generic_author.clone() {
        let already = ctx
            .name
            .generic_authorship
            .as_ref()
            .is_some_and(CombinedAuthorship::has_authorship);
        if !already {
            if let Some(ca) = parse_combined_authorship(&generic_author) {
                ctx.name.generic_authorship = Some(ca);
            }
        }
    }
    restore_lost_letters(&mut ctx);
    qualify_trailing_doubt(&mut ctx);
    keep_unplaced_doubt(&mut ctx);
    apply_placeholder_tail(&mut ctx);
    assemble::flag_indetermined(&mut ctx.name);
    flag_numbered_authors(&mut ctx.name);
    flag_single_letters(&mut ctx.name);
    flag_unusual_characters(&mut ctx.name);
    apply_pending_qualifier(&mut ctx);

    Ok(ctx.name)
}

/// A qualifier set aside by StripAndStash goes to the last epithet of the name (#214), which makes
/// it open nomenclature, as an epithet qualifier in its place does.
fn apply_pending_qualifier(ctx: &mut ParseContext) {
    let Some(qualifier) = ctx.pending_qualifier.take() else {
        return;
    };
    let part = if ctx.name.infraspecific_epithet.is_some() {
        NamePart::Infraspecific
    } else if ctx.name.specific_epithet.is_some() {
        NamePart::Specific
    } else {
        return;
    };
    ctx.name.set_epithet_qualifier(part, &qualifier);
    ctx.name.type_ = NameType::Informal;
}

/// A genus or an epithet of a single letter is no name of a taxon but a designation or a broken
/// record (#246): `M mus`, `Polypedates leucomystax b`, `Galium spurium var. L.` An abbreviated
/// genus keeps its dot and its own warning: `M. mus`.
fn flag_single_letters(name: &mut ParsedName) {
    // not the `?` standing for a missing genus (`? alba Smith`)
    let single = |part: &Option<String>| {
        part.as_deref()
            .is_some_and(|w| w.chars().count() == 1 && w != "?")
    };
    if single(&name.genus)
        || single(&name.uninomial)
        || single(&name.specific_epithet)
        || single(&name.infraspecific_epithet)
    {
        name.add_warning(warnings::SINGLE_LETTER);
    }
}

/// A genus or an epithet with a digit or a character no scientific name uses (#244, #236): `Imsh8ia
/// aleurites`, `Imshia aleu3ites`, `Ephedra przewalskiiß`, `Coccinella 6maculata`, `var. β`. Latin
/// letters may carry a diaeresis or another accent (`Cephaëlis`, `Pardøsa`), the ligatures æ and œ
/// stand for two of them, a hyphen joins words (`Pseudo-nitzschia`, `novae-angliae`), and an
/// apostrophe or a dot is an old spelling (`o'donelli`, `st.-johnii`) or the dot of an abbreviated
/// genus (`M. mus`). A virus species may hold a number (`Simplexvirus humanalpha1`), and a genus or
/// epithet the capital suffix GTDB gives a split taxon (`Pseudomonas_E putida`, `Streptococcus
/// mitis_I`, `Bacillus_BF`). The `?` standing for a missing genus is no odd character, and the
/// cultivar epithet, which may hold anything, is not looked at.
fn flag_unusual_characters(name: &mut ParsedName) {
    let virus = name.code == Some(NomCode::Virus);
    let usual = |c: char| {
        c.is_ascii_alphabetic()
            || matches!(c, '-' | '\'' | '.' | 'æ' | 'Æ' | 'œ' | 'Œ' | 'ø' | 'Ø')
            || is_combining_mark(c)
            || virus && c.is_ascii_digit()
    };
    let unusual = |part: &Option<String>| {
        part.as_deref().is_some_and(|w| {
            let w = split_gtdb_suffix(w).map_or(w, |(taxon, _)| taxon);
            w != "?" && !w.nfd().all(usual)
        })
    };
    if unusual(&name.genus) || unusual(&name.uninomial) {
        name.add_warning(warnings::UNUSUAL_GENUS);
    }
    if unusual(&name.infrageneric_epithet)
        || unusual(&name.specific_epithet)
        || unusual(&name.infraspecific_epithet)
    {
        name.add_warning(warnings::UNUSUAL_EPITHET);
    }
}

/// An author with a digit in it is no person's name: `Aus bus Smith2, 1900` (#213).
fn flag_numbered_authors(name: &mut ParsedName) {
    let numbered = [&name.combination_authorship, &name.basionym_authorship]
        .iter()
        .flat_map(|a| a.authors.iter().chain(&a.ex_authors))
        .any(|author| author.chars().any(|c| c.is_ascii_digit()));
    if numbered {
        name.add_warning(warnings::AUTHOR_WITH_NUMBER);
    }
}

/// A placeholder keyword set aside by Preflight after a real taxon (#185): the name is a placeholder
/// anchored on that taxon, the keyword (and any phrase of the taxon before it) its phrase.
fn apply_placeholder_tail(ctx: &mut ParseContext) {
    if let Some(tail) = ctx.placeholder_tail.take() {
        ctx.name.phrase = Some(match ctx.name.phrase.take() {
            Some(p) => format!("{p} {tail}"),
            None => tail,
        });
        ctx.name.type_ = NameType::Placeholder;
    }
}

/// A word ending in a "?" after a letter or a dot (`pentagona?`, `sensu?,`), as long as no "?"
/// stands between its letters: a lost letter, `Petrovi?-Obradovi?` (see [`restore_lost_letters`]).
static WORD_DOUBT_QMARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}.]\?[,;)\]]*$").unwrap());
static LOST_LETTER_QMARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{L}\?[\p{L}\-]").unwrap());

/// A "?" glued to the end of a word that no step placed — as a qualifier or an uncertain author —
/// still flags the name doubtful, where the shape around it was not understood: `Argiope Argiope
/// pentagona?`, `Colpidium cucullus Kent, sensu?, 1881`. Java took every such "?" for an uncertain
/// author.
fn keep_unplaced_doubt(ctx: &mut ParseContext) {
    if ctx.name.doubtful {
        return;
    }
    let doubt = [Some(ctx.original.as_str()), ctx.authorship_input.as_deref()]
        .into_iter()
        .flatten()
        .flat_map(str::split_whitespace)
        .any(|w| WORD_DOUBT_QMARK.is_match(w) && !LOST_LETTER_QMARK.is_match(w));
    if doubt {
        ctx.name.doubtful = true;
        ctx.name.add_warning(warnings::QUESTION_MARKS_REMOVED);
    }
}

/// A free-standing "?" after a bare name (`Abies alba ?`, `Faunus (Pseudobellardia) ?`) doubts its
/// last part, as a glued one does (`Abies alba?`). Rust-only: Java dropped it, and only the
/// doubtful flag told of it. After an authorship, a note or a phrase it stays no more than that
/// flag, and a part already qualified keeps its qualifier (`Machairodus cf. crenatidens ?`).
fn qualify_trailing_doubt(ctx: &mut ParseContext) {
    let n = &mut ctx.name;
    if !ctx.trailing_qmark
        || !n.type_.is_parsable()
        || n.epithet_qualifier.is_some()
        || n.phrase.is_some()
        || n.cultivar_epithet.is_some()
        || n.has_authorship()
        || n.nomenclatural_note.is_some()
        || n.taxonomic_note.is_some()
        || n.unparsed.is_some()
    {
        return;
    }
    let part = if n.infraspecific_epithet.is_some() {
        NamePart::Infraspecific
    } else if n.specific_epithet.is_some() {
        NamePart::Specific
    } else if n.infrageneric_epithet.is_some() {
        NamePart::Infrageneric
    } else {
        NamePart::Generic
    };
    n.set_epithet_qualifier(part, "?");
    n.type_ = NameType::Informal;
}

/// A note that a spelling is a misspelling, a lapsus or an error, perhaps of other authors:
/// `auct. misspelling for 'immatura'`, `lapsus`, `auct. err.`, `Filograna auct. misspelling`,
/// `species name widely misspelled as diagramma`.
/// A year before an `ex` and none after it: `Walbaum, 1792 ex Klein`, `(Owen, 1833 ex Leach)`.
/// Group 1 is the comma before the year, if any. What follows its bracket is another author's:
/// `(Oken, 1817 ex Cuvier) Smith, 1900`.
static YEAR_BEFORE_EX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(,?)(?-u:\s*)(?:1[5-9]\d\d|20[0-2]\d)\)?(?-u:\s*),?(?-u:\s+)ex\.?(?-u:\s+)\p{Lu}[^\d()]*(?:\).*)?$")
        .unwrap()
});

/// A manuscript or letter cited after an ex-author: `ex Chiereghini ms`, `ex Forbes MS)`, `ex
/// Mertens in litt.`
static EX_MANUSCRIPT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\s)ex\.?(?-u:\s+)[^()]*?(?-u:\s)(?:ms|MS|Ms|msc|mss|MSS|(?i:in(?-u:\s+)(?:litt?|sched))|i\.(?-u:\s?)l)(?-u:\b)")
        .unwrap()
});

/// An `ex` citation published in the work of the author before the `ex`: `Bleeker ex Kuhl & van
/// Hasselt in Bleeker, 1875`. Group 1 is the author before the `ex`, group 2 the work.
static EX_IN_OWN_WORK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(\p{Lu}[\p{Ll}'\-]{2,})(?-u:\s*),?(?-u:\s+)ex\.?(?-u:\s+)[^()]*?(?-u:\s)in(?-u:\s+)(.+)$",
    )
    .unwrap()
});

/// #166: zoologists write the ex citation the other way round, `Author ex ExAuthor`, the author who
/// published the name first. Where the authorship itself says so, the authors and ex-authors are
/// swapped: a year before the `ex` and none after it (`Walbaum, 1792 ex Klein`) on a zoological
/// name, or one whose code is unknown when the year follows a comma as zoologists cite it; or an
/// `ex` published in the work of the author before it (`Bleeker ex Kuhl & van Hasselt in Bleeker,
/// 1875`) on a zoological name. Botanists cite `Kützing, 1833 ex Ralfs`, the year the ex-author's,
/// and `C.F.P. Martius ex J.G. Baker in C.F.P. Martius, 1873`, so both stay as they are under any
/// other code. A manuscript cited after the ex-author is read so earlier, by StripAndStash.
fn reverse_zoological_ex(ctx: &mut ParseContext) {
    let zoological = match ctx.name.code {
        Some(NomCode::Zoological) => true,
        None => false,
        Some(_) => return,
    };
    let Some(text) = [ctx.authorship_input.as_deref(), Some(ctx.original.as_str())]
        .into_iter()
        .flatten()
        .find(|t| t.contains(" ex ") || t.contains(" ex. "))
    else {
        return;
    };
    // a manuscript after the ex-author was turned round by StripAndStash already
    if EX_MANUSCRIPT.is_match(text) {
        return;
    }
    let at = if let Some(caps) = YEAR_BEFORE_EX.captures(text) {
        if !zoological && caps[1].is_empty() {
            return;
        }
        caps.get(0).unwrap().start()
    } else if let Some(caps) = EX_IN_OWN_WORK.captures(text) {
        if !zoological || !caps[2].contains(&caps[1]) {
            return;
        }
        caps.get(0).unwrap().start()
    } else {
        return;
    };
    // inside a bracket the ex citation is the basionym's
    let before = &text[..at];
    let authorship = if before.matches('(').count() > before.matches(')').count() {
        &mut ctx.name.basionym_authorship
    } else {
        &mut ctx.name.combination_authorship
    };
    if !authorship.authors.is_empty() && !authorship.ex_authors.is_empty() {
        std::mem::swap(&mut authorship.authors, &mut authorship.ex_authors);
    }
}

static MISSPELLING_NOTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^(?:auctt?\.?(?-u:\s+))?(?:err\.|error|errore)(?:\W|$)|\b(?:misspel\w*|lapsus)\b",
    )
    .unwrap()
});

/// A note on the concept or a homonym, which stays one whatever else it says: `sensu Pierce &
/// Metcalfe, 1922, misspelling, nec Zeller, 1878`, `non Linnaeus, vermicularis auct. misspelling`.
static CONCEPT_NOTE_LEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:sensu|sec|non|nec|not)\b").unwrap());

/// A misspelling, lapsus or error note is a nomenclatural note, not a taxonomic one (#112): an
/// incorrect spelling is a matter of the name, nothing was misapplied, unlike `auct.` or `auct.
/// non Smith`. The note steps file them with the taxonomic notes they open like.
fn move_misspelling_note(name: &mut ParsedName) {
    if name
        .taxonomic_note
        .as_deref()
        .is_some_and(|n| MISSPELLING_NOTE.is_match(n) && !CONCEPT_NOTE_LEAD.is_match(n))
    {
        let note = name.taxonomic_note.take().unwrap();
        name.add_nomenclatural_note(&note);
    }
}

/// Puts the verbatim spelling of a word with a lost letter back into the authors and the phrase it
/// ended up in: `S?rensen`, not the glued `Srensen` (#104). Such an author is flagged
/// `UNUSUAL_CHARACTERS`, no longer doubtful — the `?` is a broken encoding, not a doubt. A word
/// left glued elsewhere, in an epithet, is flagged as before: doubtful, and
/// `QUESTION_MARKS_REMOVED` for a `?`.
fn restore_lost_letters(ctx: &mut ParseContext) {
    let mut lost = std::mem::take(&mut ctx.lost_letters);
    if lost.is_empty() {
        return;
    }
    // sources repeat the authorship in both columns
    lost.sort();
    lost.dedup();
    let n = &mut ctx.name;
    let (mut restored, mut glued_qmark, mut glued_fffd) = (false, false, false);
    for (glued, verbatim) in &lost {
        let mut hit = false;
        let mut put_back = |text: &mut String| {
            if text.contains(verbatim.as_str()) {
                hit = true;
            } else if text.contains(glued.as_str()) {
                *text = text.replace(glued.as_str(), verbatim);
                hit = true;
            }
        };
        for text in [
            n.phrase.as_mut(),
            n.published_in.as_mut(),
            n.taxonomic_note.as_mut(),
            n.nomenclatural_note.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            put_back(text);
        }
        let mut restore = |a: &mut Authorship| {
            for author in a
                .authors
                .iter_mut()
                .chain(a.ex_authors.iter_mut())
                .chain(a.in_authors.iter_mut())
                .chain(a.sanctioning_author.iter_mut())
            {
                put_back(author);
            }
        };
        restore(&mut n.combination_authorship);
        restore(&mut n.basionym_authorship);
        for ca in [
            n.specific_authorship.as_mut(),
            n.generic_authorship.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            restore(&mut ca.combination_authorship);
            restore(&mut ca.basionym_authorship);
        }
        if hit {
            restored = true;
        } else if verbatim.contains('?') {
            glued_qmark = true;
        } else {
            glued_fffd = true;
        }
    }
    if glued_qmark || glued_fffd {
        n.doubtful = true;
    }
    if glued_qmark {
        n.add_warning(warnings::QUESTION_MARKS_REMOVED);
    }
    if restored || glued_fffd {
        n.add_warning(warnings::UNUSUAL_CHARACTERS);
    }
}

/// Runs a separately supplied authorship through the name string's annotation steps and the
/// authorship parser onto `ctx` (see the comment at the call site in [`run`]). Returns its parsed
/// state, or `None` when nothing was left to parse as an authorship: a placeholder, a bracketed
/// family-group authorship or common name, or one an informal name's phrase took.
fn parse_separate_authorship(ctx: &mut ParseContext, authorship: String) -> Option<AuthState> {
    // a placeholder ("Missing", "Not specified") is dropped first, so it never reaches the
    // phrase of a provisional name or the authorship parser
    let authorship = stripandstash::strip_authorship_placeholder(&authorship, &mut ctx.name);
    let authorship = stripandstash::strip_authorship_repeated_epithet(&authorship, &mut ctx.name);
    let authorship = stripandstash::strip_authorship_leading_qualifier(&authorship, &mut ctx.name);
    if !authorship.chars().all(crate::token::is_whitespace_java)
        && !stripandstash::stash_bracketed_family_group_authorship(&authorship, &mut ctx.name)
        && !stripandstash::strip_shouted_vernacular_authorship(ctx, &authorship)
        && !append_authorship_to_phrase(&authorship, &mut ctx.name)
    {
        let auth_clean = stripandstash::strip_authorship_leading_steps(ctx, authorship);
        let auth_clean = stripandstash::strip_authorship_markers(&auth_clean, &mut ctx.name);
        let auth_clean = stripandstash::strip_authorship_trailing_steps(ctx, auth_clean);
        let embedded_reference = ctx
            .name
            .published_in
            .clone()
            .map(|r| (r, ctx.name.published_in_year));
        let auth_clean = stripandstash::strip_bracketed_manuscript_marker(
            &stripandstash::manuscript_in_as_ex(&auth_clean),
            &mut ctx.name,
        );
        // a column of nothing but the citation, "in Chimonides, 1987": it follows the author of the
        // name string
        let auth_clean = if auth_clean.starts_with("in ") || auth_clean.starts_with("In ") {
            format!(" {auth_clean}")
        } else {
            auth_clean
        };
        let auth_clean = stripandstash::strip_in_author_citations(ctx, auth_clean);
        let auth_clean = stripandstash::strip_authorship_reference_steps(ctx, auth_clean);
        // after the in-citation, as on the name string: "Busk ms in Chimonides, 1987"
        let auth_clean =
            stripandstash::strip_trailing_manuscript_marker(&auth_clean, &mut ctx.name);
        if let Some((reference, year)) = embedded_reference {
            ctx.name.published_in = Some(reference);
            ctx.name.published_in_year = year;
        }
        let aux = tokenize(&auth_clean);
        let st = authorship_parser::parse(&aux, 0);
        apply_authorship(&mut ctx.name, &st);
        if st.unparsed_from >= 0 {
            ctx.name.state = State::Partial;
            // added to what the name string left unparsed, not in its place
            if let Some(rest) = st.unparsed_text.clone() {
                ctx.name.unparsed = Some(match ctx.name.unparsed.take() {
                    Some(own) if contains_ignoring_punctuation(&own, &rest) => own,
                    Some(own) => format!("{own} {rest}"),
                    None => rest,
                });
            }
        }
        return Some(st);
    }
    None
}

/// Undoes the separate authorship's addition to a note when the name string's note already said
/// the same: the note was `before`, and everything appended since is already in it.
fn drop_repeated_note(note: &mut Option<String>, before: Option<String>) {
    if let (Some(now), Some(before)) = (note.as_deref(), before) {
        if let Some(added) = now.strip_prefix(before.as_str()) {
            if contains_ignoring_punctuation(&before, added) {
                *note = Some(before);
            }
        }
    }
}

/// The separately supplied authorship `column` holds no more than the name string's `own`: each of
/// its authors is one of `own`'s, abbreviated or not, with fewer or more initials, and each of its
/// years one of `own`'s, brackets or not ("Dumbletonius Dugdale, 1986" + "Dugdale", "(Bloch,
/// 1792)" + "Bloch 1792"); or an author or year of the work the name string cites with "in"
/// ("Tong & Li in Tong, Li & Bian, 2020" + "Tong, Li & Bian 2020"). Spelling is compared without
/// diacritics ("Linnæus", "Linnaeus"). Anything else is a conflict — unless the name string's
/// authorship names no one at all ("(?)").
fn holds_less(column: &AuthState, own: &AuthState, published_in: Option<&str>) -> bool {
    let key = |s: &str| letters(&crate::format::fold_to_ascii(s)).to_lowercase();
    let names = |st: &AuthState| -> Vec<String> {
        [&st.combination, &st.basionym]
            .into_iter()
            .flat_map(|a| a.authors.iter().chain(&a.ex_authors))
            .map(|a| key(a))
            .filter(|a| !a.is_empty())
            .collect()
    };
    let years = |st: &AuthState| -> Vec<String> {
        [&st.combination, &st.basionym]
            .into_iter()
            .filter_map(|a| a.year.clone())
            .collect()
    };
    // an abbreviation is a prefix ("L." of "Linnaeus"), initials come in front ("J.Smith"), but a
    // lone letter is no surname ("Mill." is not "L.")
    let same = |a: &str, b: &str| {
        let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
        long.starts_with(short) || (short.chars().count() >= 3 && long.ends_with(short))
    };
    let (own_names, own_years) = (names(own), years(own));
    if own_names.is_empty() && own_years.is_empty() {
        return true;
    }
    let cited = published_in.map(key).unwrap_or_default();
    let cited_text = published_in.unwrap_or_default();
    names(column).iter().all(|c| {
        own_names.iter().any(|o| same(c, o)) || (!cited.is_empty() && cited.contains(c.as_str()))
    }) && years(column)
        .iter()
        .all(|y| own_years.contains(y) || cited_text.contains(y.as_str()))
}

/// `own` carries a year or an authorship part (combination or basionym) that `column` lacks.
fn carries_more(own: &AuthState, column: &AuthState) -> bool {
    let years = |st: &AuthState| {
        [&st.combination, &st.basionym]
            .into_iter()
            .filter_map(|a| a.year.clone())
            .collect::<Vec<_>>()
    };
    let column_years = years(column);
    years(own).iter().any(|y| !column_years.contains(y))
        || (own.basionym.exists() && !column.basionym.exists())
        || (own.combination.exists() && !column.combination.exists())
}

/// `a` and `b` name the same combination and basionym authors, ex-authors and years, regardless of
/// punctuation and spacing (`Mill` and `Mill.`).
fn same_authorship(a: &AuthState, b: &AuthState) -> bool {
    let key = |x: &Authorship| {
        (
            letters(&x.authors.concat()),
            letters(&x.ex_authors.concat()),
            x.year.clone(),
            x.anonymous,
        )
    };
    key(&a.combination) == key(&b.combination) && key(&a.basionym) == key(&b.basionym)
}

/// `s` reduced to its letters and digits.
fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Java `Pipeline.applyAuthorship(ParsedName, AuthorshipParser.AuthState)`. Applies the
/// combination + basionym authorship from a parsed [`AuthState`] onto the name. Shared by
/// the embedded-authorship, autonym-mid-author and separately-supplied-authorship paths.
/// The sanctioning author and the unparsed remainder are applied by the callers, since
/// those differ between the paths. (Imprint years travel on the `Authorship` objects
/// themselves, so setting the authorship above already carries them along — nothing extra
/// to apply here, matching Java's own comment at this exact spot.)
fn apply_authorship(name: &mut ParsedName, st: &AuthState) {
    if st.combination.exists() {
        name.combination_authorship = st.combination.clone();
    }
    if st.basionym.exists() {
        name.basionym_authorship = st.basionym.clone();
    }
}

/// Fills in from `own` what the same authorship in another spelling, `now`, does not say: its imprint
/// year, the brackets of its year and its sanctioning author.
fn keep_details(now: &mut Authorship, own: &Authorship) {
    if now.imprint_year.is_none() {
        now.imprint_year.clone_from(&own.imprint_year);
    }
    if now.sanctioning_author.is_none() {
        now.sanctioning_author.clone_from(&own.sanctioning_author);
    }
    now.bracketed_year |= own.bracketed_year && now.year == own.year;
}

/// Java's repeated `codeState == null || (!codeState.combination.exists() &&
/// !codeState.basionymPresent)` guard (`Pipeline.java:132, 141`): true when `state` carries
/// no code-relevant signal yet (no authorship state picked at all, or one that has neither
/// a combination authorship nor a basionym) — i.e. the `codeState` fallback chain should
/// keep looking at the next candidate.
fn code_state_needs_fallback(state: Option<&AuthState>) -> bool {
    match state {
        None => true,
        Some(s) => !s.combination.exists() && !s.basionym_present,
    }
}

/// Java `Pipeline.parseCombinedAuthorship(String)`. Parses a bare author string (e.g. "L."
/// or "(Adans.) Kuntze") into a [`CombinedAuthorship`] for the generic/specific authorship
/// slots. Returns `None` when nothing parsable was found.
fn parse_combined_authorship(authors: &str) -> Option<CombinedAuthorship> {
    let tokens = tokenize(authors);
    let st = authorship_parser::parse(&tokens, 0);
    let mut ca = CombinedAuthorship::default();
    if st.combination.exists() {
        ca.combination_authorship = st.combination;
    }
    if st.basionym.exists() {
        ca.basionym_authorship = st.basionym;
    }
    ca.has_authorship().then_some(ca)
}

/// Java `Pipeline.hasLetter(String)`: `Character.isLetter` scanned per Unicode code point.
/// Same `is_alphabetic` approximation used throughout this port for `Character.isLetter`
/// (see `token.rs::is_letter`, `preflight.rs::count_letters`) — slightly broader than
/// Java's L*-only category; divergences would be surfaced by the golden corpus diff.
fn has_letter(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic())
}

/// Java `Pipeline.splitGluedPhraseName`. BOLD/specimen-style phrase names with no
/// whitespace between the Latin prefix and the phrase suffix ("OdontellidaeGEN",
/// "GenusANIC_3"). Splits the working string so Preflight doesn't reject the
/// alphanumeric form and the rest of the pipeline can treat the prefix as a normal
/// uninomial.
fn split_glued_phrase_name(ctx: &mut ParseContext) {
    // Java: `if (ctx.working == null || ctx.working.indexOf(' ') >= 0) return;` — the
    // null check is unreachable here (`ctx.working` is a non-nullable `String`, never
    // empty at this call site since the empty-after-trim guard above already rejected
    // that). `.contains(' ')` matches Java's `indexOf(' ')`: both look for the literal
    // ASCII space character only, not general whitespace.
    if ctx.working.contains(' ') {
        return;
    }
    let Some(caps) = GLUED_PHRASE.captures(&ctx.working) else {
        return;
    };
    let prefix = caps.get(1).unwrap().as_str().to_string();
    // the word itself is no taxon (#211), `GenusANIC_3` as little as `Genus ANIC_3`
    if prefix == "Genus" {
        ctx.working = format!("{prefix} {}", &caps[2]);
        return;
    }
    let suffix = caps.get(2).unwrap().as_str().to_string();
    ctx.name.phrase = Some(suffix);
    ctx.name.type_ = NameType::Informal;
    ctx.working = prefix;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_rejected_as_other() {
        let err = run("", None, None, None).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        assert_eq!(err.code, None);
        assert_eq!(err.name, "");
    }

    #[test]
    fn whitespace_only_input_is_rejected_as_other() {
        let err = run("   ", None, None, None).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
    }

    #[test]
    fn name_over_max_length_is_rejected_as_other() {
        let long = "a".repeat(1001);
        let err = run(&long, None, None, None).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        assert_eq!(err.code, None);
        // Java's exception name field echoes the raw scientificName, not a trimmed copy.
        assert_eq!(err.name, long);
    }

    #[test]
    fn name_at_max_length_is_not_rejected_by_the_length_guard() {
        // Exactly MAX_LENGTH (1000) chars must pass the length guard (only `> 1000`
        // rejects); Preflight has no length check of its own, so a bare run of letters
        // like this passes it too.
        let at_limit = "a".repeat(1000);
        assert!(run(&at_limit, None, None, None).is_ok());
    }

    #[test]
    fn authorship_over_max_length_is_rejected_as_other_with_name_field() {
        let long_authorship = "a".repeat(1001);
        let err = run("Abies alba", Some(&long_authorship), None, None).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        // Matches Java: the error's `name` field is the *scientific name*, not the
        // overlong authorship string.
        assert_eq!(err.name, "Abies alba");
    }

    #[test]
    fn normal_binomial_returns_ok_with_a_seeded_name() {
        let pn = run("Abies alba", None, None, None).expect("should parse");
        // Tokenizer + AuthorshipSplit + NameTokens classify a clean binomial into its
        // name-part fields; this input carries no authorship, so the authorship fields
        // (AuthorshipParser/Assemble) stay at their ParseContext-seeded defaults here.
        assert_eq!(pn.genus, Some("Abies".to_string()));
        assert_eq!(pn.specific_epithet, Some("alba".to_string()));
        assert_eq!(pn.rank, Rank::Species);
        assert_eq!(pn.code, None);
        assert_eq!(pn.type_, NameType::Scientific);
        assert_eq!(pn.state, crate::model::State::Complete);
        assert!(pn.warnings.is_empty());
    }

    #[test]
    fn requested_rank_and_code_are_seeded_onto_the_returned_name() {
        let pn = run(
            "Abies alba",
            None,
            Some(Rank::Species),
            Some(NomCode::Botanical),
        )
        .expect("should parse");
        assert_eq!(pn.rank, Rank::Species);
        assert_eq!(pn.code, Some(NomCode::Botanical));
    }

    #[test]
    fn long_name_over_250_chars_gets_the_long_name_warning() {
        // "Abies " (6 chars) * 42 = 252 chars, still all-letters/space so Preflight and
        // the length guard (1000) both let it through.
        let long = "Abies ".repeat(42);
        let pn = run(long.trim(), None, None, None).expect("should parse");
        assert!(pn.warnings.contains(&warnings::LONG_NAME.to_string()));
    }

    #[test]
    fn short_name_does_not_get_the_long_name_warning() {
        let pn = run("Abies alba", None, None, None).expect("should parse");
        assert!(!pn.warnings.contains(&warnings::LONG_NAME.to_string()));
    }

    #[test]
    fn quotes_are_normalized_before_preflight_and_storage() {
        // Load-bearing regression check: normalize_quotes must run *before* Preflight, not
        // just before storage. "Ceylonesmus vector Cham\u{2019}s, 1941" (curly apostrophe,
        // U+2019) parses Ok only because normalize_quotes folds it to ASCII "'" first, which
        // lets ZOOLOGICAL_BINOMIAL match the author block "Cham's, 1941" and rescue the
        // VIRUS-triggering epithet "vector" (mirrors preflight's own
        // zoological_binomial_with_author_year_overrides_stray_viral_token test, same input
        // with a plain-ASCII surname). Left un-normalized, the curly apostrophe breaks that
        // regex match and Preflight rejects the input as OTHER+Virus instead — so, unlike
        // the old `type_ == Scientific` assertion (true even if normalization were silently
        // dropped, since that's just ParsedName::default()'s seed value), this assertion
        // actually fails the moment normalize_quotes stops running ahead of Preflight.
        assert!(run("Ceylonesmus vector Cham\u{2019}s, 1941", None, None, None).is_ok());
    }

    #[test]
    fn glued_phrase_name_is_split_into_prefix_and_phrase() {
        let pn = run("OdontellidaeGEN", None, None, None).expect("should parse");
        assert_eq!(pn.phrase, Some("GEN".to_string()));
        assert_eq!(pn.type_, NameType::Informal);
    }

    #[test]
    fn glued_phrase_pattern_does_not_fire_when_working_has_a_space() {
        let pn = run("Odontellidae GEN", None, None, None).expect("should parse");
        assert_eq!(pn.phrase, None);
        assert_eq!(pn.type_, NameType::Scientific);
    }

    #[test]
    fn input_with_no_letters_at_all_is_rejected_as_other() {
        // Task 6 golden-corpus find (line 5048 of the benchmark data): none of Preflight's
        // 33 patterns fire on pure punctuation, but Java's `Pipeline.run` rejects it via the
        // separate `hasLetter` guard that sits after Preflight (Pipeline.java:71-73).
        let err = run("-,.#", None, None, None).unwrap_err();
        assert_eq!(err.type_, NameType::Other);
        assert_eq!(err.code, None);
        assert_eq!(err.name, "-,.#");
    }

    #[test]
    fn single_letter_abbreviation_survives_the_has_letter_guard() {
        // "B." has exactly one letter, so `has_letter` must let it through — regression
        // guard against an over-eager rewrite of this check.
        assert!(run("B.", None, None, None).is_ok());
    }

    // =======================================================================================
    // Back-end wiring (Phase 1 Slice 4 Task 4): AuthorshipParser -> Assemble. The golden
    // corpus harness (`tests/parse_golden.rs`) always calls `parse(input, None, None, None)`
    // — it validates the EMBEDDED-authorship, autonym-mid-author, and pendingSpecific/
    // GenericAuthor paths at full corpus scale (all four are driven by the scientific-name
    // string alone), but never exercises the SEPARATELY-SUPPLIED-`authorship`-argument path
    // (`extra_state`/`stripandstash::strip_authorship_markers`) at all, since that parameter
    // is always `None` there. The tests below close that gap directly.
    // =======================================================================================

    #[test]
    fn embedded_authorship_is_applied_to_combination_authorship() {
        let pn = run("Abies alba Mill.", None, None, None).expect("should parse");
        assert_eq!(pn.combination_authorship.authors, vec!["Mill.".to_string()]);
    }

    #[test]
    fn separately_supplied_authorship_is_applied_to_combination_authorship() {
        // The separate-authorship counterpart of the test just above: same expected
        // authorship, but supplied via the `authorship` argument instead of embedded in
        // `name`, exercising `extra_state`/`apply_authorship` on the aux path.
        let pn = run("Abies alba", Some("Mill."), None, None).expect("should parse");
        assert_eq!(pn.combination_authorship.authors, vec!["Mill.".to_string()]);
        assert_eq!(pn.genus, Some("Abies".to_string()));
        assert_eq!(pn.specific_epithet, Some("alba".to_string()));
    }

    #[test]
    fn separately_supplied_authorship_overwrites_embedded_authorship_when_both_are_given() {
        // Java's `applyAuthorship(ctx.name, extraState)` on the aux path has NO guard
        // against `ctx.name` already carrying an embedded/autonym authorship (unlike the
        // autonym path's own `!ctx.name.hasAuthorship()` guard) — it runs unconditionally
        // whenever a non-blank `authorship` argument is given, so a separately-supplied
        // authorship always wins over an embedded one when a caller (unusually) supplies
        // both, since the aux path runs last among the three.
        let pn = run("Abies alba Mill.", Some("L."), None, None).expect("should parse");
        assert_eq!(pn.combination_authorship.authors, vec!["L.".to_string()]);
    }

    #[test]
    fn separately_supplied_authorship_runs_through_strip_authorship_markers_first() {
        // A nom-note tail on the separately-supplied authorship must be stripped (via
        // `strip_authorship_markers`) before `AuthorshipParser::parse` sees it, exactly as
        // it would be if it were embedded in `name` and stripped by `run()`'s own
        // `strip_nom_note` — proving the two strippers are wired to agree.
        let pn = run("Abies alba", Some("Mill. nom. illeg."), None, None).expect("should parse");
        assert_eq!(pn.combination_authorship.authors, vec!["Mill.".to_string()]);
        assert_eq!(pn.nomenclatural_note, Some("nom. illeg.".to_string()));
    }

    #[test]
    fn standalone_manuscript_marker_as_the_whole_separate_authorship_sets_manuscript() {
        // `strip_authorship_markers`'s STANDALONE_MS early return: the aux authorship is
        // consumed entirely (manuscript=true, no authors), leaving the embedded name's own
        // (absent) authorship untouched.
        let pn = run("Abies alba", Some("ined."), None, None).expect("should parse");
        assert!(pn.manuscript);
        assert!(!pn.combination_authorship.exists());
    }

    #[test]
    fn sanctioning_author_goes_with_the_authorship_that_wins() {
        // The sanctioning author is part of its authorship: the separately supplied one, applied
        // last, wins with it.
        let pn = run(
            "Boletus versicolor L. : Fr.",
            Some("X. : Persoon"),
            None,
            None,
        )
        .expect("should parse");
        assert_eq!(pn.combination_authorship.authors, vec!["X.".to_string()]);
        assert_eq!(
            pn.combination_authorship.sanctioning_author,
            Some("Pers.".to_string())
        );
    }

    #[test]
    fn code_state_falls_back_to_separately_supplied_authorship_when_embedded_has_none() {
        // A bare uninomial (no embedded trailing authorship at all, so `auth_state` stays `None`)
        // with a separately supplied revived-name citation must drive code inference to
        // BACTERIAL exactly as it would if it were one name. Java's own example, a basionym-only
        // `(Vasileyev, 1939)` meaning ZOOLOGICAL, is no evidence since #60.
        let pn = run(
            "Heptacyclus",
            Some("(ex Choukévitch 1911) Nakamura 1984"),
            None,
            None,
        )
        .expect("should parse");
        assert_eq!(pn.code, Some(NomCode::Bacterial));
        assert_eq!(
            pn.combination_authorship.authors,
            vec!["Nakamura".to_string()]
        );
        assert_eq!(pn.combination_authorship.year, Some("1984".to_string()));
    }

    #[test]
    fn autonym_species_author_is_the_specific_authorship() {
        // Pipeline.java's own worked example (Pipeline.java:138-140) for the autonym
        // codeState fallback: the mid-name "(Klatt) Baker" span IS the species author of
        // the autonym "spathata subsp. spathata". It is the specific authorship, not the
        // autonym's (#86). Java inferred BOTANICAL from its basionym+combination authors; that
        // shape is no evidence since #60.
        let pn = run(
            "Trimezia spathata (Klatt) Baker subsp. spathata",
            None,
            None,
            None,
        )
        .expect("should parse");
        assert!(pn.is_autonym());
        assert_eq!(pn.code, None);
        assert!(!pn.has_authorship());
        let species = pn.specific_authorship.expect("species authorship");
        assert_eq!(
            species.combination_authorship.authors,
            vec!["Baker".to_string()]
        );
        assert_eq!(
            species.basionym_authorship.authors,
            vec!["Klatt".to_string()]
        );
    }
}

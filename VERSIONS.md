# Versions

The major changes of the Rust name parser. The engine and all its bindings share one version: the
crate `gbif-name-parser`, the CLI, the Python and R packages and the Java `name-parser-rust`. The
model they implement is the Java `org.gbif:name-parser-api`, versioned on its own (see its
[VERSIONS.md](https://github.com/gbif/name-parser/blob/dev/VERSIONS.md)).

## Unreleased

- About twice as fast: a pattern is searched for only if the name has the characters every match of it
  must have, and compiled only then. A single name on the command line takes a third of the time.
- A genus given with a code but no rank gets no rank for its ending any more: *Escherichia* was a
  class, *Fragaria* an infraorder. A class in -ia or a subtribe in -ina needs its rank given.
- Authorship: initials, particles and generations (`P.L. & H.M. Crouan`, `van't Hart`, `Hook. f.`), teams
  before the title of a work, ex citations with two years (`Vaucher 1803 ex Bornet & Flahault 1888`
  has the year 1888), imprint years in quotes or square brackets.
- Ranks written out or in capitals (`Rosa section Caninae`, `tribe Poeae`), notes on a new rank or
  status (`stat. nov.`, `subsp. nov.`), lists of notes, `conf.` and `cfr.`, `s.s.`
- All that follows `str.` or `strain` is the strain, with its number, and the epithet before it stays.
- Cultivars with a note, a Group or a bracketed author next to them.
- Unpublished names (`in prep.`, `unpubl.`, `in press`) are manuscript names.
- HTML tags and the dagger are taken off before a name is classified: `†Allosaurus indet.` was a
  placeholder.
- The race of a plant pathogen is the phrase of the name (`Puccinia graminis f. sp. tritici race 5`).
- An infraspecific name of unknown rank is INFRASPECIFIC_NAME throughout, also a letter-marked one
  (`Phormidium corium y. inaequale`), which was OTHER.
- Apomictic taxa: `Taraxacum agamosp. alatum` is a plain species and `Rubus fruticosus agamovar.
  graecensis` a variety, with the new warning `apomictic rank marker removed`. `agamosubsp.`, `agamof.`
  and the ranks written out are read too. `microsp.` is a species marker as well, with the warning
  `microspecies marker removed`.
- Nomenclatural notes keep their Latin (`nom. et typ. cons.`, not `nom. & typ. cons.`), and are read
  before a basionym author (`Aus bus comb. nov. (Smith) Jones`) and in brackets (`Chassalia dekoningii
  (sp. nov.) O. Lachenaud`). Those of new hybrids are known and tell the hybrid: `Mentha smithiana
  nothosp. nov.` `Aus bus Jones, 1900 incertae sedis` is a name with a taxonomic note.
- R: the Windows package no longer crashes when built with Rust 1.101.
- `Cargo.lock` is tracked, so that every build has the dependencies the tests ran with. The module
  `regexes`, which the engine never used, is no longer public.
- `Xestia c nigrum` is *c-nigrum*, while in `Corvus c. cornix L.` the letter is the species.
- The name repeated in front of its separate authorship is dropped (`Xylopia phloiodora` + `Xylopia
  phloiodora Mildbr.`), and so is a classification behind the name, with a warning (`Physa turrita
  subterclass Tectipleura A. E. Férussac, 1814`).
- A capitalised infraspecific epithet with its author is one: `Imperata cylindrica var. Koenigii (Retz.)
  Durand et Schinz`.
- An author behind a note is no co-author: `Amoebidae Ehrenberg, 1838, stat. nov. Page, 1987`.
- `gbif:12345`, LSIDs and URLs are identifiers. `sp. nov.` alone is a placeholder.
- A rendered name shows the qualifier of a uninomial (`cf. Craticula`), and no `cv.` before the
  epithet of a subspecies (`Gallus gallus domesticus 'Leghorn'`).

## 0.5.1 (2026-11-27, api 6.0.2)

- A GTDB name (`Desulfobacterota_B`) is INFORMAL, anchored on the taxon it was split from (#244).
- New warnings for a digit or odd character in a genus or epithet (#244, #236); a rendered name has
  no question mark (#243).
- An aggregate marker without an epithet reads like `sp.`; alternatives after an infraspecific rank
  marker take its rank; a qualified species keeps the alternatives below it.
- Unnamed-species shapes: `sp.` glued to its number (#242), `Genus` joined to its number (#240), an
  indet marker with no taxon before it (#245), `sp.` after an epithet (#252), `sl.` before `sp.`
  (#251), an underscore before a dotted `sp.` (#234).
- Authorship: `et al.` without its first author (#237), alternatives with their own authorship
  (#235), a short number after the authors left unparsed (#247), a bracket holding `=` is a synonym
  note (#241).
- No virus from `-phages` epithets or viral abbreviations inside non-ASCII words (#238, #239); a clade
  code is no genus; single letters and their misreadings (#246).
- Cultivar epithets keep a trailing apostrophe, and a cross inside one makes no hybrid formula
  (#258, #259); words in another script keep their letters.

## 0.5.0 (2026-11-11, api 6.0.0)

- No `Informal` parse result any more: a name in open nomenclature is a parsed name of type
  `INFORMAL`, with `ParsedName::anchor()` for the taxon it hangs off (#134).
- `Authorship.inAuthors` from in citations (#172); title abbreviations from IPNI tell a title from an
  author (#147).
- Made-up ranks, zoological sections within a genus, vectors and plasmids, all-capital authors
  (#167, #171, #124, #123).
- The nomenclatural code only from evidence of one code, never from the style of the authorship
  (#60). Only Fries and Persoon are sanctioning authors. An unranked infrageneric name or a
  zoological subgenus is written in brackets; a subgenus otherwise with `subg.`, or `subgen.` under
  the bacterial code.
- Walter Berendsohn's ColDP issues (#185 to #196):
  - A graft-chimaera (`+Crataegomespilus`) sets the new `graftChimaera` flag instead of notho (FFI ABI 9).
  - A placeholder hanging off a real taxon (`Chromista incertae sedis`) is a parsed PLACEHOLDER, anchored on that taxon.
  - Any qualified genus (`aff. Anthurium`, `Sacculina?`) is INFORMAL.
  - Text decoded with the wrong encoding is repaired (`GÃ¼rke` → `Gürke`); a quoted genus loses its quotes.
- Alternatives and other shapes from data review (#209 to #228):
  - A slash, pipe or `or` between epithets keeps only the genus: `Festuca rubra/arenaria` is INFORMAL with the rest as its phrase, left partial. Alternatives inside one species keep the species: `Tachybaptus ruficollis tricolor/vulcanorum`. Two genera (`Anser/Branta`) are unparsable, and so are epithets with no genus at all (`obsoletus/scoticus`, #228). A hyphenated genus counts: `Pseudo-nitzschia pungens/multiseries`.
  - A code is no author: `Actia Janzen05` and `Agrobacterium pusense L2/2/1` take it as a phrase, as `Apidae-223957883` and `Acrocirridae_gen1` do. An author still holding a digit gets the new warning `author with attached number`.
  - Glued authors are split: `vanAchterberg`, `L.s.l.`, `Øvst.ined`, `Linnaeus1758`; a pipe between authors is an `et`.
  - A qualifier out of place (`Canis lupus familiaris cf.`, `Engl. cf. var. giganteum`) goes to the last epithet.
- A question mark doubts the part it follows; a doubted genus anchors the name.
- A dated bracket after a genus (`Genus (X) Author, year`) is a zoological subgenus (#204); a
  marker-less autonym is recognised (#207); comma-style and plural placeholders are anchored (#202).
- A lower-case `s.` for sensu starts a taxonomic note; between two epithets it marks a subspecies
  (#249).

## 0.4.0 (2026-10-14, api 5.4.0)

`Authorship.bracketedYear` and `Informal.candidatus`; serovars with their own rank and Salmonella's
`ser.`; misspelt rank markers; a whitelist of real names with a blacklisted epithet.

## 0.3.0 (2026-10-08, api 5.1.0 to 5.3.0)

`Authorship.anonymous` and the sanctioning author on `Authorship`; taxonomic notes (`non`, `sensu`,
`auct.`) and authorship placeholders no longer read as authors; notho rank markers; CJK authors
written surname first; the dual-path test harness, so a name parses alike with its authorship
embedded or given separately.

## 0.2.x (2026-08 to 2026-10, api 5.0.1)

- 0.2.0 (2026-08-25): the first release on all four channels (Maven, crates.io, PyPI, CLI). The
  informal phrase swallows a trailing authorship, and a rank hint beats an author particle.
  ChecklistBank parses through this engine since.
- 0.2.1 (2026-09-04): no silent truncation of numbers, numbered infraspecifics or codes after a rank
  marker (#16); the R package builds for CRAN.
- 0.2.2 (2026-10-02): WoRMS' temporary names, quoted names, trace fossils and organism labels.

## 0.1.0 (2026-07-14, api 5.0.0)

The first release: a port of the Java 4.2 pipeline, cross-validated against Java on 11,302 test
names and 6.4 million ChecklistBank names. A native CLI and bindings for Java (FFM, struct-only
wire, no JSON), Python and R. `NameType.IDENTIFIER` for identifiers such as BOLD BINs.

## Before Rust: the Java parser

- 5.0.0 (2026-07): the Java implementation removed, the api alone left in Java.
- 4.x (2026): a new Java step pipeline with code inference; 4.2.0 is what Rust ported.
- 3.x (2017 to 2026): the model in its own `name-parser-api`, authorships parsed down to individual
  authors.
- 2.x (2014 to 2017): GBIF's regex parser, filling the `ParsedName` of the GBIF api.

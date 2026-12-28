# Parity gate: parse_name_json() must reproduce the core's `parsed` object exactly, so it is
# byte-comparable (after normalizing the warnings set) to the frozen golden snapshot
# testdata/golden/expected-parse.jsonl -- the same snapshot crates/nameparser-cli and nameparser-py
# validate against (regenerated from the Rust CLI). Skips cleanly if it isn't present.
testthat::test_that("parse_name_json matches the golden snapshot over the benchmark corpus", {
  root <- normalizePath(file.path(testthat::test_path(), "..", "..", "..", ".."))
  corpus <- file.path(root, "testdata", "benchmark-data.txt")
  oracle <- file.path(root, "testdata", "golden", "expected-parse.jsonl")
  testthat::skip_if_not(file.exists(oracle) && file.exists(corpus),
                        "oracle/corpus not present (see parse_golden.rs to regenerate)")
  # Neither is shipped in the CRAN tarball (they live at the repo root), so this test only ever
  # runs from a checkout -- but guard the Suggests dependency too, for checks run without them.
  testthat::skip_if_not_installed("jsonlite")

  # PlainTextReader rule: name is the text before the first TAB, trimmed; skip blank/# lines.
  raw <- readLines(corpus, warn = FALSE, encoding = "UTF-8")
  names_vec <- trimws(sub("\t.*$", "", raw))
  keep <- nzchar(names_vec) & !startsWith(raw, "#")
  names_vec <- names_vec[keep]

  expected <- readLines(oracle, warn = FALSE, encoding = "UTF-8")
  testthat::expect_equal(length(names_vec), length(expected))

  norm <- function(o) {
    # Normalize ONLY the warnings set (a set, so order-independent) before comparing.
    # Object key order is NOT normalized here — jsonlite::toJSON preserves the list's order —
    # so the compare relies on ParsedName's field-declaration order being pinned to match the
    # golden snapshot's key order by design (a core-crate wire-format guarantee). Net effect: a
    # genuine field/value difference fails; only warnings-set ordering is ignored.
    if (!is.null(o$warnings)) o$warnings <- sort(unlist(o$warnings))
    jsonlite::toJSON(o, auto_unbox = TRUE, null = "null")
  }
  mismatches <- 0L
  for (i in seq_along(names_vec)) {
    got <- jsonlite::fromJSON(parse_name_json(names_vec[i]), simplifyVector = FALSE)
    exp_line <- jsonlite::fromJSON(expected[i], simplifyVector = FALSE)
    # oracle rows are {"line":N,"input":..,"parsed":{..}} or {..,"error":{..}}
    if (!is.null(exp_line$parsed)) {
      if (norm(got) != norm(exp_line$parsed)) mismatches <- mismatches + 1L
    } else {
      if (is.null(got$error)) mismatches <- mismatches + 1L   # oracle errored; we parsed
    }
  }
  testthat::expect_equal(mismatches, 0L)
})

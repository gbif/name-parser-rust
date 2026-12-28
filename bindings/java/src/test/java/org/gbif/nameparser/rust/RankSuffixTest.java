// SPDX-License-Identifier: Apache-2.0
package org.gbif.nameparser.rust;

import org.gbif.nameparser.util.RankUtils;
import org.junit.jupiter.api.Test;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.TreeMap;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

/**
 * The Rust engine and name-parser-api each have a table of the rank the ending of a suprageneric name
 * tells: {@code rank_utils::suffices_rank_map} and {@link RankUtils#SUFFICES_RANK_MAP}, which
 * {@code RankUtils.inferRank} uses. They drifted: the engine no longer took Escherichia for a
 * class by its -ia, the api had not. {@code crates/nameparser/resources/rank-suffixes.tsv} lists what
 * both must hold, in order. The crate tests the Rust table against it, this test the Java one.
 */
class RankSuffixTest {

  private static final File SHARED =
      new File(System.getProperty("nameparser.resources.dir", "../../crates/nameparser/resources"),
          "rank-suffixes.tsv");

  /**
   * What the api up to 6.0.2 lists on top: endings that many genera share. Remove this, and its use
   * below, with the update of the api in the pom.
   */
  private static final List<String> ONLY_IN_API_6_0_2 = List.of(
      "BACTERIAL\tia\tCLASS",
      "BOTANICAL\tacea\tSUPERFAMILY",
      "BOTANICAL\taria\tINFRAORDER",
      "ZOOLOGICAL\tina\tSUBTRIBE");

  @Test
  void rankSuffixesMatchNameParserApi() throws IOException {
    assertTrue(SHARED.isFile(), "rank suffixes not found: " + SHARED.getAbsolutePath()
        + " -- set -Dnameparser.resources.dir=<repo>/crates/nameparser/resources");
    List<String> rust = Files.readAllLines(SHARED.toPath(), StandardCharsets.UTF_8).stream()
        .filter(l -> !l.isEmpty() && !l.startsWith("#"))
        .toList();

    List<String> api = new ArrayList<>();
    // by the name of the code, as in the file
    var byCode = new TreeMap<String, List<String>>();
    RankUtils.SUFFICES_RANK_MAP.forEach((code, suffixes) -> suffixes.forEach((suffix, rank) ->
        byCode.computeIfAbsent(code.name(), k -> new ArrayList<>())
            .add(code + "\t" + suffix + "\t" + rank)));
    byCode.values().forEach(api::addAll);

    if ("6.0.2".equals(RankUtils.class.getPackage().getImplementationVersion())) {
      assertTrue(api.containsAll(ONLY_IN_API_6_0_2), "name-parser-api 6.0.2 lists " + api);
      api.removeAll(ONLY_IN_API_6_0_2);
    }
    assertEquals(String.join("\n", rust), String.join("\n", api), SHARED.getName()
        + " differs from name-parser-api's RankUtils.SUFFICES_RANK_MAP -- change both, and"
        + " rank_utils::suffices_rank_map in crates/nameparser/src/model/enums.rs");
  }
}

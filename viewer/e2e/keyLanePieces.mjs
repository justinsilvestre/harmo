// Writes the analysis documents that the Key lane's tests read (src/testing/keyLanePieces.json) again
// from `harmo analyze --json`: a few pieces, each under the default search and under the listener-state search.
//
//   npm run key-lane-pieces -- [--harmo PATH] [--data DIR]
//
// The harmo binary defaults to ../target/release/harmo and the data directory to ../data. Only what the lanes read
// is kept: the rule catalog is left out; of the readings and what was offered for them, so are the traces, findings and
// rank histories, and of the chords offered only the figures that the Roman numerals add beside the readings are kept.
// Numbers are rounded to three decimals.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const FILE = "src/testing/keyLanePieces.json";
const chorale = (number) =>
  `early-choral-bach-johann-sebastian-chorales-${String(number).padStart(3, "0")}`;
/** The pieces, by their id in the corpus manifest or as a score file of the repository. */
const PIECES = [
  { name: "chorale001", piece: chorale(1) },
  { name: "chorale010", piece: chorale(10) },
  { name: "chorale012", piece: chorale(12) },
  { name: "modulation", score: "../tests/fixtures/modulation.musicxml" },
];
/** The searches each piece is analysed with. */
const ENGINES = {
  default: [],
  listener: ["--listener-state", "1", "--offer-by-states", "1"],
};
/** Fields of the readings and what was offered for them that no lane reads, left out to keep the file small. */
const DROPPED = new Set([
  "trace",
  "findings",
  "remembered",
  "following",
  "rank_history",
  "rank_histories_by_layer",
  "pruned_alternatives",
  "evidence",
  "revisions",
  "keys",
  "secondary",
  "category",
]);
/** The flags of a chord offered that the Roman numerals add as a figure beside the readings. */
const ADDED = [
  "heard_at_beat",
  "rootless",
  "subdominant_sixth",
  "without_seventh",
  "arpeggiated_bass",
  "bass_at_moment",
];

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : fallback;
};
const harmo = option("--harmo", "../target/release/harmo");
const data = option("--data", "../data");
const manifest = JSON.parse(readFileSync(join(data, "manifest.json"), "utf8"));

const documents = {};
for (const { name, piece, score } of PIECES) {
  const file = score ?? join(data, manifest.find((entry) => entry.id === piece).score);
  for (const [engine, flags] of Object.entries(ENGINES)) {
    const json = execFileSync(harmo, ["analyze", file, "--json", ...flags], {
      maxBuffer: 1 << 30,
      encoding: "utf8",
    });
    const document = JSON.parse(json);
    for (const field of ["segments", "moments", "held_starts"])
      document[field] = compact(document[field]);
    documents[`${name} ${engine}`] = { ...document, rules: [], sources: [] };
  }
}
writeFileSync(FILE, JSON.stringify(documents));
console.log(`wrote ${FILE}`);

function compact(value) {
  if (Array.isArray(value)) return value.map(compact);
  if (typeof value === "number") return Math.round(value * 1000) / 1000;
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.entries(value)
      .filter(([key]) => !DROPPED.has(key))
      .map(([key, field]) => [
        key,
        compact(
          key === "chords" ? field.filter((chord) => ADDED.some((flag) => chord[flag])) : field,
        ),
      ]),
  );
}

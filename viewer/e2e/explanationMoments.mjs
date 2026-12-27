// Writes the fixed explanation moments (src/testing/explanationMoments.json) again from `harmo analyze --json`
// and shows how their explanations change, as a diff of the text the explanation tests read.
//
//   npm run moments -- [--harmo PATH] [--data DIR] [--write]
//
// Without --write it only shows the diff. The harmo binary defaults to ../target/release/harmo and the data
// directory to ../data.
import { build } from "esbuild";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const FILE = "src/testing/explanationMoments.json";
const K545 = "piano-sonatas-mozart-wolfgang-amadeus-k545-1";
const chorale = (number) =>
  `early-choral-bach-johann-sebastian-chorales-${String(number).padStart(3, "0")}`;
/** Each moment's piece and the time it explains, in quarter notes. */
const MOMENTS = {
  k545: { piece: K545, time: 57 },
  chorale003: { piece: chorale(3), time: 10 },
  chorale007: { piece: chorale(7), time: 106 },
  pivot: { piece: chorale(10), time: 35 },
  suspension: { piece: chorale(25), time: 21 },
  applied: { piece: chorale(12), time: 17 },
  change: { piece: K545, time: 52 },
};

const args = process.argv.slice(2);
const option = (name, fallback) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : fallback;
};
const harmo = option("--harmo", "../target/release/harmo");
const data = option("--data", "../data");

const old = JSON.parse(readFileSync(FILE, "utf8"));
const fresh = written(old);
const work = mkdtempSync(join(tmpdir(), "harmo-moments-"));
try {
  const texts = await renderer(work);
  const [before, after] = [texts(old), texts(fresh)];
  let changed = 0;
  for (const name of Object.keys(MOMENTS)) {
    if (before[name] === after[name]) continue;
    changed += 1;
    writeFileSync(join(work, `${name}.before`), before[name] ?? "");
    writeFileSync(join(work, `${name}.after`), after[name] ?? "");
    const diff = spawnSync("diff", ["-u", `${name}.before`, `${name}.after`], {
      cwd: work,
      encoding: "utf8",
    });
    console.log(diff.stdout);
  }
  const dataChanged = JSON.stringify(old) !== JSON.stringify(fresh);
  console.log(
    changed > 0
      ? `${changed} of the ${Object.keys(MOMENTS).length} explanations change.`
      : `The explanations are unchanged${dataChanged ? ", though the data they are written from changed" : ""}.`,
  );
  if (args.includes("--write")) {
    writeFileSync(FILE, JSON.stringify(fresh));
    console.log(`wrote ${FILE}`);
  } else if (dataChanged) {
    console.log("npm run moments -- --write saves the new data.");
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}

/** Builds the moments again from the analysis documents of their pieces. */
function written(previous) {
  const manifest = JSON.parse(readFileSync(join(data, "manifest.json"), "utf8"));
  const documents = new Map();
  const documentOf = (piece) => {
    if (!documents.has(piece)) {
      const entry = manifest.find((p) => p.id === piece);
      const json = execFileSync(harmo, ["analyze", join(data, entry.score), "--json"], {
        maxBuffer: 1 << 30,
        encoding: "utf8",
      });
      documents.set(piece, JSON.parse(json));
    }
    return documents.get(piece);
  };
  const result = {};
  const cited = new Set();
  let catalog = { rules: [], sources: [] };
  for (const [name, { piece, time }] of Object.entries(MOMENTS)) {
    const document = documentOf(piece);
    result[name] = moment(document, time, previous[name]);
    collectRules(result[name], cited);
    catalog = { rules: document.rules, sources: document.sources };
  }
  const rules = catalog.rules
    .filter((rule) => cited.has(rule.id))
    .map(({ id, citations, principles }) => ({ id, citations, principles }));
  return { _catalog: { rules, sources: catalog.sources }, ...result };
}

/** The moment at `time` in a document, inspecting the reading the previous data inspected where it is offered. */
function moment(document, time, previous) {
  const span = document.segments.find((s) => s.start <= time + 1e-6 && time < s.end - 1e-6);
  const offers = span.offered.joint;
  const named = (reading) => `${reading.figure} in ${reading.key}`;
  const wanted = previous?.offers[previous.inspected]?.reading;
  const at = (reading) => offers.findIndex((offer) => named(offer.reading) === named(reading));
  const inspected = [wanted && at(wanted), at(span.reading), 0].find(
    (index) => index !== undefined && index >= 0,
  );
  const segment = {
    start: span.start,
    end: span.end,
    measure: span.measure,
    reading: span.reading,
    revisions: span.revisions ?? [],
  };
  const last = Math.max(0, ...slicesNamed({ offers, segment }));
  const slices = document.slices.slice(0, last + 1);
  const measureStarts = {};
  for (const slice of document.slices) measureStarts[slice.measure] ??= slice.start;
  return {
    inspected,
    offers,
    measureStarts,
    sliceMeasures: Object.fromEntries(slices.map((slice, index) => [index, slice.measure])),
    sliceStarts: Object.fromEntries(slices.map((slice, index) => [index, slice.start])),
    segment,
    cadences: document.cadences.top,
    offeredCadences: document.cadences.offered.map(
      ({ kind, key, slice, time, measure, status, is_clear, heard_by }) => ({
        ...{ kind, key, slice, time, measure, status, is_clear, heard_by },
      }),
    ),
    offeredPhrases: document.phrases.offered.map(({ slice, time, measure, heard_by }) => ({
      ...{ slice, time, measure, heard_by },
    })),
  };
}

/** Every slice index that a value names, under the keys that hold slices. */
function slicesNamed(value) {
  if (Array.isArray(value)) return value.flatMap(slicesNamed);
  if (value === null || typeof value !== "object") return [];
  return Object.entries(value).flatMap(([key, inner]) =>
    ["slice", "last_slice", "beam_slice"].includes(key) && typeof inner === "number"
      ? [inner]
      : slicesNamed(inner),
  );
}

/** Adds every rule a value names to `cited`. */
function collectRules(value, cited) {
  if (Array.isArray(value)) return value.forEach((inner) => collectRules(inner, cited));
  if (value === null || typeof value !== "object") return;
  for (const [key, inner] of Object.entries(value)) {
    if ((key === "rule" || key === "memory") && typeof inner === "string") cited.add(inner);
    else collectRules(inner, cited);
  }
}

/** Bundles the moments' text writer for Node and returns it. */
async function renderer(work) {
  const outfile = join(work, "moments.cjs");
  await build({
    entryPoints: ["src/testing/explanationMoments.ts"],
    outfile,
    bundle: true,
    platform: "node",
    format: "cjs",
    logLevel: "error",
  });
  return createRequire(import.meta.url)(outfile).momentTexts;
}

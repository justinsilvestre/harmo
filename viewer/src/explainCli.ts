// The script behind `harmo explain`: reads the analysis document, the moment to explain with the readings
// offered there, and, for a reading not offered, why not, on standard input, and prints the teacher's
// explanation as the whole-piece inspector gives it. With `sources` it adds, after
// each sentence, the rules and the citations it is written from; with `code`, where in the source those
// rules are registered and the search's own decisions that shaped what is offered there.
import type {
  AnalysisDocument,
  JointOffer,
  Reading,
  Revision,
  RuleFinding,
} from "./analysisDocument";
import { catalogOf } from "./catalog";
import { explanation } from "./wording/explanation";
import { preferredSection } from "./wording/preferredWords";
import { isSameReading } from "./wording/readingWords";
import type { ExplanationSection, Sentence, Source } from "./wording/explanationTypes";

interface Decision {
  name: string;
  detail: string;
  code: string;
}

/** The moment explained: the slice that holds it, the readings offered for it and how its hearing changed later. */
interface Moment {
  slice: number;
  time: number;
  offered: { joint: JointOffer[] };
  revisions: Revision[];
}

interface Request {
  document: AnalysisDocument;
  /** The span ranked first at the end that holds the moment. */
  segment: number;
  moment: Moment;
  reading: string | null;
  /** Why the reading asked about is not offered at the moment, as its trace says, when it is not. */
  unoffered: string | null;
  sources: boolean;
  code: boolean;
  decisions: Decision[];
  /**
   * How many quarter notes after the moment the states are held from which the readings offered are read, and how many
   * the bench waits, with how many pass before the readings can be given.
   */
  lags: { offer: number; settled: number; early: number; given: number; early_given: number };
  /** The readings offered at the listener's own delay, each with its rank, where the readings explained are read later. */
  early: RankedReading[] | null;
}

/** A reading offered, with its rank among those offered, from 1. */
interface RankedReading {
  reading: Reading;
  rank?: number;
}

function main(request: Request): string[] {
  const { document, moment } = request;
  const { unoffered } = request;
  const segment = { ...document.segments[request.segment]!, revisions: moment.revisions };
  const offered = moment.offered.joint;
  const offers = offered;
  const named = (offer: (typeof offers)[number]) =>
    [offer.reading.figure, `${offer.reading.figure} in ${offer.reading.key}`].includes(
      request.reading ?? "",
    );
  const inspected = unoffered
    ? offers.length
    : request.reading
      ? offers.findIndex(named)
      : offers.findIndex((offer) => isSameReading(offer.reading, segment.reading));
  const starts = (document.slices ?? []).map((slice) => slice);
  const measures = new Map<string, number>();
  for (const slice of starts)
    if (!measures.has(slice.measure)) measures.set(slice.measure, slice.start);
  const ordered = [...measures.entries()].sort((a, b) => a[1] - b[1]);
  const beatOf = (time: number) => {
    const found = ordered.findLast(([, start]) => start <= time + 1e-6);
    return found && { measure: found[0], beat: 1 + time - found[1] };
  };
  const place = (time: number) => {
    const at = beatOf(time);
    return at ? `m. ${at.measure}, beat ${Math.round(at.beat * 100) / 100}` : String(time);
  };
  const catalog = catalogOf(document);
  const input = {
    offers,
    inspected,
    beatOf,
    measureOf: (slice: number) => document.slices?.[slice]?.measure,
    timeOf: (slice: number) => document.slices?.[slice]?.start,
    principle: (rule: string, about: string) => catalog.principle(rule, about),
  };
  const name = request.reading ?? `${segment.reading.figure} in ${segment.reading.key}`;
  const why = unoffered ? unofferedSection(unoffered) : null;
  const explained = offers[inspected]
    ? explanation(input, { document, segment, place: (time) => place(time) })
    : [offeredSection(offered), preferredSection(input)].filter((section) => section !== null);
  const sections: ExplanationSection[] = why ? [why, ...explained] : explained;
  const heading = unoffered
    ? `${name} (not offered here)`
    : `${offers[inspected]!.reading.figure} in ${offers[inspected]!.reading.key}`;
  const lines = [`${heading}, ${place(moment.time)}`, delayLine(request, offered), ""];
  const stated = new Set<string>();
  const references = numberedReferences();
  const restated = restatements();
  const ruleOf = (source: Source): string | undefined => {
    if (source.kind === "finding") {
      const offer = offers[source.offer]!;
      const findings: RuleFinding[] =
        source.following === undefined
          ? offer.findings!
          : offer.following![source.following]!.findings;
      return findings[source.finding]?.rule;
    }
    if (source.kind === "revision")
      return segment.revisions?.[source.revision]?.rules[source.rule]?.rule;
    if (source.kind === "memory") return source.memory;
    if (source.kind === "order") return source.comparison;
    return undefined;
  };
  for (const section of sections) {
    lines.push(section.title.toUpperCase());
    const main = section.sentences.filter((sentence) => !sentence.more);
    const more = section.sentences.filter((sentence) => sentence.more);
    const shown = [...main, ...more].filter((sentence) => !restated.repeats(sentence));
    for (const sentence of shown) {
      if (sentence === shown.find((s) => s.more)) lines.push("More reasons:");
      const why =
        sentence.why && !stated.has(sentence.why.text)
          ? ` ${sentence.why.text.replace(/\.$/, "")} (${sentence.why.reference}).`
          : "";
      if (sentence.why) stated.add(sentence.why.text);
      lines.push(`${sentence.more ? "  - " : ""}${sentence.text}${why}`);
      if (!request.sources && !request.code) continue;
      const rules = [...new Set(sentence.sources.flatMap((source) => ruleOf(source) ?? []))];
      const records = [...new Set(sentence.sources.filter((s) => !ruleOf(s)).map((s) => s.kind))];
      for (const id of rules) {
        const rule = document.rules.find((r) => r.id === id);
        const numbers = (rule?.citations ?? []).map((c) =>
          references.number(`${c.source} ${c.locator}`),
        );
        const cited = request.sources && numbers.length > 0 ? ` [${numberList(numbers)}]` : "";
        const code = request.code && rule?.location ? ` · ${rule.location}` : "";
        lines.push(`    ${id}${cited}${code}`);
      }
      for (const kind of records) lines.push(`    (${kind} record of the document)`);
    }
    if (section.table) {
      lines.push(`  | ${section.table.columns.join(" | ")}`);
      for (const row of section.table.rows)
        lines.push(`  ${row.answer} | ${row.cells.join(" | ")}`);
    }
    lines.push("");
  }
  if (references.cited.length > 0) {
    lines.push("REFERENCES");
    references.cited.forEach((citation, index) => lines.push(`[${index + 1}] ${citation}`));
    lines.push("");
  }
  if (request.code) {
    lines.push("SEARCH DECISIONS");
    for (const decision of request.decisions)
      lines.push(`${decision.name}: ${decision.detail} · ${decision.code}`);
  }
  return lines;
}

/**
 * Tells a sentence that says nothing new: one printed before word for word, or one that says again of notes
 * already said to lie outside the chord of the same reading that they do.
 */
function restatements() {
  const texts = new Set<string>();
  const outside = new Set<string>();
  const repeats = (sentence: Sentence): boolean => {
    if (texts.has(sentence.text)) return true;
    texts.add(sentence.text);
    if (!sentence.text.includes("outside the chord")) return false;
    const offer = sentence.sources.find((source) => source.kind === "finding")?.offer;
    const keys = sentence.notes
      .filter((note) => note.role === "nonchord")
      .map((note) => `${offer}|${note.onset}|${note.part}|${note.name}`);
    if (offer === undefined || keys.length === 0) return false;
    const isKnown = keys.every((key) => outside.has(key));
    keys.forEach((key) => outside.add(key));
    return isKnown;
  };
  return { repeats };
}

/** The citations given so far, each numbered once in the order first cited. */
function numberedReferences() {
  const cited: string[] = [];
  const number = (citation: string) => {
    const index = cited.indexOf(citation);
    return index >= 0 ? index + 1 : cited.push(citation);
  };
  return { cited, number };
}

/** Writes reference numbers, joining runs of three or more consecutive numbers as "4–7". */
function numberList(numbers: number[]): string {
  const sorted = [...new Set(numbers)].sort((a, b) => a - b);
  const runs: number[][] = [];
  for (const n of sorted) {
    const last = runs.at(-1);
    if (last && last.at(-1) === n - 1) last.push(n);
    else runs.push([n]);
  }
  return runs
    .flatMap((run) => (run.length >= 3 ? [`${run[0]}–${run.at(-1)}`] : run.map(String)))
    .join(", ");
}

/** Says when the readings offered are read and can be given, and what was offered at the listener's own delay if that differs. */
function delayLine(request: Request, offered: JointOffer[]): string {
  const { offer, settled, early, given, early_given } = request.lags;
  const when =
    offer === settled
      ? `Offered as the bench judges them, from the interpretations held ${quarters(offer)} after the moment, and known once ${quarters(given)} have been heard, by rank: `
      : `Offered from the interpretations held ${quarters(offer)} after the moment (the bench judges those held ${quarters(settled)} after), and known once ${quarters(given)} have been heard, by rank: `;
  const line = `${when}${rankedNames(offered)}.`;
  return request.early
    ? `${line} From those held ${quarters(early)} after, known once ${quarters(early_given)} have been heard: ${rankedNames(request.early)}.`
    : line;
}

/**
 * Names the readings offered by rank, readings that share a rank together: "1 V⁴₂ in A; 2 V in A, vii°⁶₄ in A
 * (equally likely)".
 */
function rankedNames(offered: RankedReading[]): string {
  if (offered.length === 0) return "nothing";
  const byRank = new Map<number, string[]>();
  offered.forEach((offer, index) => {
    const rank = offer.rank ?? index + 1;
    byRank.set(rank, [
      ...(byRank.get(rank) ?? []),
      `${offer.reading.figure} in ${offer.reading.key}`,
    ]);
  });
  const rank = ([rank, names]: [number, string[]]) =>
    `${rank} ${names.join(", ")}${names.length > 1 ? " (equally likely)" : ""}`;
  return [...byRank].map(rank).join("; ");
}

function quarters(count: number): string {
  return count === 1 ? "one quarter note" : `${Math.round(count * 100) / 100} quarter notes`;
}

/** Says why a reading is not offered, in the words of its trace. */
function unofferedSection(reason: string): ExplanationSection {
  return {
    title: "Why this reading is not offered",
    sentences: [{ text: reason, sources: [], notes: [] }],
  };
}

/** Lists the readings offered by rank, for a moment whose asked-for reading the search never held. */
function offeredSection(offered: JointOffer[]): ExplanationSection {
  const text =
    offered.length > 0
      ? `The readings offered here, by rank, are ${rankedNames(offered)}.`
      : "No reading is offered here.";
  return { title: "The readings offered", sentences: [{ text, sources: [], notes: [] }] };
}

/** The parts of Node's standard input that the script reads. */
interface Stdin {
  setEncoding(encoding: string): void;
  on(event: "data", listener: (chunk: string) => void): void;
  on(event: "end", listener: () => void): void;
}
const stdin = (globalThis as unknown as { process: { stdin: Stdin } }).process.stdin;
let input = "";
stdin.setEncoding("utf8");
stdin.on("data", (chunk) => (input += chunk));
stdin.on("end", () => {
  console.log(main(JSON.parse(input) as Request).join("\n"));
});

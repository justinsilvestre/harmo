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
import { developerExplanation, explanation } from "./wording/explanation";
import { capitalized } from "./wording/grammar";
import { isSameReading, readingInKey } from "./wording/readingWords";
import type { Rival } from "./wording/anotherHearing";
import { readingDescription } from "./wording/readingDescription";
import type { ExplanationSection, Sentence, Source } from "./wording/explanationTypes";
import type { Merge } from "./wording/explanationMerge";
import {
  type Unoffered,
  mergedOfferSection,
  unofferedSection,
  withForced,
} from "./wording/explanationUnoffered";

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
  /** Why the reading asked about is not offered at the moment, when it is not. */
  unoffered: Unoffered | null;
  /** For a reading offered from a hearing merged away at a new chord since the moment, how that chord followed another. */
  merged: Merge | null;
  sources: boolean;
  code: boolean;
  decisions: Decision[];
  /** How many quarter notes after the moment the readings offered are read, and how many the bench waits. */
  lags: { offer: number; settled: number; early: number };
  /** The readings offered at the listener's own delay, where the readings explained are read later. */
  early: Reading[] | null;
  /** For an offered reading, the other reading the explanation argues against, compared as one not offered. */
  rival: { reading: Reading; why: Unoffered } | null;
}

function main(request: Request): string[] {
  const { document, moment } = request;
  const unoffered = request.unoffered && withForced(request.unoffered);
  const segment = { ...document.segments[request.segment]!, revisions: moment.revisions };
  const offered = moment.offered.joint;
  const offers = unoffered?.offer ? [...offered, unoffered.offer] : offered;
  const named = (offer: (typeof offers)[number]) =>
    [offer.reading.figure, `${offer.reading.figure} in ${offer.reading.key}`].includes(
      request.reading ?? "",
    );
  const inspected = unoffered
    ? offers.length - (unoffered.offer ? 1 : 0)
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
  const rivalWhy = request.rival?.why;
  const rivalRules = rivalWhy?.merge?.rules ?? rivalWhy?.rules ?? [];
  const rival: Rival | undefined =
    rivalWhy?.offer && !unoffered
      ? { offer: rivalWhy.offer, rules: rivalRules, first: rivalWhy.merge?.after ?? rivalWhy.first }
      : undefined;
  const input = {
    offers,
    inspected,
    beatOf,
    measureOf: (slice: number) => document.slices?.[slice]?.measure,
    timeOf: (slice: number) => document.slices?.[slice]?.start,
    principle: (rule: string, about: string) => catalog.principle(rule, about),
    rival,
  };
  const name = request.reading ?? `${segment.reading.figure} in ${segment.reading.key}`;
  const context = {
    name,
    margin: document.offer_settings.margin,
    count: document.offer_settings.count,
    place: (time: number) => place(time),
    summary: (rule: string) => catalog.rule(rule)?.summary,
  };
  const inspectedOffer = offers[inspected];
  const why = unoffered
    ? unofferedSection(input, unoffered, context)
    : request.merged && inspectedOffer && request.code
      ? mergedOfferSection(input, request.merged, inspectedOffer, context)
      : null;
  const hindsight = { document, segment, place: (time: number) => place(time) };
  const explained = !inspectedOffer
    ? [offeredSection(offered)]
    : unoffered
      ? developerExplanation(input, hindsight)
      : explanation(input);
  const sections: ExplanationSection[] = why ? [why, ...explained] : explained;
  const lines =
    unoffered || !inspectedOffer
      ? [`${name} (not offered here), ${place(moment.time)}`, delayLine(request, offered), ""]
      : [
          `${readingInKey(inspectedOffer.reading)}, ${place(moment.time)}: ${readingDescription(inspectedOffer.reading)}`,
          "",
        ];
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
    if (source.kind === "unoffered") return unoffered?.rules[source.rule]?.rule;
    if (source.kind === "rival") return rivalRules[source.rule]?.rule;
    if (source.kind === "merge")
      return (unoffered?.merge ?? request.merged ?? undefined)?.rules[source.rule]?.rule;
    if (source.kind === "memory") return source.memory;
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

/** Says when the readings offered are read, and what was offered at the listener's own delay if that differs. */
function delayLine(request: Request, offered: JointOffer[]): string {
  const { offer, settled, early } = request.lags;
  const names = (readings: Reading[]) =>
    readings.length > 0
      ? readings.map((reading) => `${reading.figure} in ${reading.key}`).join(", ")
      : "nothing";
  const when =
    offer === settled
      ? `Offered as the bench judges them, ${quarters(offer)} after the moment: `
      : `Offered ${quarters(offer)} after the moment (the bench judges them ${quarters(settled)} after): `;
  const line = `${when}${names(offered.map((o) => o.reading))}.`;
  return request.early
    ? `${line} ${capitalized(quarters(early))} after: ${names(request.early)}.`
    : line;
}

function quarters(count: number): string {
  return count === 1 ? "one quarter note" : `${count} quarter notes`;
}

/** Lists the readings offered, for a moment whose asked-for reading the search never held. */
function offeredSection(offered: JointOffer[]): ExplanationSection {
  const names = offered.map((offer) => `${offer.reading.figure} in ${offer.reading.key}`);
  const text =
    names.length > 0
      ? `The readings offered here are ${names.join(", ")}.`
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

import type { AnalysisDocument, JointOffer, RuleFinding } from "../analysisDocument";
import { el } from "../dom/element";
import { explanation } from "../wording/explanation";
import type { Hindsight } from "../wording/explanationHindsight";
import { noteWords } from "../wording/explanationNotes";
import type { ExplanationSection, Sentence, Source } from "../wording/explanationTypes";
import type { InspectorContext } from "./inspectorContext";
import { NOTES_EVENT } from "../mount/noteHighlight";
import { section, signed } from "./parts";
import { ruleDetails, ruleName } from "./ruleDetails";

/**
 * Builds the teacher's explanation of the readings offered for a chord, with a mark after each sentence
 * that leads to the findings it is written from, listed one click away in the developer's view.
 * Returns nothing when the offers carry no findings.
 */
export function explanationView(
  context: InspectorContext,
  offers: JointOffer[],
  inspected: number,
  hindsight?: Omit<Hindsight, "place">,
): HTMLElement[] {
  if (inspected < 0 || !offers[inspected]?.findings) return [];
  const input = {
    offers,
    inspected,
    beatOf: (time: number) => context.beatOf?.(time),
    measureOf: (slice: number) => context.document.slices?.[slice]?.measure,
    timeOf: (slice: number) => context.document.slices?.[slice]?.start,
    principle: (rule: string, about: string) => context.catalog.principle(rule, about),
  };
  const sections = explanation(input);
  const marks = new Map<string, number>();
  const sources: Source[][] = [];
  const markOf = (source: Source) => {
    const key = markKey(offers, source);
    if (!marks.has(key)) {
      marks.set(key, marks.size + 1);
      sources.push([]);
    }
    const mark = marks.get(key)!;
    const group = sources[mark - 1]!;
    if (!group.some((other) => JSON.stringify(other) === JSON.stringify(source)))
      group.push(source);
    return mark;
  };
  const developer = el("details", "insp-dev");
  const stated = new Set<string>();
  const nodes = sections.map((item) => sectionView(item, markOf, developer, stated));
  developer.append(
    el("summary", "", "Rules and findings behind each sentence (developer's view)"),
    el(
      "ol",
      "insp-dev-rows",
      sources.map((group, index) => sourceRow(context, offers, group, index + 1, hindsight)),
    ),
  );
  return [...nodes, developer];
}

/**
 * Puts the earlier inspector sections, kept for comparison, under a fold after the explanation,
 * or shows them as before where there is no explanation.
 */
export function withEarlierSections(
  explained: HTMLElement[],
  earlier: HTMLElement[],
): HTMLElement[] {
  if (explained.length === 0) return earlier;
  const fold = el("details", "insp-earlier", [
    el("summary", "", "Earlier inspector sections, for comparison"),
    ...earlier,
  ]);
  return [...explained, fold];
}

/** Writes a section: its sentences in a paragraph, its further reasons behind a "more reasons" disclosure, and its table. */
function sectionView(
  item: ExplanationSection,
  markOf: (source: Source) => number,
  developer: HTMLDetailsElement,
  stated: Set<string>,
): HTMLElement {
  const paragraph = (sentences: Sentence[]) =>
    el(
      "p",
      "",
      sentences.flatMap((s) => [...sentenceNodes(s, markOf, developer, stated), " "]),
    );
  const main = item.sentences.filter((s) => !s.more);
  const more = item.sentences.filter((s) => s.more);
  const fold =
    more.length > 0
      ? el("details", "insp-more", [
          el("summary", "", "More reasons"),
          ...more.map((s) => paragraph([s])),
        ])
      : null;
  return section(item.title, [
    main.length > 0 ? paragraph(main) : null,
    fold,
    item.table ? tableView(item.table) : null,
  ]);
}

function sentenceNodes(
  item: Sentence,
  markOf: (source: Source) => number,
  developer: HTMLDetailsElement,
  stated: Set<string>,
): (Node | string)[] {
  const numbers = [...new Set(item.sources.map(markOf))];
  const links = numbers.map((n, i) => {
    const link = el("a", "insp-mark", String(n), { href: `#insp-dev-${n}` });
    link.addEventListener("click", (event) => {
      event.preventDefault();
      developer.open = true;
      const row = developer.querySelector(`[data-mark="${n}"]`);
      row?.scrollIntoView({ block: "nearest" });
      row?.classList.add("insp-dev-flash");
      setTimeout(() => row?.classList.remove("insp-dev-flash"), 1200);
    });
    return i === 0 ? link : el("span", "", [",", link]);
  });
  const text = el(
    "span",
    item.notes.length > 0 ? "insp-sentence has-notes" : "insp-sentence",
    item.text,
  );
  if (item.notes.length > 0) {
    const ask = (notes: Sentence["notes"]) =>
      text.dispatchEvent(new CustomEvent(NOTES_EVENT, { bubbles: true, detail: notes }));
    text.addEventListener("mouseenter", () => ask(item.notes));
    text.addEventListener("mouseleave", () => ask([]));
  }
  const why = item.why && !stated.has(item.why.text) ? item.why : undefined;
  if (why) stated.add(why.text);
  const reason = why
    ? [" ", el("span", "insp-why", `${why.text.replace(/\.$/, "")} (${why.reference}).`)]
    : [];
  return [text, el("sup", "insp-marks", links), ...reason];
}

function tableView(table: NonNullable<ExplanationSection["table"]>): HTMLElement {
  return el("table", "insp-readings", [
    el("tr", "", [el("th", "", ""), ...table.columns.map((c) => el("th", "", c))]),
    ...table.rows.map((row) =>
      el("tr", "", [el("th", "", row.answer), ...row.cells.map((cell) => el("td", "", cell))]),
    ),
  ]);
}

/** Groups the findings of one rule in one reading under one mark. */
function markKey(offers: JointOffer[], source: Source): string {
  if (source.kind === "revision") return `revision ${source.revision} ${source.rule}`;
  if (source.kind !== "finding") return JSON.stringify(source);
  return `${source.offer} ${source.following ?? ""} ${findingOf(offers, source).rule}`;
}

/** The finding a source points to, in an offer's own segment or in one that follows it. */
function findingOf(
  offers: JointOffer[],
  source: Extract<Source, { kind: "finding" }>,
): RuleFinding {
  const offer = offers[source.offer]!;
  return source.following === undefined
    ? offer.findings![source.finding]!
    : offer.following![source.following]!.findings[source.finding]!;
}

/** Describes what a mark leads to: a rule's findings in one reading, a key change, a cadence, a rank history or what a reading remembered. */
function sourceRow(
  context: InspectorContext,
  offers: JointOffer[],
  group: Source[],
  mark: number,
  hindsight?: Omit<Hindsight, "place">,
): HTMLElement {
  const document: AnalysisDocument = context.document;
  const row = (children: (Node | string | null)[]) =>
    el("li", "insp-dev-row", children, { "data-mark": String(mark), id: `insp-dev-${mark}` });
  const source = group[0]!;
  if (source.kind === "finding") {
    const offer = offers[source.offer]!;
    const findings = group.flatMap((s) => (s.kind === "finding" ? [findingOf(offers, s)] : []));
    const rule = findings[0]!.rule;
    const held =
      source.following === undefined ? offer.reading : offer.following![source.following]!.reading;
    const reading = `${held.figure} in ${held.key}`;
    const total = findings.reduce((sum, finding) => sum + finding.weighted, 0);
    const location = context.catalog.rule(rule)?.location;
    return row([
      ruleDetails(context.catalog, rule, [ruleName(rule), ` in ${reading}: ${signed(total)}`]),
      location ? el("p", "insp-note", `code: ${location}`) : null,
      ...findings.map((finding) =>
        el("p", "insp-note", `${finding.kind} · ${findingWords(context, finding)}`),
      ),
    ]);
  }
  if (source.kind === "revision") {
    const revision = hindsight?.segment.revisions?.[source.revision];
    const share = revision?.rules[source.rule];
    const what = `change of hearing at ${revision?.measure}: ${revision?.from.figure} in ${revision?.from.key} to ${revision?.to.figure} in ${revision?.to.key}`;
    if (!share) return row([el("b", "", what)]);
    return row([
      ruleDetails(context.catalog, share.rule, [
        ruleName(share.rule),
        ` in the ${what}: ${signed(share.amount)}`,
      ]),
      ...[
        ...share.to.map((f) => ["new", f] as const),
        ...share.from.map((f) => ["old", f] as const),
      ].map(([side, finding]) =>
        el("p", "insp-note", `${side} · ${finding.kind} · ${findingWords(context, finding)}`),
      ),
    ]);
  }
  if (source.kind === "keyChange") {
    const change = document.key_changes?.top[source.index];
    return row([
      el("b", "", `key change ${change?.from} to ${change?.to}`),
      ...(change?.trace ?? []).map((f) => el("p", "insp-note", `${f.rule}: ${f.found}`)),
    ]);
  }
  if (source.kind === "cadence") {
    const cadence = document.cadences.top[source.index];
    return row([
      el("b", "", `cadence ${cadence?.kind} in ${cadence?.key} at ${cadence?.time}`),
      ...(cadence?.trace ?? []).map((f) => el("p", "insp-note", `${f.rule}: ${f.found}`)),
    ]);
  }
  if (source.kind === "unoffered") return row([el("b", "", "rule share of a reading not offered")]);
  if (source.kind === "rival") return row([el("b", "", "rule share against another reading")]);
  if (source.kind === "merge")
    return row([el("b", "", "rule share of a lead-in into a new chord")]);
  const offer = offers[source.offer]!;
  if (source.kind === "memory") {
    const kind = source.memory;
    const reading = `${offer.reading.figure} in ${offer.reading.key}`;
    return row([
      ruleDetails(context.catalog, kind, [ruleName(kind), ` in ${reading}`]),
      el("p", "insp-note", JSON.stringify(offer.remembered)),
    ]);
  }
  const steps = offer.rank_history;
  const left = steps.find((step) => step.left_beam)?.left_beam;
  const last = steps.at(-1);
  return row([
    el("b", "", `rank history of ${offer.reading.figure} in ${offer.reading.key}`),
    el(
      "p",
      "insp-note",
      left
        ? `left the beam at m. ${left.measure} (${left.cause}, last rank ${left.last_rank})`
        : `last rank ${last?.rank ?? "none"}; still kept at the end`,
    ),
  ]);
}

/** Writes a finding's notes, conditions and values compactly. */
function findingWords(context: InspectorContext, finding: RuleFinding): string {
  const notes = (finding.found_notes ?? []).map(
    (note) =>
      `${noteWords(note.name)} ${note.role} (${context.place({ time: note.onset, measure: "" })})`,
  );
  const parts = [
    finding.slice === undefined ? "" : `slice ${finding.slice}`,
    notes.length > 0 ? `notes: ${notes.join("; ")}` : "",
    finding.conditions?.length
      ? `conditions: ${finding.conditions.map((c) => `${c.name} (${c.bears})`).join(", ")}`
      : "",
    finding.values ? `values: ${JSON.stringify(finding.values)}` : "",
    `raw ${finding.raw.toFixed(3)}, weighted ${finding.weighted.toFixed(3)}`,
  ];
  return parts.filter(Boolean).join(" · ");
}

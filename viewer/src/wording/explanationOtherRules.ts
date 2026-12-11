import { SUMMARY_IF_NO_PRINCIPLE } from "../catalog";
import { readingName } from "./explanationNotes";
import type { Question, QuestionKind } from "./explanationQuestions";
import type { ExplanationInput, ExplanationSection, Located, Sentence } from "./explanationTypes";
import { because, findingsOf, sentence } from "./explanationTypes";
import { amountWords, findingWords } from "./findingWords";

/**
 * The rules whose findings the explanation words in its own way. The findings of any other rule, such as a
 * rule on trial, are worded alike from what the finding records.
 */
const WORDED_RULES = new Set([
  "chord.compatibility",
  "chord.ornamental_dissonance",
  "chord.seventh_evidence",
  "chord.bass_note",
  "key.segment_profile",
  "key.context_profile",
  "key.signature",
  "key.modulation",
  "key.unconfirmed_departure",
  "key.held_departure",
  "function.diatonic_preference",
  "function.goal_reached",
]);

/** The questions that the rules of each topic bear on, by the prefix of the rule's id. */
const BEARS_ON: Record<string, QuestionKind[]> = {
  chord: ["chord", "change", "seventh", "bass"],
  key: ["key"],
  function: ["chord", "key"],
};

/** The most findings of one rule given one by one; the rest are counted. */
const MOST_FINDINGS = 4;

/**
 * Adds to a question's section, behind "more reasons", how much each rule without wording of its own counts
 * for each of the two readings compared, where the two differ. A rule is taken up by the first question its
 * topic bears on.
 */
export function withOtherRules(
  input: ExplanationInput,
  questions: Question[],
  question: Question,
  section: ExplanationSection | null,
): ExplanationSection | null {
  if (!section) return section;
  const [first, second] = question.pair;
  const rules = otherRules(input, [first, second]).filter(
    (rule) => questions.find((q) => bearsOn(rule, q.kind)) === question,
  );
  const added = rules.flatMap((rule) => comparison(input, rule, [first, second]));
  return { ...section, sentences: [...section.sentences, ...added] };
}

/** Writes the findings of the inspected reading by rules without wording of their own, all behind "more reasons". */
export function otherFindingsSection(input: ExplanationInput): ExplanationSection | null {
  const sentences = otherRules(input, [input.inspected]).flatMap((rule) =>
    ruleSentences(input, findingsOf(input, input.inspected, rule)),
  );
  return sentences.length > 0 ? { title: "Other findings", sentences } : null;
}

function otherRules(input: ExplanationInput, offers: number[]): string[] {
  const found = offers.flatMap((offer) => input.offers[offer]?.findings ?? []);
  return [...new Set(found.map((f) => f.rule))].filter((rule) => !WORDED_RULES.has(rule));
}

function bearsOn(rule: string, kind: QuestionKind): boolean {
  return (BEARS_ON[rule.split(".")[0]!] ?? []).includes(kind);
}

/** Says how much a rule counts for each of two readings, with its summary or principle, where the two differ. */
function comparison(input: ExplanationInput, rule: string, offers: [number, number]): Sentence[] {
  const found = offers.map((offer) => findingsOf(input, offer, rule));
  const [first, second] = found.map((list) => list.reduce((sum, f) => sum + f.finding.weighted, 0));
  if (Math.abs(first! - second!) < 1e-6) return [];
  const name = (offer: number) => readingName(input.offers[offer]!.reading);
  const other = amountWords(second!, name(offers[1])).replace(/^counts /, "");
  const text = `${rule} ${amountWords(first!, name(offers[0]))} and ${other}.`;
  const item = sentence(text, found.flat());
  return [{ ...withReason(input, item, found.flat()[0]!), more: true }];
}

/** Gives a sentence the principle its rule states for a finding's kind, or else the rule's summary. */
function withReason(input: ExplanationInput, item: Sentence, located: Located): Sentence {
  const rule = located.finding.rule;
  const stated = because(input, item, rule, located.finding.kind);
  return stated.why ? stated : because(input, item, rule, SUMMARY_IF_NO_PRINCIPLE);
}

/** Says how much a rule counts in all for the inspected reading, then what it found, finding by finding. */
function ruleSentences(input: ExplanationInput, found: Located[]): Sentence[] {
  const rule = found[0]!.finding.rule;
  const total = found.reduce((sum, f) => sum + f.finding.weighted, 0);
  const reading = readingName(found[0]!.reading);
  const count = found.length === 1 ? "one finding" : `${found.length} findings`;
  const head = sentence(`In all, ${rule} ${amountWords(total, reading)}, from ${count}.`, found);
  const each = found
    .slice(0, MOST_FINDINGS)
    .map((f) => sentence(findingWords(input, f), [f], f.finding.found_notes ?? []));
  const rest = found.slice(MOST_FINDINGS);
  const more = rest.length > 0 ? [sentence(`It found ${rest.length} more.`, rest)] : [];
  const items = [withReason(input, head, found[0]!), ...each, ...more];
  return items.map((item) => ({ ...item, more: true }));
}

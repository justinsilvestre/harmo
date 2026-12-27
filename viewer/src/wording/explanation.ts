import { listWords } from "./grammar";
import { type Hindsight, hindsightSections } from "./explanationHindsight";
import { figureWords, readingName } from "./explanationNotes";
import { otherFindingsSection, withOtherRules } from "./explanationOtherRules";
import { keyWords } from "./keyWords";
import { memorySection } from "./explanationMemory";
import { orderSection } from "./orderWords";
import { preferredSection } from "./preferredWords";
import { bassSection, changeSection, whichChordSection } from "./explanationOtherChord";
import { type Question, answerWords, offerQuestions } from "./explanationQuestions";
import type {
  ExplanationInput,
  ExplanationSection,
  ReadingTable,
  Sentence,
  Source,
} from "./explanationTypes";

/**
 * Explains the readings offered for a chord as a teacher would: the key the listener holds as it arrives,
 * then each question on which the readings disagree, with the evidence on each side and what would settle it,
 * then the readings as the answers to those questions. With hindsight, it adds how later music answers them.
 * Every sentence is written from findings that the document records for these readings.
 */
export function explanation(input: ExplanationInput, hindsight?: Hindsight): ExplanationSection[] {
  const questions = offerQuestions(input.offers, input.inspected);
  const asked = questions.flatMap((question) => {
    const section = withOtherRules(input, questions, question, questionSection(input, question));
    return section && section.sentences.length > 0 ? [section] : [];
  });
  const summary = summarySection(input, questions, asked);
  const later = hindsight ? hindsightSections(questions, hindsight) : [];
  const other = otherFindingsSection(input);
  const order = orderSection(input);
  const preferred = preferredSection(input);
  const sections = [
    memorySection(input, hindsight?.document),
    ...asked,
    summary,
    other,
    preferred,
    order,
    ...later,
  ].filter((section): section is ExplanationSection => section !== null);
  return condensed(sections, [...asked, ...later]);
}

/**
 * Gives each principle once, where it matters most, and cites sparingly: the sections are visited in the
 * order given, questions first, and each keeps in its text the principle of its first sentence that has
 * one not yet given. A folded reason keeps its own principle unless the text has given it.
 */
function condensed(
  sections: ExplanationSection[],
  order: ExplanationSection[],
): ExplanationSection[] {
  const stated = new Set<string>();
  const kept = new Map<ExplanationSection, ExplanationSection>();
  for (const section of order) {
    let given = false;
    const keep = (item: Sentence): Sentence => {
      if (!item.why) return item;
      const fresh = !stated.has(item.why.text) && (item.more || !given);
      if (!fresh) return { ...item, why: undefined };
      stated.add(item.why.text);
      if (!item.more) given = true;
      return item;
    };
    const main = new Map(section.sentences.filter((s) => !s.more).map((s) => [s, keep(s)]));
    const sentences = section.sentences.map((s) => main.get(s) ?? keep(s));
    kept.set(section, { ...section, sentences });
  }
  return sections.map((section) => kept.get(section) ?? section);
}

/** Names the key question by the two keys it asks between: "C major or G major?". */
function keyTitle(input: ExplanationInput, question: Question): string {
  const [first, second] = question.pair.map((offer) => keyWords(input.offers[offer]!.reading.key));
  return `${first} or ${second}?`;
}

/**
 * Writes a question's section: the chord, the place where the chord changes and the bass are written from
 * the findings of the readings; the key question starts empty, for the findings of other rules to add to.
 */
function questionSection(input: ExplanationInput, question: Question): ExplanationSection | null {
  if (question.kind === "chord") return whichChordSection(input, question);
  if (question.kind === "change") return changeSection(input, question);
  if (question.kind === "bass") return bassSection(input, question);
  if (question.kind === "key") return { title: keyTitle(input, question), sentences: [] };
  return null;
}

/** Gathers the readings as the answers to the questions: a table for two questions of two answers each. */
function summarySection(
  input: ExplanationInput,
  questions: Question[],
  asked: ExplanationSection[],
): ExplanationSection | null {
  if (asked.length < 2) return null;
  const sources: Source[] = asked.flatMap(
    (section) => section.sentences[0]?.sources.slice(0, 1) ?? [],
  );
  const name = (offer: number) => readingName(input.offers[offer]!.reading);
  const counted = questions.length === 2 && questions.every((q) => q.answers.length === 2);
  const text = counted
    ? `The two questions give ${countName(input.offers.length)} readings, one for each pair of answers: ${listWords(input.offers.map((_, offer) => name(offer)))}.`
    : `The ${countName(asked.length)} questions give ${countName(input.offers.length)} readings: ${listWords(input.offers.map((_, offer) => name(offer)))}.`;
  const table = counted ? readingTable(input, questions as [Question, Question]) : undefined;
  return { title: "The readings", sentences: [{ text, sources, notes: [] }], table };
}

function countName(count: number): string {
  return ["no", "one", "two", "three", "four", "five", "six"][count] ?? String(count);
}

/** Lays out the readings with a row for each answer to the second question and a column for each answer to the first. */
function readingTable(
  input: ExplanationInput,
  [columns, rows]: [Question, Question],
): ReadingTable {
  const label = (question: Question, value: string) => answerWords(input, question.kind, value);
  return {
    columns: columns.answers.map((answer) => label(columns, answer.value)),
    rows: rows.answers.map((row) => ({
      answer: label(rows, row.value),
      cells: columns.answers.map((column) => {
        const offer = row.offers.find((index) => column.offers.includes(index));
        return offer === undefined ? "" : figureWords(input.offers[offer]!.reading.figure);
      }),
    })),
  };
}

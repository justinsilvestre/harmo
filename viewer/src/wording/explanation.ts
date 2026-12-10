import { listWords } from "./grammar";
import { anotherHearingSection } from "./anotherHearing";
import { chordSection } from "./explanationChord";
import { guideChordSection } from "./guideChord";
import { type Hindsight, hindsightSections } from "./explanationHindsight";
import { figureWords, pitchName, readingName } from "./explanationNotes";
import { goalSentences } from "./explanationGoal";
import { otherFindingsSection, withOtherRules } from "./explanationOtherRules";
import { keySection } from "./explanationKey";
import { memorySection } from "./explanationMemory";
import { bassSection, changeSection, whichChordSection } from "./explanationOtherChord";
import { type Question, answerWords, offerQuestions } from "./explanationQuestions";
import { seventhSection } from "./explanationSeventh";
import type {
  ExplanationInput,
  ExplanationSection,
  ReadingTable,
  Sentence,
  Source,
} from "./explanationTypes";

/**
 * Guides a learner through the analysis of one reading at one place, as a textbook would: the chord, with its
 * nonchord tones named by kind, the key the music is in so far, and at most one other way the passage could be
 * heard, with the musical reasons against it. Every sentence is written from what the rules found.
 */
export function explanation(input: ExplanationInput): ExplanationSection[] {
  const sections = [
    guideChordSection(input),
    memorySection(input, true),
    anotherHearingSection(input),
  ];
  const kept = sections.filter((section): section is ExplanationSection => section !== null);
  return withPrinciplesOnce(kept);
}

/** Gives each principle once, where it is first called on: a guide argues each point from its own principle. */
function withPrinciplesOnce(sections: ExplanationSection[]): ExplanationSection[] {
  const stated = new Set<string>();
  return sections.map((section) => ({
    ...section,
    sentences: section.sentences.map((item) => {
      if (!item.why) return item;
      if (stated.has(item.why.text)) return { ...item, why: undefined };
      stated.add(item.why.text);
      return item;
    }),
  }));
}

/**
 * Explains the readings offered for a chord for a developer, as the rules see them: what sounds and which
 * notes form the chord, the key the listener holds as it arrives, then each question on which the readings
 * disagree, with the evidence on each side and what would settle it, then the readings as the answers to those
 * questions. With hindsight, it adds how later music answers them.
 * Every sentence is written from findings that the document records for these readings.
 */
export function developerExplanation(
  input: ExplanationInput,
  hindsight?: Hindsight,
): ExplanationSection[] {
  const questions = offerQuestions(input.offers, input.inspected);
  const asked = questions.flatMap((question) => {
    const section = withOtherRules(input, questions, question, questionSection(input, question));
    return section && section.sentences.length > 0 ? [section] : [];
  });
  const summary = summarySection(input, questions, asked);
  const later = hindsight ? hindsightSections(input, questions, hindsight) : [];
  const chord = chordSection(input, askedPitch(input, questions, asked));
  const other = otherFindingsSection(input);
  const sections = [chord, memorySection(input), ...asked, summary, other, ...later].filter(
    (section): section is ExplanationSection => section !== null,
  );
  return condensed(sections, [...asked, ...later, ...(chord ? [chord] : [])]);
}

/** The pitch a seventh question asks about, when its section is written, so that the chord section leaves it to it. */
function askedPitch(
  input: ExplanationInput,
  questions: Question[],
  asked: ExplanationSection[],
): string | undefined {
  const question = questions.find((q) => q.kind === "seventh");
  if (!question || !asked.some((section) => section.title.startsWith("Is the "))) return undefined;
  const note = question.pair
    .flatMap((offer) => input.offers[offer]!.findings ?? [])
    .find((f) => f.rule === "chord.seventh_evidence")?.found_notes?.[0];
  return note && pitchName(note.name);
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

/** Writes a question's section; one that the key does not answer also says which reading reaches a dominant's goal, if only one does. */
function questionSection(input: ExplanationInput, question: Question): ExplanationSection | null {
  if (question.kind === "key") return keySection(input, question);
  const section = answerSection(input, question);
  const goal = goalSentences(input, question.pair);
  return section && { ...section, sentences: [...section.sentences, ...goal] };
}

function answerSection(input: ExplanationInput, question: Question): ExplanationSection | null {
  if (question.kind === "seventh") return seventhSection(input, question);
  if (question.kind === "chord") return whichChordSection(input, question);
  if (question.kind === "change") return changeSection(input, question);
  return bassSection(input, question);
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

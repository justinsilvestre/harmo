import type { AnalysisDocument, CadencePlace, KeyChange, Segment } from "../analysisDocument";
import { keyWords } from "./keyWords";
import { cadenceKindWords } from "./readingWords";
import { figureWords, noteWords } from "./explanationNotes";
import type { Question } from "./explanationQuestions";
import type { ExplanationInput, ExplanationSection, Sentence } from "./explanationTypes";
import { withArticle } from "./grammar";

/** What the whole-piece view adds: the document, the span of its main line at the moment and when the moment is. */
export interface Hindsight {
  document: AnalysisDocument;
  segment: Segment;
  /** When the moment explained is, in quarter notes; the start of the span where it is not given. */
  time?: number;
  place(time: number, measure: string): string;
}

/**
 * Writes what comes later that bears on the key, where the readings offered disagree on it: where the main line, one
 * interpretation of the whole piece, changes between the keys in question, and the next cadence in one of them. Nothing
 * records whether later music settles which chord is heard, so nothing is said of it.
 */
export function hindsightSections(
  input: ExplanationInput,
  questions: Question[],
  hindsight: Hindsight,
): ExplanationSection[] {
  const question = questions.find(({ kind }) => kind === "key");
  if (!question) return [];
  const keys = question.answers.map((answer) => answer.value);
  const change = keyChangeSentence(input, keys, hindsight);
  const sentences = [...(change ? [change] : []), nextCadenceSentence(keys, hindsight)];
  return [{ title: "What comes later", sentences }];
}

/** Tells on which chord the main line turned from one key in question to the other, if that is how it came to its key. */
function keyChangeSentence(
  input: ExplanationInput,
  keys: string[],
  { document, segment, place }: Hindsight,
): Sentence | null {
  const changes = document.key_changes?.top ?? [];
  const index = changes.findLastIndex((change) => change.time <= segment.start + 1e-6);
  const change = changes[index];
  if (!change?.pivot || change.to !== segment.reading.key) return null;
  if (!keys.includes(change.from) || !keys.includes(change.to)) return null;
  const { pivot } = change;
  const span = input.offers[input.inspected]?.span;
  const isThis = span && pivot.time >= span[0] - 1e-6 && pivot.time < span[1] - 1e-6;
  const root = noteWords(/^[A-G][#b]*/.exec(pivot.chord)?.[0] ?? pivot.chord);
  const chord = isThis ? "this chord" : `the ${root} chord at ${place(pivot.time, pivot.measure)}`;
  return {
    text: `One way of hearing the whole piece turns from ${keyWords(change.from)} to ${keyWords(change.to)} on ${chord}, as ${pivotWords(pivot)}.`,
    sources: [{ kind: "keyChange", index }],
    notes: [],
  };
}

function pivotWords(pivot: NonNullable<KeyChange["pivot"]>): string {
  return `${figureWords(pivot.from_figure)} in the first key and ${figureWords(pivot.to_figure)} in the second`;
}

/** Tells which key in question the next authentic cadence that a reading offered hears is in, and whether every one hears it. */
function nextCadenceSentence(
  keys: string[],
  { document, segment, time, place }: Hindsight,
): Sentence {
  const now = time ?? segment.start;
  const isInQuestion = (cadence: CadencePlace) =>
    cadence.time > now + 1e-6 &&
    ["PAC", "IAC"].includes(cadence.kind) &&
    keys.includes(cadence.key);
  const next = (document.cadences.offered ?? [])
    .filter(isInQuestion)
    .sort((a, b) => a.time - b.time)[0];
  const said = (text: string): Sentence => ({ text, sources: [], notes: [] });
  if (!next)
    return said("No reading offered later hears an authentic cadence in any of these keys.");
  const cadence = `${withArticle(cadenceKindWords(next.kind))} in ${keyWords(next.key)} at ${place(next.time, next.measure)}`;
  const heard =
    next.status === "Determined"
      ? "Every reading offered there hears it."
      : "Not every reading offered there hears it.";
  return said(`The next authentic cadence in one of these keys is ${cadence}. ${heard}`);
}

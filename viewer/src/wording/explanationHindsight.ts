import type { AnalysisDocument, CadencePlace, Segment } from "../analysisDocument";
import { keyWords } from "./keyWords";
import { cadenceKindWords } from "./readingWords";
import type { Question } from "./explanationQuestions";
import type { ExplanationSection, Sentence } from "./explanationTypes";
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
 * Writes what comes later that bears on the key, where the readings offered disagree on it: the next cadence in one of the
 * keys in question. Nothing records whether later music settles which chord is heard, so nothing is said of it.
 */
export function hindsightSections(
  questions: Question[],
  hindsight: Hindsight,
): ExplanationSection[] {
  const question = questions.find(({ kind }) => kind === "key");
  if (!question) return [];
  const keys = question.answers.map((answer) => answer.value);
  return [{ title: "What comes later", sentences: [nextCadenceSentence(keys, hindsight)] }];
}

/** Tells which key in question the next authentic cadence that a reading offered hears and the notes bear out is in, and whether every one hears it. */
function nextCadenceSentence(
  keys: string[],
  { document, segment, time, place }: Hindsight,
): Sentence {
  const now = time ?? segment.start;
  const isInQuestion = (cadence: CadencePlace) =>
    cadence.time > now + 1e-6 && cadence.is_clear && keys.includes(cadence.key);
  const next = (document.cadences.offered ?? [])
    .filter(isInQuestion)
    .sort((a, b) => a.time - b.time)[0];
  const said = (text: string): Sentence => ({ text, sources: [], notes: [] });
  if (!next) return said("No clear authentic cadence in any of these keys comes later.");
  const cadence = `${withArticle(cadenceKindWords(next.kind))} in ${keyWords(next.key)} at ${place(next.time, next.measure)}`;
  const heard =
    next.status === "Determined"
      ? "Every reading offered there hears it."
      : "Not every reading offered there hears it.";
  return said(`The next clear authentic cadence in one of these keys is ${cadence}. ${heard}`);
}

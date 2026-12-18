import type { PhraseEnding } from "../analysisDocument";
import { listWords } from "./grammar";
import { cadenceInKeyWords, cadenceWords } from "./readingWords";

/** What favours an ending, in a label's few words and as it stands in a sentence. */
interface Favour {
  label: string;
  words: string;
}

const FERMATA: Favour = { label: "fermata", words: "a fermata" };
const GAP: Favour = { label: "gap", words: "a long note or a rest in the melody" };
const PIECE_END: Favour = { label: "end of piece", words: "the end of the piece" };

/** Names in a label's few words what favours a phrase ending: "PAC in G, fermata", or "length and parallelism". */
export function phraseFavourWords(ending: PhraseEnding): string {
  const favours = favoursOf(ending).map((favour) => favour.label);
  return favours.length > 0 ? favours.join(", ") : "length and parallelism";
}

/**
 * Says in a sentence what favours a phrase ending:
 * "An ending here is favoured by a perfect authentic cadence in G and a fermata."
 */
export function phraseFavourSentence(ending: PhraseEnding): string {
  const favours = favoursOf(ending).map((favour) => favour.words);
  return favours.length > 0
    ? `An ending here is favoured by ${listWords(favours)}.`
    : "An ending here is favoured by the length of the phrase and by how it lines up with the phrases around it.";
}

function favoursOf(ending: PhraseEnding): Favour[] {
  return ending.trace.flatMap((finding) => favourOf(ending, finding.rule));
}

function favourOf(ending: PhraseEnding, rule: string): Favour[] {
  const { cadence } = ending;
  if (rule === "phrase.cadence")
    return cadence ? [{ label: cadenceWords(cadence), words: cadenceInKeyWords(cadence) }] : [];
  if (rule === "phrase.fermata") return [FERMATA];
  if (rule === "phrase.gap") return [GAP];
  if (rule === "phrase.piece_end") return [PIECE_END];
  return [];
}

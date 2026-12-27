import type { KeyChangeReading, Pivot, Reading } from "../analysisDocument";
import { keyWords } from "./keyWords";

/** Says in plain words what a pivot chord is, for a reader who has not met the term. */
export const PIVOT_MEANING =
  "A pivot chord is a chord that two keys share. The listener first hears it as a chord of the old key. Once the music after it has made the new key clear, the same chord is understood as a chord of the new key as well, so the change of key sounds smooth. It is written with its Roman numeral in each key, joined by an equals sign.";

/** Names a pivot chord in both keys: "IV in C major and I in G major". */
function inBothKeys(change: KeyChangeReading, pivot: Pivot): string {
  return `${pivot.from_figure} in ${keyWords(change.from)} and ${pivot.to_figure} in ${keyWords(change.to)}`;
}

/** Says what the box of a pivot chord shows, for its hint. */
export function pivotHint(change: KeyChangeReading): string {
  if (!change.pivot) return "";
  return `Pivot chord: ${inBothKeys(change, change.pivot)}. The key changes through it.`;
}

/** Says why a chord is the pivot chord of its key change. */
export function pivotStatusSentence(change: KeyChangeReading): string {
  if (!change.pivot) return "";
  return `This chord belongs to both keys: it is ${inBothKeys(change, change.pivot)}. The change of key from ${keyWords(change.from)} to ${keyWords(change.to)} passes through it.`;
}

/** Says how the reading ranked first at the end names a pivot chord, which it writes in one of the two keys. */
export function pivotFinalSentence(reading: Reading): string {
  return `In the main line, one hearing of the whole piece, it is written as ${reading.figure} in ${keyWords(reading.key)}.`;
}

/** Says when the listener first heard a chord as the pivot, given the place in words, if the document says. */
export function pivotHeardSentence(change: KeyChangeReading, place: string | undefined): string {
  if (!place) return "The analysis does not say when the listener first heard it as the pivot.";
  return `The listener first heard it as the pivot at ${place}, once the music had brought in ${keyWords(change.to)}.`;
}

/** Says what a span has to do with a key change: it is the pivot chord, or the new key begins with it. */
export function keyChangeSentence(
  change: KeyChangeReading,
  isPivot: boolean,
  place: string,
): string {
  const [from, to] = [keyWords(change.from), keyWords(change.to)];
  if (change.pivot && isPivot)
    return `This chord is the pivot chord of the change of key from ${from} to ${to}: ${change.pivot.label}.`;
  if (change.pivot)
    return `The main line, one hearing of the whole piece, is in ${to} from here. The change of key from ${from} passes through the pivot chord ${change.pivot.label} at ${place}.`;
  if (change.passage === "change_of_mode")
    return `The mode changes here, from ${from} to ${to}. The tonic stays the same, so this is not a modulation and it has no pivot chord.`;
  return `The key changes here from ${from} to ${to} without a pivot chord: no chord that belongs to both keys leads into it.`;
}

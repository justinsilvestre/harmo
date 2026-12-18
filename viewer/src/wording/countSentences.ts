import { countWords } from "./grammar";

/** Says when the readings offered for a span were taken, and how they are listed. */
export function offeredNote(lag: number): string {
  return `As they stood ${countWords(lag, "quarter note")} after the chord began, in the order offered, each with its chord.`;
}

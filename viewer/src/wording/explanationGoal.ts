import type { AwaitedDominant } from "../analysisDocument";
import { figureWords, functionName, onsetsWords } from "./explanationNotes";
import type { ExplanationInput, Sentence } from "./explanationTypes";
import { keyWords } from "./keyWords";

/**
 * Says which dominant chord the listener holding a reading remembers as awaiting its goal when the chord
 * arrives, and by when it was heard: "By m. 1, beat 4, it had heard an applied chord, V⁷/IV, which points to the
 * F major chord."
 */
export function awaitedSentence(input: ExplanationInput, offer: number): Sentence | null {
  const remembered = input.offers[offer]?.remembered;
  const awaited = remembered?.awaited;
  if (!awaited) return null;
  const place = onsetsWords(input, [awaited.at], true);
  const heard = `By ${place}, it had heard ${dominantWords(awaited, remembered.key)}`;
  const memory = { kind: "memory" as const, offer, memory: "memory.open_items" as const };
  return {
    text: `${heard}, which points to the ${goalWords(awaited)}.`,
    sources: [memory],
    notes: [],
  };
}

/** Names a dominant with its Roman numeral: "an applied chord, V⁴₂/IV", "the dominant, V⁷ in C". */
function dominantWords(awaited: AwaitedDominant, held: string): string {
  const figure = awaitedFigure(awaited, held);
  return awaited.applied
    ? `an applied chord, ${figure}`
    : `the ${dominantName(awaited, held)}, ${figure}`;
}

/** Names what a dominant is: "applied chord", "dominant" or "leading-tone chord". */
function dominantName(awaited: AwaitedDominant, held?: string): string {
  if (awaited.applied) return "applied chord";
  const name = functionName(awaited.figure) ?? "dominant";
  return awaited.key === held ? name : `${name} of ${keyWords(awaited.key)}`;
}

/** Writes a dominant's Roman numeral, with its key where that is not the key held: "V⁴₂/IV in C". */
function awaitedFigure(awaited: AwaitedDominant, held?: string): string {
  const figure = figureWords(awaited.figure);
  return awaited.key === held || !awaited.applied ? figure : `${figure} in ${awaited.key}`;
}

/** Names the chord a dominant points to: "C major chord", "A minor chord". */
function goalWords(awaited: AwaitedDominant): string {
  return `${keyWords(awaited.goal)} chord`;
}

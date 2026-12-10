import type { AwaitedDominant } from "../analysisDocument";
import { functionName } from "./explanationKey";
import { atWords, figureWords, noteWords, onsetsWords, readingName } from "./explanationNotes";
import { capitalized } from "./grammar";
import {
  type ExplanationInput,
  type Located,
  type Sentence,
  because,
  findingsOf,
  has,
  sentence,
} from "./explanationTypes";
import { keyWords } from "./keyWords";

const RULE = "function.goal_reached";

/** A dominant whose goal an offered reading's chord reaches, with the finding that credits it. */
interface Reached {
  awaited: AwaitedDominant;
  located: Located;
}

/**
 * Says which dominant chord the listener holding a reading remembers as awaiting its goal when the chord
 * arrives, and where it was heard: "At m. 1, beat 4, it heard an applied chord, V⁴₂/IV, whose goal is this
 * F chord." Where the reading's chord is not that goal, it says only which chord the dominant points to.
 */
export function awaitedSentence(
  input: ExplanationInput,
  offer: number,
  guide = false,
): Sentence | null {
  const remembered = input.offers[offer]?.remembered;
  const awaited = remembered?.awaited;
  if (!awaited) return null;
  const place = onsetsWords(input, [awaited.at], true);
  const heard = guide
    ? `${capitalized(atWords(input, [awaited.at]))} comes ${dominantWords(awaited, remembered.key)}`
    : `At ${place}, it heard ${dominantWords(awaited, remembered.key)}`;
  const memory = { kind: "memory" as const, offer, memory: "memory.open_items" as const };
  const reached = reachedAt(input, offer);
  if (!reached)
    return {
      text: `${heard}, which points to the ${goalWords(awaited)}.`,
      sources: [memory],
      notes: [],
    };
  const goal = has(reached.located.finding, "delayed_by_six_four")
    ? `whose goal, the ${chordWords(awaited.goal)} chord, this cadential six-four delays`
    : `whose goal is this ${chordWords(awaited.goal)} chord`;
  return { text: `${heard}, ${goal}.`, sources: [memory, reached.located.source], notes: [] };
}

/**
 * Says how the goal of a remembered dominant bears on a question, where one of the two readings compared
 * reaches it at the moment asked about and the other does not: "Heard as IV in C, this chord is the goal of
 * the applied chord V⁴₂/IV at m. 1, beat 4."
 */
export function goalSentences(input: ExplanationInput, pair: [number, number]): Sentence[] {
  const moment = Math.max(...pair.map((offer) => input.offers[offer]!.span?.[0] ?? 0));
  const reached = pair.map((offer) => reachedAt(input, offer, moment));
  if (reached.filter(Boolean).length !== 1) return [];
  return pair.flatMap((offer, index) => {
    const found = reached[index];
    if (!found) return [];
    const reading = input.offers[offer]!.reading;
    const text = `Heard as ${readingName(reading)}, ${goalClause(input, found, input.offers[offer]!.remembered?.key)}.`;
    return [because(input, sentence(text, [found.located]), RULE, "goal_reached")];
  });
}

/**
 * Says that a reading's chord is the goal of a remembered dominant, for a key it is heard in:
 * "this chord is the goal of the dominant V⁷ at m. 3, beat 4".
 */
export function goalClause(input: ExplanationInput, reached: Reached, held?: string): string {
  const { awaited, located } = reached;
  const dominant = `the ${dominantName(awaited, held)} ${awaitedFigure(awaited, held)} at ${onsetsWords(input, [awaited.at], true)}`;
  if (has(located.finding, "delayed_by_six_four"))
    return `this cadential six-four delays the ${chordWords(awaited.goal)} chord, the goal of ${dominant}`;
  return `this chord is the goal of ${dominant}`;
}

/**
 * Returns the dominant whose goal an offer's chord reaches, as its hypothesis remembered it, if the rule
 * credits the goal's arrival at or after a time.
 */
export function reachedAt(
  input: ExplanationInput,
  offer: number,
  from = -Infinity,
): Reached | null {
  const awaited = input.offers[offer]?.remembered?.awaited;
  if (!awaited) return null;
  const located = findingsOf(input, offer, RULE, "goal_reached").find((l) => {
    const arrival = input.timeOf?.(l.finding.slice ?? 0) ?? from;
    const dominant = input.timeOf?.(l.finding.values?.dominant_slice as number) ?? awaited.at;
    return arrival >= from - 1e-6 && Math.abs(dominant - awaited.at) < 1e-6;
  });
  return located ? { awaited, located } : null;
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

/** Names a chord by the tonic of a key: "F" for F or f. */
function chordWords(key: string): string {
  return noteWords(`${key.charAt(0).toUpperCase()}${key.slice(1)}`);
}

import type { CadenceHeard, Remembered } from "../analysisDocument";
import { awaitedSentence } from "./explanationGoal";
import { onsetsWords } from "./explanationNotes";
import type { ExplanationInput, ExplanationSection } from "./explanationTypes";
import { keyWords } from "./keyWords";

/**
 * Says which key the listener holding the inspected reading remembers as its chord arrives: where that key
 * began, the key before it, and what has confirmed it, as the rules read it; then the last cadence it heard, where
 * that is not what confirmed the key; then the dominant chord whose goal it awaits, if any, and whether this chord
 * is that goal.
 */
export function memorySection(input: ExplanationInput, guide = false): ExplanationSection | null {
  const remembered = input.offers[input.inspected]?.remembered;
  if (!remembered) return null;
  const confirmation = confirmationWords(input, remembered);
  const unconfirmed = "though no cadence or phrase ending has yet confirmed it";
  const text = guide
    ? `The music has been in ${heldWords(input, remembered)}, ${confirmation === UNCONFIRMED ? unconfirmed : confirmation}.`
    : `Up to this chord, the listener has held ${heldWords(input, remembered)}, ${confirmation}.`;
  const source = {
    kind: "memory" as const,
    offer: input.inspected,
    memory: "memory.key_held" as const,
  };
  const held = { text, sources: [source], notes: [] };
  const cadence = cadenceSentence(input, remembered, guide);
  const awaited = awaitedSentence(input, input.inspected, guide);
  const sentences = [held, cadence, awaited].filter((sentence) => sentence !== null);
  return { title: "The key so far", sentences };
}

/**
 * Names the last cadence heard, unless it is the cadence that confirmed the key held:
 * "The last cadence it heard was an authentic cadence in G major arriving on m. 26, beat 1."
 */
function cadenceSentence(input: ExplanationInput, remembered: Remembered, guide: boolean) {
  const cadence = remembered.last_cadence;
  if (!cadence || confirmedBy(remembered, cadence)) return null;
  const place = onsetsWords(input, [cadence.at], true);
  const kind =
    cadence.kind === "authentic_cadence" ? "an authentic cadence" : "a cadential six-four";
  const verb = cadence.kind === "authentic_cadence" ? "arriving on" : "that resolved to V on";
  const text = `The last cadence ${guide ? "" : "it heard "}was ${kind} in ${keyWords(cadence.key)} ${verb} ${place}.`;
  const source = {
    kind: "memory" as const,
    offer: input.inspected,
    memory: "memory.cadences_heard" as const,
  };
  return { text, sources: [source], notes: [] };
}

/** Reports whether the cadence is what confirmed the key held. */
function confirmedBy(remembered: Remembered, cadence: CadenceHeard): boolean {
  const confirmation = remembered.confirmed_by;
  return (
    confirmation?.kind === cadence.kind &&
    confirmation.at === cadence.at &&
    remembered.key === cadence.key
  );
}

/** Names the key held and since when: "C major since the opening", "F major since m. 1, beat 4, after C major". */
function heldWords(input: ExplanationInput, remembered: Remembered): string {
  const key = keyWords(remembered.key);
  if (!remembered.before) return `${key} since the opening`;
  const since = `${key} since ${onsetsWords(input, [remembered.since], true)}`;
  const home = remembered.before === remembered.home ? ", the home key" : "";
  return `${since}, after ${keyWords(remembered.before)}${home}`;
}

const UNCONFIRMED = "not yet confirmed by a cadence or a phrase ending";

/** Says what confirmed the key held: "confirmed by the authentic cadence arriving on m. 4, beat 1". */
function confirmationWords(input: ExplanationInput, remembered: Remembered): string {
  const confirmation = remembered.confirmed_by;
  if (!confirmation) return UNCONFIRMED;
  const place = onsetsWords(input, [confirmation.at], true);
  if (confirmation.kind === "phrase_ending")
    return `confirmed by the phrase ending at the fermata on ${place}`;
  if (confirmation.kind === "authentic_cadence")
    return `confirmed by the authentic cadence arriving on ${place}`;
  return `confirmed by the cadential six-four that resolved to V on ${place}`;
}

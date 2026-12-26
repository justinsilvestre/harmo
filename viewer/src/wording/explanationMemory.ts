import type { CadenceHeard, Remembered } from "../analysisDocument";
import { awaitedSentence } from "./explanationGoal";
import { onsetsWords } from "./explanationNotes";
import type { ExplanationInput, ExplanationSection } from "./explanationTypes";
import { listWords } from "./grammar";
import { keyWords } from "./keyWords";

/**
 * Says which key the listener holding the inspected reading remembers as its chord arrives: where that key
 * began, the key before it, and what has confirmed it, as the rules read it; then the last cadence it heard, where
 * that is not what confirmed the key; then the dominant chord whose goal it awaits, if any, and whether this chord
 * is that goal.
 */
export function memorySection(input: ExplanationInput): ExplanationSection | null {
  const remembered = input.offers[input.inspected]?.remembered;
  if (!remembered) return null;
  const text = `Up to this chord, ${keyHeldWords(input, remembered)}.`;
  const source = {
    kind: "memory" as const,
    offer: input.inspected,
    memory: "memory.key_held" as const,
  };
  const held = { text, sources: [source], notes: [] };
  const cadence = cadenceSentence(input, remembered);
  const awaited = awaitedSentence(input, input.inspected);
  const sentences = [held, cadence, awaited].filter((sentence) => sentence !== null);
  return { title: "The key so far", sentences };
}

/**
 * Names the last cadence heard, unless it is the cadence that confirmed the key held:
 * "The last cadence it heard was an authentic cadence in G major arriving on m. 26, beat 1."
 */
function cadenceSentence(input: ExplanationInput, remembered: Remembered) {
  const cadence = remembered.last_cadence;
  if (!cadence) return null;
  const isTold = !isOneOfSeveral(remembered) && !isBesideMainKey(remembered);
  if (isTold && confirmedBy(remembered, cadence)) return null;
  const place = onsetsWords(input, [cadence.at], true);
  const kind =
    cadence.kind === "authentic_cadence" ? "an authentic cadence" : "a cadential six-four";
  const verb = cadence.kind === "authentic_cadence" ? "arriving on" : "that resolved to V on";
  const text = `The last cadence it heard was ${kind} in ${keyWords(cadence.key)} ${verb} ${place}.`;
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

/**
 * Says which key the reading holds, since when and what confirmed it. The listener has held a key since the opening only
 * where no other interpretation gives the opening another main key.
 */
function keyHeldWords(input: ExplanationInput, remembered: Remembered): string {
  const key = keyWords(remembered.key);
  if (isOneOfSeveral(remembered)) {
    const open = `the opening may still be heard in ${openingKeysWords(remembered)}`;
    return remembered.before
      ? `the listener has held ${heldWords(input, remembered)}; ${open}`
      : `${open}; this reading hears it in ${key}`;
  }
  if (isBesideMainKey(remembered))
    return `this reading has heard the music in ${key} since the opening, beside ${openingKeysWords(remembered)}, the main key on which the opening has settled`;
  return `the listener has held ${heldWords(input, remembered)}, ${confirmationWords(input, remembered)}`;
}

/** Reports whether the opening may still be heard in several keys. */
function isOneOfSeveral(remembered: Remembered): boolean {
  return (remembered.opening_keys?.length ?? 0) > 1;
}

/** Reports whether the reading's key since the opening is not the main key on which the opening has settled. */
function isBesideMainKey(remembered: Remembered): boolean {
  const [main, ...others] = remembered.opening_keys ?? [];
  if (remembered.before || main === undefined || others.length > 0) return false;
  return main.toLowerCase() !== remembered.key.toLowerCase();
}

/** The most keys that a sentence on the opening names. */
const KEYS_NAMED = 4;

/** Names the keys in which the opening may still be heard: "G major or A minor", or only their number where they are many. */
function openingKeysWords(remembered: Remembered): string {
  const keys = remembered.opening_keys ?? [];
  return keys.length > KEYS_NAMED
    ? `any of ${keys.length} keys`
    : listWords(keys.map(keyWords), "or");
}

/** Names the key held and since when: "C major since the opening", "F major since m. 1, beat 4, after C major". */
function heldWords(input: ExplanationInput, remembered: Remembered): string {
  const key = keyWords(remembered.key);
  if (!remembered.before) return `${key} since the opening`;
  const since = `${key} since ${onsetsWords(input, [remembered.since], true)}`;
  const opening = remembered.opening_keys ?? [];
  const isHome = opening.length === 0 || (opening.length === 1 && opening[0] === remembered.home);
  const home = isHome && remembered.before === remembered.home ? ", the home key" : "";
  return `${since}, after ${keyWords(remembered.before)}${home}`;
}

/** Says what confirmed the key held: "confirmed by the authentic cadence arriving on m. 4, beat 1". */
function confirmationWords(input: ExplanationInput, remembered: Remembered): string {
  const confirmation = remembered.confirmed_by;
  if (!confirmation) return "not yet confirmed by a cadence or a phrase ending";
  const place = onsetsWords(input, [confirmation.at], true);
  if (confirmation.kind === "phrase_ending")
    return `confirmed by the phrase ending at the fermata on ${place}`;
  if (confirmation.kind === "authentic_cadence")
    return `confirmed by the authentic cadence arriving on ${place}`;
  return `confirmed by the cadential six-four that resolved to V on ${place}`;
}

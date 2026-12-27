import type {
  AnalysisDocument,
  CadenceHeard,
  KeyConfirmation,
  Remembered,
} from "../analysisDocument";
import { awaitedSentence } from "./explanationGoal";
import { onsetsWords } from "./explanationNotes";
import type { ExplanationInput, ExplanationSection } from "./explanationTypes";
import { listWords, withArticle } from "./grammar";
import { keyWords } from "./keyWords";
import { cadenceKindWords } from "./readingWords";

/**
 * Says which key the listener holding the inspected reading remembers as its chord arrives: where that key
 * began, the key before it, and what has confirmed it; then the last cadence before the chord, where
 * that is not what confirmed the key; then the dominant chord whose goal it awaits, if any, and whether this chord
 * is that goal. The cadences are those that the readings offered where they arrive hear, where these are given, since the
 * reading's own memory may lack one that the piece makes.
 */
export function memorySection(
  input: ExplanationInput,
  offered?: OfferedEvents,
): ExplanationSection | null {
  const offer = input.offers[input.inspected];
  const memory = offer?.remembered;
  if (!memory) return null;
  const until = offer.span?.[0] ?? Infinity;
  const remembered = offered ? withOffered(memory, offered, until) : memory;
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

/** The cadences and phrase endings that the readings offered where they arrive hear. */
export type OfferedEvents = Pick<AnalysisDocument, "cadences"> &
  Partial<Pick<AnalysisDocument, "phrases">>;

type OfferedCadence = NonNullable<AnalysisDocument["cadences"]["offered"]>[number];

/** What is remembered, with the cadences that the readings offered hear before `until` in place of its own authentic ones. */
interface Told extends Omit<Remembered, "confirmed_by" | "last_cadence"> {
  confirmed_by?: ToldConfirmation;
  last_cadence?: ToldCadence;
}

type ToldConfirmation = Omit<KeyConfirmation, "kind"> & {
  kind: KeyConfirmation["kind"] | "doubtful_cadence";
};

/** A cadence with its kind in words. */
interface ToldCadence extends Omit<CadenceHeard, "kind"> {
  kind: CadenceHeard["kind"] | "doubtful_cadence";
  words?: string;
}

function withOffered(memory: Remembered, offered: OfferedEvents, until: number): Told {
  const before = (offered.cadences.offered ?? [])
    .filter((cadence) => cadence.time < until - EVEN)
    .sort((a, b) => a.time - b.time);
  const isHeardFirst = (cadence: OfferedCadence) => cadence.heard_by.some(({ rank }) => rank === 1);
  const isOfKey = (cadence: OfferedCadence) =>
    cadence.key === memory.key &&
    cadence.time >= memory.since - EVEN &&
    AUTHENTIC.includes(cadence.kind);
  // An authentic cadence is clear where the notes bear it out as well, and it arrives on a beat.
  const isClear = (cadence: OfferedCadence) =>
    isHeardFirst(cadence) && (cadence.is_clear || !AUTHENTIC.includes(cadence.kind));
  const last = before.findLast(isClear);
  const authentic = before.filter(isOfKey);
  const confirming = authentic.findLast(isClear);
  const doubtful = authentic.at(-1);
  const phrase = phraseEnding(memory, offered, until);
  const own = memory.confirmed_by?.kind === "cadential_six_four" ? memory.confirmed_by : undefined;
  const sixFour =
    memory.last_cadence?.kind === "cadential_six_four" ? memory.last_cadence : undefined;
  const isSixFourLast = sixFour && (!last || sixFour.at > last.time + EVEN);
  const told = last && {
    kind: "authentic_cadence" as const,
    key: last.key,
    at: last.time,
    words: cadenceKindWords(last.kind),
  };
  return {
    ...memory,
    confirmed_by: confirming
      ? { kind: "authentic_cadence", at: confirming.time }
      : (phrase ?? own ?? (doubtful && { kind: "doubtful_cadence", at: doubtful.time })),
    last_cadence: isSixFourLast ? sixFour : told,
  };
}

const AUTHENTIC = ["PAC", "IAC"];

/** The tonic and the dominant in root position, on which a phrase that ends confirms its key. */
const GOALS = ["I", "i", "V", "V7"];

/** The last phrase before `until` that the reading ranked first there hears end on the tonic or the dominant of the key held. */
function phraseEnding(
  memory: Remembered,
  { phrases }: OfferedEvents,
  until: number,
): ToldConfirmation | undefined {
  const last = (phrases?.offered ?? []).findLast(
    ({ time, heard_by }) =>
      time >= memory.since - EVEN &&
      time < until - EVEN &&
      heard_by.some(
        ({ rank, key, figure }) => rank === 1 && key === memory.key && GOALS.includes(figure),
      ),
  );
  return last && { kind: "phrase_ending", at: last.time };
}

/** Times closer than this, in quarter notes, are the same. */
const EVEN = 1e-6;

/**
 * Names the last cadence before the chord, unless it is the cadence that confirmed the key held:
 * "The last clear cadence before it was an authentic cadence in G major arriving on m. 26, beat 1."
 */
function cadenceSentence(input: ExplanationInput, remembered: Told) {
  const cadence = remembered.last_cadence;
  if (!cadence) return null;
  const isTold = !isOneOfSeveral(remembered) && !isBesideMainKey(remembered);
  if (isTold && confirmedBy(remembered, cadence)) return null;
  const place = onsetsWords(input, [cadence.at], true);
  const key = keyWords(cadence.key);
  const text =
    cadence.kind === "cadential_six_four"
      ? `The last sign of a cadence before it was a cadential six-four in ${key} that resolved to V on ${place}.`
      : `The last clear cadence before it was ${withArticle(cadence.words ?? "authentic cadence")} in ${key} arriving on ${place}.`;
  const source = {
    kind: "memory" as const,
    offer: input.inspected,
    memory: "memory.cadences_heard" as const,
  };
  return { text, sources: [source], notes: [] };
}

/** Reports whether the cadence is what confirmed the key held. */
function confirmedBy(remembered: Told, cadence: ToldCadence): boolean {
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
function keyHeldWords(input: ExplanationInput, remembered: Told): string {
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
function isOneOfSeveral(remembered: Told): boolean {
  return (remembered.opening_keys?.length ?? 0) > 1;
}

/** Reports whether the reading's key since the opening is not the main key on which the opening has settled. */
function isBesideMainKey(remembered: Told): boolean {
  const [main, ...others] = remembered.opening_keys ?? [];
  if (remembered.before || main === undefined || others.length > 0) return false;
  return main.toLowerCase() !== remembered.key.toLowerCase();
}

/** The most keys that a sentence on the opening names. */
const KEYS_NAMED = 4;

/** Names the keys in which the opening may still be heard: "G major or A minor", or only their number where they are many. */
function openingKeysWords(remembered: Told): string {
  const keys = remembered.opening_keys ?? [];
  return keys.length > KEYS_NAMED
    ? `any of ${keys.length} keys`
    : listWords(keys.map(keyWords), "or");
}

/** Names the key held and since when: "C major since the opening", "F major since m. 1, beat 4, after C major". */
function heldWords(input: ExplanationInput, remembered: Told): string {
  const key = keyWords(remembered.key);
  if (!remembered.before) return `${key} since the opening`;
  const since = `${key} since ${onsetsWords(input, [remembered.since], true)}`;
  const opening = remembered.opening_keys ?? [];
  const isHome = opening.length === 0 || (opening.length === 1 && opening[0] === remembered.home);
  const home = isHome && remembered.before === remembered.home ? ", the home key" : "";
  return `${since}, after ${keyWords(remembered.before)}${home}`;
}

/** Says what confirmed the key held: "confirmed by the authentic cadence arriving on m. 4, beat 1". */
function confirmationWords(input: ExplanationInput, remembered: Told): string {
  const confirmation = remembered.confirmed_by;
  const none =
    "not yet confirmed by a clear authentic cadence, or by a phrase ending on its tonic or dominant";
  if (!confirmation) return none;
  const place = onsetsWords(input, [confirmation.at], true);
  if (confirmation.kind === "phrase_ending") return `confirmed by the phrase ending on ${place}`;
  if (confirmation.kind === "authentic_cadence")
    return `confirmed by the authentic cadence arriving on ${place}`;
  if (confirmation.kind === "doubtful_cadence")
    return `${none}, though a reading offered there hears an authentic cadence arriving on ${place}`;
  return `confirmed by the cadential six-four that resolved to V on ${place}`;
}

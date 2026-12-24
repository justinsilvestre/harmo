import type {
  CadencePlace,
  KeyChangeReading,
  OfferedKeyChange,
  OfferedHearer,
  Status,
  TonicizationReading,
} from "../analysisDocument";
import { listWords } from "./grammar";
import { keyWords } from "./keyWords";
import { cadenceInKeyWords } from "./readingWords";
import { turnTitle } from "./tonicizationWords";

const ORDINALS = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth"];

/** Says in plain words what the mark of something the readings offered hear stands for, for a reader who has not met the idea. */
export const OFFERED_MEANING =
  "At each moment harmo offers a few readings of the music that fit it about equally well. Each of them hears the music up to that moment in its own way, and so may hear a cadence, the end of a phrase or a change of key where the others hear none. The lanes show all that the readings offered hear: what the reading shown hears in the usual outline, and the rest in a double outline, so that you can weigh them for yourself. A ? on the corner of a mark means that the readings offered there differ on it.";

/** Says whether the readings offered at a place agree on what some of them hear there, as a sentence after another. */
export function offeredStatusSentence(status: Status): string {
  return status === "Interpretive"
    ? " Not every reading offered there hears it, so it is open to interpretation."
    : " Every reading offered there hears it.";
}

/** Says when the listener can know what an offered reading hears, given the place in words. */
export function offeredKnownSentence(place: string): string {
  return `The readings are judged as they stand two bars later, once the music has had time to settle them, so the listener knows of it from ${place}.`;
}

/**
 * Names an offered reading by its rank: "the reading offered there ranked second, V in G", or, where other readings
 * share its rank, "one of the readings offered there ranked first, V in G".
 */
export function hearerWords(hearer: OfferedHearer): string {
  const which = hearer.shares_rank ? "one of the readings" : "the reading";
  return `${which} offered there ranked ${ordinalOf(hearer)}, ${hearer.figure} in ${hearer.key}`;
}

function ordinalOf(hearer: OfferedHearer): string {
  return ORDINALS[hearer.rank - 1] ?? `number ${hearer.rank}`;
}

/**
 * Says which offered readings hear something, as the end of a sentence: "heard by the reading offered there ranked
 * second, V in G", or "heard by the readings offered there ranked first and third (I in C and IV in G)". Readings
 * that share a rank name it once.
 */
export function heardByWords(hearers: OfferedHearer[]): string {
  if (hearers.length === 1) return `heard by ${hearerWords(hearers[0]!)}`;
  const readings = listWords(hearers.map((hearer) => `${hearer.figure} in ${hearer.key}`));
  const ranks = listWords([...new Set(hearers.map(ordinalOf))]);
  return `heard by the readings offered there ranked ${ranks} (${readings})`;
}

/** Names an offered cadence to stand in a sentence: "a half cadence in G". */
export function offeredCadenceWords(cadence: CadencePlace): string {
  return cadenceInKeyWords(cadence);
}

/**
 * Names an offered key change to stand in a sentence: "a change of key from C major to G major", with the last bar
 * where the new key may begin when that is a later one.
 */
export function offeredKeyChangeWords(change: OfferedKeyChange): string {
  const isOpen = change.until.measure !== change.measure;
  return keyChangeWords(change) + (isOpen ? `, beginning by m. ${change.until.measure}` : "");
}

function keyChangeWords(change: KeyChangeReading): string {
  const [from, to] = [keyWords(change.from), keyWords(change.to)];
  if (change.passage === "change_of_mode") return `a change of mode from ${from} to ${to}`;
  const through = change.pivot ? ` through the pivot chord ${change.pivot.label}` : "";
  return `a change of key from ${from} to ${to}${through}`;
}

/** Names an offered tonicization to stand in a sentence: "a tonicization of V in C major". */
export function offeredTurnWords(turn: TonicizationReading): string {
  return `a ${turnTitle(turn).replace(/^T/, "t")}`;
}

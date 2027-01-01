import { keyWords } from "./keyWords";

/** The length in quarter notes from which a stretch has room for a key name in words. */
const ROOM_FOR_WORDS = 2;

/** Says in plain words what the committed key is, for a reader who has not met the term. */
export const COMMITTED_KEY_MEANING =
  "A listener who has heard a key keeps it. While the music can be heard in two keys, the readings can pass from one to the other and back within a beat or two, but a listener does not change key that often. So the Key lane shows the key the listener holds, called the committed key. It begins as the first key heard, and it changes only when none of the readings the listener holds is in it any longer.";

/** Writes the label of a rival key: "or G major", or "or G" where the stretch is short. */
export function rivalKeyLabel(key: string, length: number): string {
  return length < ROOM_FOR_WORDS ? `or ${key}` : `or ${keyWords(key)}`;
}

/** Writes the label of another key in which some Roman numerals shown are written: "also e", or "also E minor" where there is room. */
export function otherKeyLabel(key: string, inWords: boolean): string {
  return `also ${inWords ? keyWords(key) : key}`;
}

/** Says what the box of another key in which some Roman numerals shown are written shows, for its hint. */
export function otherKeyHint(key: string, example: string): string {
  return `Some of the readings shown here are in ${keyWords(key)}, such as ${example}.`;
}

/** Says what the band of a committed key shows, for its hint. */
export function committedKeyHint(key: string): string {
  return `${keyWords(key)}: the key the listener holds here. It changes only when no reading held is in it any longer.`;
}

/** Says what the box of a leading key under another committed key shows, for its hint. */
export function leadingKeyHint(committed: string, leading: string): string {
  return `The listener also hears ${keyWords(leading)} here, but some reading held is still in ${keyWords(committed)}, so the listener stays in it.`;
}

/** Says what the box of a rival key shows where two keys are offered, for its hint. */
export function keyOpenHint(shown: string, rival: string): string {
  return `Readings in ${keyWords(shown)} and in ${keyWords(rival)} are offered here`;
}

/** Says where another key was heard without taking over from a committed key. */
export function leadingStretchWords(leading: string, from: string, until: string): string {
  return `From ${from} to ${until}, the listener also hears ${keyWords(leading)}.`;
}

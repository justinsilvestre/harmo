import { keyWords } from "./keyWords";

/** The length in quarter notes from which a stretch has room for a key name in words. */
const ROOM_FOR_WORDS = 2;

/** Says in plain words what the committed key is, for a reader who has not met the term. */
export const COMMITTED_KEY_MEANING =
  "A listener who has heard a key keeps it. While two keys are close, the reading ranked first can pass from one to the other and back within a beat or two, but a listener does not change key that often. So the Key lane shows the key the listener holds, called the committed key. It begins as the first key heard, and it changes only when another key is clearly ahead, or when no reading in the key is left.";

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
  return `${keyWords(key)}: the key the listener holds here. It changes only when another key is clearly ahead.`;
}

/** Says what the box of a leading key under another committed key shows, for its hint. */
export function leadingKeyHint(committed: string, leading: string): string {
  return `${keyWords(leading)} is slightly ahead here, but not clearly, so the listener stays in ${keyWords(committed)}.`;
}

/** Says what the box of a rival key shows where the key is open, for its hint. */
export function keyOpenHint(shown: string, rival: string): string {
  return `The key is open here: ${keyWords(shown)} or ${keyWords(rival)}`;
}

/** Says how clearly another key must lead before the listener changes key. */
export function marginSentence(margin: number): string {
  return `Another key is clearly ahead when its highest-scoring reading scores more than ${margin.toFixed(1)} above the highest-scoring reading in the key held. The same margin decides whether a reading is open to interpretation.`;
}

/** Says where another key led a committed key without taking over. */
export function leadingStretchWords(leading: string, from: string, until: string): string {
  return `From ${from} to ${until}, ${keyWords(leading)} is slightly ahead, but not clearly.`;
}

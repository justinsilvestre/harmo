/** What the labels joined in one block are, as the note on their hover texts names them. */
export type Joined = "readings" | "chords";

/**
 * Adds to a hover text that its label is open to interpretation between it and the labels joined with it:
 * as a sentence after a text that ends in a full stop, otherwise in brackets.
 */
export function withOpenNote(hint: string, joined: Joined): string {
  return hint.endsWith(".")
    ? `${hint} Open to interpretation: other ${joined} are offered here.`
    : `${hint} (open to interpretation: other ${joined} are offered here)`;
}

/** Takes the note that a label is open to interpretation off a hover text. */
export function withoutOpenNote(hint: string, joined: Joined): string {
  return hint
    .replace(` Open to interpretation: other ${joined} are offered here.`, "")
    .replace(` (open to interpretation: other ${joined} are offered here)`, "");
}

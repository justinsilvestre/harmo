/** What the labels joined in one block are, as the note on their hover texts names them. */
export type Joined = "readings" | "chords";

/**
 * Adds to a hover text that other labels are offered at its place, joined with it in one block:
 * as a sentence after a text that ends in a full stop, otherwise in brackets.
 */
export function withOpenNote(hint: string, joined: Joined): string {
  return hint.endsWith(".")
    ? `${hint} Other ${joined} are offered here.`
    : `${hint} (other ${joined} are offered here)`;
}

/** Takes the note on the labels joined with a label off its hover text. */
export function withoutOpenNote(hint: string, joined: Joined): string {
  return hint
    .replace(` Other ${joined} are offered here.`, "")
    .replace(` (other ${joined} are offered here)`, "");
}

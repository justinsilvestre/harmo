import type { FoundNote, RuleFinding } from "../analysisDocument";
import { noteWords, pitchName } from "./explanationNotes";
import { has } from "./explanationTypes";

/**
 * A nonchord tone named by its kind, as a textbook names it, from the note it comes from and the note it
 * moves to: a passing tone, a neighbour tone, a suspension, a retardation or an appoggiatura. `kind` is
 * missing where the notes make none of these figures.
 */
export interface NonchordKind {
  kind?: string;
  /** Words that follow the kind or the note: "passing from F down to D", "it rises by step to A". */
  motion: string;
  /** The principle's key under `chord.ornamental_dissonance` that explains the figure, if any. */
  about?: string;
  /** The note it moves to, when it moves on. */
  to?: FoundNote;
}

/** Tells how strong a place in the bar is, as a listener hears it: the downbeat, another beat, or between beats. */
export type Strength = (time: number) => number;

/**
 * Names the kind of a nonchord tone from what the ornamental dissonance rule found: the note it comes from
 * (`comes_from`), the note it moves to where it is released (`resolves_to`), and whether it falls on the beat.
 * `chordStart` is where the chord it sounds against begins, so that a note sounding from before is held over.
 */
export function nonchordKind(
  finding: RuleFinding,
  chordStart: number,
  strength: Strength,
): NonchordKind {
  const notes = finding.found_notes ?? [];
  const role = (name: string) => notes.find((note) => note.role === name);
  const note = role("nonchord");
  const from = role("comes_from");
  const to = role("resolves_to") ?? role("step_to");
  if (!note) return { motion: "" };
  /** How far the line moves into the note from the note before, and on from it to the next, upward positive. */
  const before = from ? note.midi - from.midi : 0;
  const after = to ? to.midi - note.midi : 0;
  const stepTo = to !== undefined && isStep(after);
  const toWords = to ? `${noteWords(pitchName(to.name))}` : "";
  const heldOver = note.onset < chordStart - 1e-6;
  const struckAgain = from !== undefined && from.midi === note.midi && !heldOver;
  const intoStronger = strength(heldOver ? chordStart : note.onset) > strength(from?.onset ?? 0);
  if ((heldOver || struckAgain) && stepTo && intoStronger) {
    const rises = after > 0;
    return {
      kind: rises ? "retardation" : "suspension",
      motion: `${rises ? "rises" : "falls"} by step to ${toWords}`,
      about: rises ? undefined : "nonchord_tone.suspension",
      to,
    };
  }
  const accented = has(finding, "accented") ? "accented " : "";
  if (from !== undefined && !heldOver && isStep(before) && stepTo) {
    const passing = Math.sign(before) === Math.sign(after);
    if (passing)
      return {
        kind: `${accented}passing tone`,
        motion: `passing from ${noteWords(pitchName(from.name))} ${after > 0 ? "up" : "down"} to ${toWords}`,
        about: "nonchord_tone.followed_by_step",
        to,
      };
    if (from.midi === to!.midi)
      return {
        kind: `${accented}${after > 0 ? "lower" : "upper"} neighbour tone`,
        motion: `stepping ${after > 0 ? "down" : "up"} from ${toWords} and back`,
        about: "nonchord_tone.followed_by_step",
        to,
      };
  }
  if (from !== undefined && !heldOver && !isStep(before) && before !== 0 && stepTo && accented) {
    if (Math.sign(before) !== Math.sign(after))
      return {
        kind: "appoggiatura",
        motion: `reached by leap from ${noteWords(pitchName(from.name))}, it ${after > 0 ? "rises" : "falls"} by step to ${toWords}`,
        about: "nonchord_tone",
        to,
      };
  }
  if (stepTo)
    return {
      motion: `${after > 0 ? "rises" : "falls"} by step to ${toWords}`,
      about: "nonchord_tone.followed_by_step",
      to,
    };
  if (to)
    return {
      motion: `leaps ${after > 0 ? "up" : "down"} to ${toWords}`,
      about: "nonchord_tone",
      to,
    };
  return { motion: "does not move on by step", about: "nonchord_tone" };
}

function isStep(semitones: number): boolean {
  return Math.abs(semitones) >= 1 && Math.abs(semitones) <= 2;
}

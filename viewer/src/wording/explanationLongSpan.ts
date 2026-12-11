import type { FoundNote } from "../analysisDocument";
import { listWords } from "./grammar";
import { measureRangeWords } from "./measuresWords";
import { noteFigure, oneFindingEachNote } from "./explanationFigures";
import { noteWords, pitchName } from "./explanationNotes";
import {
  type ExplanationInput,
  type Located,
  type Sentence,
  because,
  sentence,
} from "./explanationTypes";

/** The most notes the chord section names one by one; beyond it, what sounds is summed up by pitch. */
const SOUNDING_NAMED = 32;
/** The most notes outside the chord explained one figure at a time; beyond it, they are summed up by pitch. */
const NONCHORD_NAMED = 8;
/** The most pitches outside the chord given a sentence each when they are summed up. */
const PITCHES_NAMED = 4;

/**
 * Sums up what sounds over a long stretch, as a teacher would: how many notes, over which measures, and which
 * pitches, the most frequent first. Gives nothing for a stretch short enough to name its notes one by one.
 */
export function soundingSummary(
  input: ExplanationInput,
  from: Located[],
  notes: FoundNote[],
): Sentence[] | null {
  if (notes.length <= SOUNDING_NAMED) return null;
  const pitches = byCount(notes).map(([pitch]) => noteWords(pitch));
  const often = pitches.slice(0, 3);
  const also = pitches.length > 3 ? `; it also sounds ${listWords(pitches.slice(3))}` : "";
  const text = `Over ${spanWords(input, notes)}, the music sounds ${notes.length} notes, most often ${listWords(often)}${also}.`;
  return [sentence(text, from.slice(0, 1), notes)];
}

/**
 * Sums up many notes heard outside the chord, a sentence to each of the most frequent pitches: how many times
 * it sounds, where, and how often it moves on by step; one more sentence counts the rest.
 * Gives nothing when the notes are few enough to explain one by one. Notes of the pitch `asked` are left to
 * the question about them.
 */
export function manyNonchordSentences(
  input: ExplanationInput,
  found: Located[],
  asked?: string,
): Sentence[] | null {
  const heard = oneFindingEachNote(found)
    .map((located) => ({
      located,
      note: located.finding.found_notes!.find((n) => n.role === "nonchord")!,
    }))
    .filter((h) => pitchName(h.note.name) !== asked)
    .sort((a, b) => a.note.onset - b.note.onset);
  if (heard.length <= NONCHORD_NAMED) return null;
  const counted = byCount(heard.map((h) => h.note));
  const ofPitches = (pitches: string[]) =>
    heard.filter((h) => pitches.includes(pitchName(h.note.name)));
  const named = counted.slice(0, PITCHES_NAMED).map(([pitch, count]) => {
    const ofPitch = ofPitches([pitch]);
    const text = `The ${noteWords(pitch)} is heard outside the chord ${timesWords(count)}, ${spanWords(
      input,
      ofPitch.map((h) => h.note),
      "in",
    )}: ${motionWords(ofPitch)}.`;
    const made = sentence(
      text,
      ofPitch.map((h) => h.located),
      ofPitch.map((h) => h.note),
    );
    const mostlyDecoration =
      ofPitch.filter((h) => isDecoration(h.located)).length * 2 >= ofPitch.length;
    const about = mostlyDecoration ? "nonchord_tone" : "nonchord_tone.no_kind";
    return because(input, made, "chord.ornamental_dissonance", about);
  });
  const others = counted.slice(PITCHES_NAMED).map(([pitch]) => pitch);
  if (others.length === 0) return named;
  const rest = ofPitches(others);
  const text = `The ${listWords(others.map(noteWords))} ${others.length > 1 ? "are" : "is"} heard outside the chord ${timesWords(rest.length)} in all, ${spanWords(
    input,
    rest.map((h) => h.note),
    "in",
  )}.`;
  return [
    ...named,
    sentence(
      text,
      rest.map((h) => h.located),
      rest.map((h) => h.note),
    ),
  ];
}

/** Counts the notes of each pitch, the most frequent first; ties keep the order of first onset. */
function byCount(notes: FoundNote[]): [string, number][] {
  const counts = new Map<string, number>();
  for (const note of notes)
    counts.set(pitchName(note.name), (counts.get(pitchName(note.name)) ?? 0) + 1);
  return [...counts.entries()].sort((a, b) => b[1] - a[1]);
}

/** Reports whether a note outside the chord is one of the usual kinds of decorating note, such as a passing note. */
function isDecoration(located: Located): boolean {
  return noteFigure(located.finding).about !== "nonchord_tone.no_kind";
}

/**
 * Says how often some notes are decorating notes of one of the usual kinds: "21 times it is one of the usual
 * kinds of decorating note and 17 times it is not".
 */
function motionWords(heard: { located: Located }[]): string {
  const decorating = heard.filter((h) => isDecoration(h.located)).length;
  const others = heard.length - decorating;
  const each = heard.length > 1 ? "each time it" : "it";
  const kinds = "one of the usual kinds of decorating note";
  if (others === 0) return `${each} is ${kinds}`;
  if (decorating === 0) return `${each} is none of the usual kinds of decorating note`;
  return `${timesWords(decorating)} it is ${kinds} and ${timesWords(others)} it is not`;
}

function timesWords(count: number): string {
  if (count === 1) return "once";
  return count === 2 ? "twice" : `${count} times`;
}

/** Names the measures some notes span, from the first to the last: "mm. 90–115", or "in m. 97" for one. */
function spanWords(input: ExplanationInput, notes: FoundNote[], one = ""): string {
  const onsets = notes.map((note) => note.onset);
  const [first, last] = [Math.min(...onsets), Math.max(...onsets)].map(
    (time) => input.beatOf(time)?.measure ?? "",
  ) as [string, string];
  const words = measureRangeWords(first, last);
  if (!one) return words;
  return first !== last ? `across ${words}` : `${one} ${words}`;
}

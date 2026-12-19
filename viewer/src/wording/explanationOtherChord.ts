import type { Reading } from "../analysisDocument";
import { INVERSIONS, bassOf, chordPhrase, chordSymbol, isBassOf } from "./chordSymbol";
import { capitalized } from "./grammar";
import { functionName, noteWords, onsetsWords, pitchName, readingName } from "./explanationNotes";
import type { Question } from "./explanationQuestions";
import { hasSeventh } from "./explanationQuestions";
import {
  type ExplanationInput,
  type ExplanationSection,
  type Sentence,
  because,
  findingsOf,
  sentence,
} from "./explanationTypes";

/** Names a chord by its function as a teacher heads a question with it: "tonic six-four", "dominant seventh". */
export function functionHeading(reading: Reading): string {
  const name = functionName(reading.figure) ?? `${noteWords(reading.root ?? reading.chord)} chord`;
  const seventh = hasSeventh(reading) ? " seventh" : "";
  const sixFour = !hasSeventh(reading) && reading.inversion === 2 ? " six-four" : "";
  const [own, target] = name.split(" of the ");
  const kind = `${seventh}${sixFour}`;
  const qualified = own!.endsWith(" chord")
    ? `${own!.slice(0, -" chord".length)}${kind} chord`
    : `${own}${kind}`;
  return target ? `${qualified} of the ${target}` : qualified;
}

/** Writes the section on which chord the notes form, as each of two readings with different roots hears them. */
export function whichChordSection(input: ExplanationInput, question: Question): ExplanationSection {
  const [a, b] = question.pair.map((offer) => input.offers[offer]!.reading) as [Reading, Reading];
  const [headA, headB] = [functionHeading(a), functionHeading(b)];
  const title =
    headA === headB
      ? `${chordSymbol(a)} or ${chordSymbol(b)}?`
      : `${capitalized(headA)} or ${headB}?`;
  return { title, sentences: question.pair.map((offer) => hearingSentence(input, offer)) };
}

/** Says how one reading hears the notes: the chord they form over its bass. */
function hearingSentence(input: ExplanationInput, offer: number): Sentence {
  const reading = input.offers[offer]!.reading;
  const bass = findingsOf(input, offer, "chord.bass_note", "bass");
  const bassNote = bass[0]?.finding.found_notes?.[0];
  const over = bassNote ? `, with ${noteWords(pitchName(bassNote.name))} in the bass` : "";
  return sentence(
    `Heard as ${readingName(reading)}, the notes form ${chordPhrase(reading)}${over}.`,
    bass,
  );
}

/** Writes the section on which note is the bass, as each of two readings of the same chord decides it. */
export function bassSection(input: ExplanationInput, question: Question): ExplanationSection {
  const sentences = question.pair.map((offer) => {
    const reading = input.offers[offer]!.reading;
    const bass = findingsOf(input, offer, "chord.bass_note", "bass");
    const note = bass[0]?.finding.found_notes?.[0];
    const words = !note
      ? "the bass is not recorded"
      : isBassOf(reading, note.name)
        ? `the bass is ${noteWords(note.name)}, on ${onsetsWords(input, [note.onset])}`
        : `the bass is ${noteWords(bassOf(reading)!)}, the chord member sounding lowest at the beat`;
    return because(
      input,
      sentence(`Heard as ${readingName(reading)}, ${words}.`, bass, note ? [note] : []),
      "chord.bass_note",
      "bass",
    );
  });
  const [a, b] = question.pair.map((offer) => input.offers[offer]!.reading);
  return { title: `${capitalized(positionName(a!))} or ${positionName(b!)}?`, sentences };
}

function positionName(reading: Reading): string {
  return INVERSIONS[reading.inversion] ?? "inversion";
}

/** Writes the section on where the chord changes: a new chord here, or the chord before going on. */
export function changeSection(input: ExplanationInput, question: Question): ExplanationSection {
  const moment = Math.max(...question.pair.map((offer) => input.offers[offer]!.span?.[0] ?? 0));
  const here = onsetsWords(input, [moment], true);
  const sentences = question.pair.map((offer) => {
    const { reading, span } = input.offers[offer]!;
    const bass = findingsOf(input, offer, "chord.bass_note", "bass");
    const note = bass[0]?.finding.found_notes?.[0];
    const bassName = note ? noteWords(pitchName(note.name)) : "";
    const start = span?.[0] ?? moment;
    const text =
      start < moment - 1e-6
        ? `Heard as ${readingName(reading)}, the chord that began at ${onsetsWords(input, [start], true)}${bassName ? `, with ${bassName} in the bass,` : ""} goes on through ${here}.`
        : `Heard as ${readingName(reading)}, a new chord begins at ${here}${bassName ? `, with ${bassName} in the bass` : ""}.`;
    return because(input, sentence(text, bass, note ? [note] : []), "chord.bass_note", "bass");
  });
  return { title: `Does the chord change at ${here}?`, sentences };
}

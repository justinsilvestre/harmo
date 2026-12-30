import type { Reading } from "../analysisDocument";
import { INVERSIONS, bassOf, chordPhrase, chordSymbol, fifthsOf, isBassOf } from "./chordSymbol";
import { capitalized, listWords } from "./grammar";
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

/** The notes sounding on the moment's beat, and which of them a reading hears outside its chord or lacks of it. */
interface Sounding {
  notes: string[];
  outside: string[];
  missing: string[];
  /** The stretch of music that these notes are heard in, in words. */
  where: string;
}

/** Reads what sounds on the beat against an offer's chord from the comparisons that order the readings, if given. */
function soundingOf(input: ExplanationInput, offer: number): Sounding | undefined {
  const standings = input.offers[offer]?.order ?? [];
  const tones = standings.find((s) => s.comparison === "order.chord_tones");
  const complete = standings.find((s) => s.comparison === "order.complete");
  if (!tones || !complete || (tones.notes ?? []).length === 0) return undefined;
  return {
    notes: tones.notes ?? [],
    outside: tones.outside ?? [],
    missing: complete.missing ?? [],
    where: tones.is_broken
      ? "in the half bar or bar around this beat"
      : tones.is_part
        ? "in this part of the beat"
        : "on this beat",
  };
}

/** Says whether a note named by its letter and signs sounds on the beat, whatever way it is spelled. */
function soundsOnBeat(sounding: Sounding, name: string): boolean {
  const pitchClass = (note: string) => (((fifthsOf(note) * 7) % 12) + 12) % 12;
  return sounding.notes.some((note) => pitchClass(note) === pitchClass(name));
}

/**
 * Says what the chord a reading names has that the notes do not give, and what the notes give that it has not. The bass
 * the chord was struck with, `struckBass`, has been heard though it no longer sounds.
 */
function shortfallWords(sounding: Sounding, struckBass: string | undefined): string {
  const lacking = listWords(sounding.missing.map(noteWords));
  const strays = listWords(sounding.outside.map(noteWords));
  const isBassLeft = sounding.missing.length === 1 && sounding.missing[0] === struckBass;
  const lackingClause = isBassLeft
    ? `its ${lacking}, heard earlier, no longer sounds`
    : `its ${lacking} ${sounding.missing.length === 1 ? "does" : "do"} not sound and ${sounding.missing.length === 1 ? "is" : "are"} only implied`;
  const strayClause = `the ${strays} that ${sounding.outside.length === 1 ? "sounds" : "sound"} ${sounding.where} ${sounding.outside.length === 1 ? "is" : "are"} not part of it`;
  if (sounding.missing.length > 0 && sounding.outside.length > 0) {
    return `${lackingClause}, and ${strayClause}`;
  }
  return sounding.missing.length > 0 ? lackingClause : strayClause;
}

/** Names a chord heard above a tonic pedal, whose bass is none of its notes, so that it has no position to name. */
function abovePedalPhrase(reading: Reading): string {
  const chord = chordPhrase({ ...reading, inversion: 0 }).replace(` in ${INVERSIONS[0]}`, "");
  return `${chord} above a pedal point, the tonic staying in the bass`;
}

/** Says where a note was struck, as " at m. 2, beat 1", or nothing where the beats are not known. */
function placeWords(input: ExplanationInput, onset: number): string {
  const place = onsetsWords(input, [onset], true);
  return place && ` at ${place}`;
}

/** Says over which bass a reading's chord is heard, after the chord's name, if that is known. */
function overBassWords(
  input: ExplanationInput,
  offer: number,
  struck: { name: string } | undefined,
): string {
  const elsewhere = input.offers[offer]!.bass_elsewhere;
  if (!elsewhere) return struck ? `, with ${noteWords(pitchName(struck.name))} in the bass` : "";
  const place = placeWords(input, elsewhere.onset);
  return elsewhere.is_to_come
    ? `, whose root, ${noteWords(elsewhere.name)}, comes into the bass${place}`
    : `, over the ${noteWords(elsewhere.name)} that was in the bass${place}`;
}

/**
 * Says how one reading hears the notes: the chord it names over its bass, and, where the notes on the beat are not
 * exactly that chord's, which of its notes do not sound and which notes that sound it does not take in.
 */
function hearingSentence(input: ExplanationInput, offer: number): Sentence {
  const reading = input.offers[offer]!.reading;
  const bass = findingsOf(input, offer, "chord.bass_note", "bass");
  const bassNote = bass[0]?.finding.found_notes?.[0];
  const over = overBassWords(input, offer, bassNote);
  const isAbovePedal = !!input.offers[offer]!.above_pedal;
  const sounding = soundingOf(input, offer);
  const chord = isAbovePedal ? abovePedalPhrase(reading) : `${chordPhrase(reading)}${over}`;
  const heard = `Heard as ${readingName(reading)}`;
  if (!sounding) return sentence(`${heard}, the chord is ${chord}.`, bass);
  const source = { kind: "order" as const, offer, comparison: "order.chord_tones" };
  const exact = sounding.missing.length === 0 && sounding.outside.length === 0;
  const text = exact
    ? `${heard}, the notes form ${chord}.`
    : `${heard}, the chord is ${chord}; ${shortfallWords(sounding, bassNote && pitchName(bassNote.name))}.`;
  return { ...sentence(text, bass), sources: [...bass.map((l) => l.source), source] };
}

/** Writes the section on which note is the bass, as each of two readings of the same chord decides it. */
export function bassSection(input: ExplanationInput, question: Question): ExplanationSection {
  const sentences = question.pair.map((offer) => {
    const reading = input.offers[offer]!.reading;
    const bass = findingsOf(input, offer, "chord.bass_note", "bass");
    const note = bass[0]?.finding.found_notes?.[0];
    const sounding = soundingOf(input, offer);
    const named = bassOf(reading);
    const implied = sounding && named !== undefined && !soundsOnBeat(sounding, named);
    const elsewhere = input.offers[offer]!.bass_elsewhere;
    const words = elsewhere
      ? elsewhere.is_to_come
        ? `the bass is ${noteWords(elsewhere.name)}, the chord's root, which comes in${placeWords(input, elsewhere.onset)}`
        : `the bass is still the ${noteWords(elsewhere.name)} heard${placeWords(input, elsewhere.onset)}`
      : !note
        ? "the bass is not recorded"
        : isBassOf(reading, note.name)
          ? `the bass is ${noteWords(note.name)}, on ${onsetsWords(input, [note.onset])}`
          : implied
            ? `the bass is ${noteWords(named)}, the chord's lowest note, which does not sound on the beat and is only implied`
            : `the bass is ${noteWords(named!)}, the chord member sounding lowest at the beat`;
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
    const struck = bass[0]?.finding.found_notes?.[0];
    const elsewhere = input.offers[offer]!.bass_elsewhere;
    const note = elsewhere ?? struck;
    const bassName = note ? noteWords(pitchName(note.name)) : "";
    const start = span?.[0] ?? moment;
    const isBassLater = note !== undefined && note.onset > start + 1e-6;
    const isBassToCome = note !== undefined && note.onset > moment + 1e-6;
    const [bassAtStart, bassNow] = isBassToCome
      ? ["", `, and its bass, ${bassName}, comes in at ${onsetsWords(input, [note.onset], true)}`]
      : isBassLater
        ? [
            "",
            elsewhere ? overBassWords(input, offer, struck) : `, now with ${bassName} in the bass`,
          ]
        : [bassName ? `, with ${bassName} in the bass,` : "", ""];
    // A bass note that is struck after the chord begins is not named as its bass at the start.
    const bassOfNew = !bassName
      ? ""
      : isBassLater
        ? `, and its bass, ${bassName}, comes in at ${onsetsWords(input, [note.onset], true)}`
        : `, with ${bassName} in the bass`;
    const text =
      start < moment - 1e-6
        ? `Heard as ${readingName(reading)}, the chord that began at ${onsetsWords(input, [start], true)}${bassAtStart} goes on through ${here}${bassNow}.`
        : `Heard as ${readingName(reading)}, a new chord begins at ${here}${bassOfNew}.`;
    const found = [...bass, ...findingsOf(input, offer, "offer.chord_start")];
    return because(input, sentence(text, found, struck ? [struck] : []), "chord.bass_note", "bass");
  });
  return { title: `Does the chord change at ${here}?`, sentences };
}

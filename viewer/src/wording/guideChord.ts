import type { FoundNote } from "../analysisDocument";
import { chordPhrase } from "./chordSymbol";
import { capitalized, listWords } from "./grammar";
import { hearingsOf, within } from "./explanationChord";
import { oneFindingEachNote } from "./explanationFigures";
import { soundingSummary } from "./explanationLongSpan";
import { distinctNotes, noteWords, pitchName } from "./explanationNotes";
import { atWords } from "./explanationPlaces";
import {
  type ExplanationInput,
  type ExplanationSection,
  type Sentence,
  because,
  sentence,
} from "./explanationTypes";
import { type Strength, nonchordKind } from "./nonchordKind";
import { missingMemberWords, readingInWords } from "./readingDescription";

const MEMBERS = ["root", "third", "fifth", "seventh"];

/**
 * Writes the section on the chord of one reading, for a learner: the notes struck while it lasts, the
 * chord they form as the reading hears it, and each nonchord tone, named by its kind where it makes one of
 * the usual figures.
 */
export function guideChordSection(input: ExplanationInput): ExplanationSection | null {
  const hearing = hearingsOf(input, input.inspected)[0]!;
  const span = hearing.span;
  const inSpan = hearing.sounding.filter((l) => within(input, l.finding, span));
  if (inSpan.length === 0) return null;
  const notes = distinctNotes(inSpan.flatMap((l) => l.finding.found_notes ?? []));
  const sounding = soundingSummary(input, inSpan, notes) ?? [
    sentence(struckWords(input, notes, span[0]), inSpan.slice(0, 1), notes),
  ];
  const lowest = Math.min(...notes.map((note) => note.midi));
  const members = membersSentence(input, notes, lowest);
  const nonchord = nonchordSentences(input, lowest);
  return {
    title: "The chord",
    sentences: [...sounding, ...(members ? [members] : []), ...nonchord],
  };
}

/** Says which notes are struck while the chord lasts, in turn, and which sound on from before it. */
function struckWords(input: ExplanationInput, notes: FoundNote[], start: number): string {
  const struck = notes.filter((note) => note.onset >= start - 1e-6);
  const held = notes.filter((note) => note.onset < start - 1e-6);
  const byOnset = new Map<number, FoundNote[]>();
  for (const note of struck) byOnset.set(note.onset, [...(byOnset.get(note.onset) ?? []), note]);
  const groups = [...byOnset.entries()].map(([onset, group]) => ({
    names: listWords(group.map((note) => noteWords(note.name))),
    count: group.length,
    at: atWords(input, [onset]),
  }));
  const [first, ...rest] = groups;
  const heldWords = held.length > 0 ? heldClause(input, held, struck) : "";
  if (!first) return `${capitalized(heldWords.replace(/^, (over|under|with) /, ""))} sound on.`;
  const verb = first.count > 1 ? "are struck together" : "is struck";
  const then = rest.length > 0 ? `, then ${listWords(rest.map((g) => `${g.names} ${g.at}`))}` : "";
  return `${first.names} ${verb} ${first.at}${then}${heldWords}.`;
}

/** Names the notes that sound on from before the chord, below or above those struck: ", over G♯3, struck on beat 3". */
function heldClause(input: ExplanationInput, held: FoundNote[], struck: FoundNote[]): string {
  const names = listWords(held.map((note) => noteWords(note.name)));
  const where = atWords(input, [...new Set(held.map((note) => note.onset))]);
  const isBelow = held.every((h) => struck.every((s) => h.midi < s.midi));
  const isAbove = held.every((h) => struck.every((s) => h.midi > s.midi));
  const preposition = isBelow ? "over" : isAbove ? "under" : "with";
  return `, ${preposition} ${names}, struck ${where}`;
}

/** Names the chord members that sound and the chord they form as the reading hears it, and which members are silent. */
function membersSentence(
  input: ExplanationInput,
  notes: FoundNote[],
  lowest: number,
): Sentence | null {
  const hearing = hearingsOf(input, input.inspected)[0]!;
  const reading = hearing.reading;
  const sounding = MEMBERS.flatMap((member) => {
    const note = notes.find((n) => n.role === member);
    return note ? [noteWords(pitchName(note.name))] : [];
  });
  if (sounding.length === 0) return null;
  const bassNote = hearing.bass[0]?.finding.found_notes?.[0];
  const isLowest = bassNote !== undefined && bassNote.midi <= lowest;
  const arrives = bassNote && bassNote.onset > hearing.span[0] + 1e-6;
  const bass =
    !bassNote || !isLowest
      ? ""
      : arrives
        ? `, with ${noteWords(pitchName(bassNote.name))} in the bass from ${atWords(input, [bassNote.onset]).replace(/^on /, "")}`
        : `, with ${noteWords(pitchName(bassNote.name))} in the bass`;
  const silent = MEMBERS.slice(0, (reading.quality ?? "").includes("7") ? 4 : 3).filter(
    (member) => !notes.some((n) => n.role === member),
  );
  const unheard =
    silent.length > 0
      ? `, though ${listWords(missingMemberWords(reading, silent))} ${silent.length > 1 ? "do" : "does"} not sound`
      : "";
  const verb = sounding.length > 1 ? "form" : "forms";
  const text = `Heard as ${readingInWords(reading)}, ${listWords(sounding)} ${verb} ${chordPhrase(reading)}${bass}${unheard}.`;
  return sentence(
    text,
    [...hearing.sounding.slice(0, 1), ...hearing.bass],
    notes.filter((n) => n.role !== "nonchord"),
  );
}

/** Explains each nonchord tone of the reading's own chord: its kind where it has one, and how it moves on. */
function nonchordSentences(input: ExplanationInput, lowest: number): Sentence[] {
  const hearing = hearingsOf(input, input.inspected)[0]!;
  const found = oneFindingEachNote(
    hearing.nonchord.filter((l) => within(input, l.finding, hearing.span)),
  );
  const strength = strengthOf(input);
  const seen = new Set<string>();
  return found.flatMap((located) => {
    const note = located.finding.found_notes?.find((n) => n.role === "nonchord");
    if (!note) return [];
    const figure = nonchordKind(located.finding, hearing.span[0], strength);
    const key = `${pitchName(note.name)} ${figure.kind} ${figure.motion}`;
    if (seen.has(key)) return [];
    seen.add(key);
    const name = noteWords(note.name);
    const subject =
      note.midi <= lowest
        ? `The lowest note, ${name},`
        : `The ${noteWords(pitchName(note.name))} ${atWords(input, [note.onset])}`;
    const target = figure.to ? ` ${atWords(input, [figure.to.onset])}` : "";
    const text = figure.kind
      ? figure.kind === "retardation" || figure.kind === "suspension"
        ? suspensionWords(
            input,
            figure.kind,
            located.finding.found_notes ?? [],
            `${figure.motion}${target}`,
          )
        : `${subject} is ${withArticleFor(figure.kind)}, ${figure.motion}${target}.`
      : `${subject} is a nonchord tone: it ${figure.motion}${target}.`;
    const notes = (located.finding.found_notes ?? []).filter((n) => n.role !== "moves_to");
    const made = sentence(text, [located], notes);
    return [
      figure.about ? because(input, made, "chord.ornamental_dissonance", figure.about) : made,
    ];
  });
}

/** Says how a suspension or retardation is prepared and resolved. */
function suspensionWords(
  input: ExplanationInput,
  kind: string,
  notes: FoundNote[],
  motion: string,
): string {
  const note = notes.find((n) => n.role === "nonchord")!;
  const from = notes.find((n) => n.role === "comes_from");
  const tied = note.onset < (input.offers[input.inspected]!.span?.[0] ?? 0) - 1e-6;
  const struck = atWords(input, [note.onset]);
  const prepared = tied
    ? `struck ${struck} and held over into this chord`
    : `sounded ${from ? atWords(input, [from.onset]) : "just before"} and struck again ${struck}`;
  const what =
    kind === "retardation"
      ? `a retardation, a suspension that resolves upward${tied ? "" : ", here struck again rather than tied"}`
      : `a suspension${tied ? "" : ", here struck again rather than tied"}`;
  return `The ${noteWords(pitchName(note.name))}, ${prepared}, ${motion}: ${what}.`;
}

function withArticleFor(kind: string): string {
  return /^[aeiou]/.test(kind) ? `an ${kind}` : `a ${kind}`;
}

/** Tells how strong a place is: 3 for a downbeat, 2 for another beat, 1 between beats. */
export function strengthOf(input: ExplanationInput): Strength {
  return (time: number) => {
    const place = input.beatOf(time);
    if (!place) return 0;
    if (Math.abs(place.beat - 1) < 1e-6) return 3;
    return Math.abs(place.beat - Math.round(place.beat)) < 1e-6 ? 2 : 1;
  };
}

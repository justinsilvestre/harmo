import type { FoundNote } from "../analysisDocument";
import { listWords } from "./grammar";
import type { ExplanationInput } from "./explanationTypes";
import { onsetsWords } from "./explanationPlaces";

export { atWords, onsetsWords } from "./explanationPlaces";

/** Writes a note name with true sharp and flat signs: "F♯5", "B♭". */
export function noteWords(name: string): string {
  return name.charAt(0) + name.slice(1).replaceAll("#", "♯").replaceAll("b", "♭");
}

/** Drops the octave from a note name: "F#5" to "F#". */
export function pitchName(name: string): string {
  return name.replace(/-?\d+$/, "");
}

/** Keeps one of each note, by its pitch, part and onset, in order of onset and then of pitch. */
export function distinctNotes(notes: FoundNote[]): FoundNote[] {
  const seen = new Map<string, FoundNote>();
  for (const note of notes) seen.set(`${note.midi} ${note.part} ${note.onset}`, note);
  return [...seen.values()].sort((a, b) => a.onset - b.onset || a.midi - b.midi);
}

/** Names the pitch classes of some notes once each, in order of first onset: "B and C". */
export function pitchesWords(notes: FoundNote[]): string {
  const names = [...new Set(distinctNotes(notes).map((note) => noteWords(pitchName(note.name))))];
  return listWords(names);
}

/** Names some notes of one pitch with their places: "the C on beats 3 and 4". */
export function notesAtWords(input: ExplanationInput, notes: FoundNote[]): string {
  const distinct = distinctNotes(notes);
  const pitch = pitchesWords(distinct);
  const where = onsetsWords(
    input,
    distinct.map((note) => note.onset),
  );
  return where ? `the ${pitch} on ${where}` : `the ${pitch}`;
}

/** Says where a note sounds in the texture: "in the melody", "in the bass", or nothing. */
export function voiceWords(note: FoundNote, lowest: boolean): string {
  if (note.melody) return " in the melody";
  return lowest ? " in the bass" : "";
}

const FIGURES: [RegExp, string][] = [
  [/64$/, "⁶₄"],
  [/65$/, "⁶₅"],
  [/43$/, "⁴₃"],
  [/42$/, "⁴₂"],
  [/2$/, "⁴₂"],
  [/6$/, "⁶"],
  [/7$/, "⁷"],
];

/** Writes a Roman numeral with its figures set as a theory text sets them: "V64/V" as "V⁶₄/V", "viio7" as "vii°⁷". */
export function figureWords(figure: string): string {
  return figure
    .split("/")
    .map((part, index) => {
      if (index > 0) return part.replace(/o/g, "°").replace(/ø/g, "ø");
      const numeral = part.replace(/o(?=\d|$)/, "°");
      const found = FIGURES.find(([pattern]) => pattern.test(numeral));
      return found ? numeral.replace(found[0], found[1]) : numeral;
    })
    .join("/");
}

/** Names a reading by its figure and key: "V⁶₄ in G". */
export function readingName(reading: { figure: string; key: string }): string {
  return `${figureWords(reading.figure)} in ${noteWords(reading.key)}`;
}

const DEGREE_NAMES: Record<string, string> = {
  i: "tonic",
  ii: "supertonic",
  iii: "mediant",
  iv: "subdominant",
  v: "dominant",
  vi: "submediant",
  vii: "leading-tone chord",
};

/** Names the function of a Roman numeral: "dominant" for V7, "dominant of the dominant" for V/V. */
export function functionName(figure: string): string | undefined {
  const [own, target] = figure.split("/");
  const name = (numeral: string) => DEGREE_NAMES[numeral.replace(/[^ivIV]/g, "").toLowerCase()];
  const ownName = own && name(own);
  if (!ownName) return undefined;
  if (!target) return ownName;
  const targetName = name(target);
  return targetName ? `${ownName} of the ${targetName}` : undefined;
}

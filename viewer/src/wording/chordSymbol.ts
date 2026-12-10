import type { Reading } from "../analysisDocument";

/** What a chord quality adds to the root in a chord symbol, and its name in words. */
const QUALITIES: Record<string, { suffix: string; words: string; members: number[] }> = {
  M: { suffix: "", words: "major triad", members: [0, 4, 1] },
  m: { suffix: "m", words: "minor triad", members: [0, -3, 1] },
  d: { suffix: "°", words: "diminished triad", members: [0, -3, -6] },
  a: { suffix: "+", words: "augmented triad", members: [0, 4, 8] },
  Mm7: { suffix: "7", words: "dominant seventh chord", members: [0, 4, 1, -2] },
  mm7: { suffix: "m7", words: "minor seventh chord", members: [0, -3, 1, -2] },
  MM7: { suffix: "maj7", words: "major seventh chord", members: [0, 4, 1, 5] },
  dd7: { suffix: "°7", words: "diminished seventh chord", members: [0, -3, -6, -9] },
  dm7: { suffix: "ø7", words: "half-diminished seventh chord", members: [0, -3, -6, -2] },
  mM7: { suffix: "m(maj7)", words: "minor-major seventh chord", members: [0, -3, 1, 5] },
};

/**
 * The augmented sixth chords, which chord symbols name by their kind and bass.
 * The analysis roots the Italian and German chords on the raised fourth degree and the French chord on the second.
 */
const AUGMENTED_SIXTHS: Record<string, { words: string; members: number[] }> = {
  "It+6": { words: "Italian augmented sixth chord", members: [0, -10, -6] },
  "Fr+6": { words: "French augmented sixth chord", members: [0, 4, -6, -2] },
  "Ger+6": { words: "German augmented sixth chord", members: [0, -10, -6, -9] },
};

/** The names of a chord's positions, by the member in the bass: root position, first inversion, and so on. */
export const INVERSIONS = [
  "root position",
  "first inversion",
  "second inversion",
  "third inversion",
];

/** The letters in the order of the line of fifths, where C is 0 and each fifth up adds 1. */
const LETTERS = "FCGDAEB";

/** Returns a note name's place on the line of fifths: C is 0, G is 1, F is -1, F# is 6. */
export function fifthsOf(name: string): number {
  const letter = LETTERS.indexOf(name[0]?.toUpperCase() ?? "C") - 1;
  const accidentals = [...name.slice(1)];
  const sharps = accidentals.filter((sign) => sign === "#").length;
  const doubleSharps = accidentals.filter((sign) => sign === "x").length;
  const flats = accidentals.filter((sign) => sign === "b" || sign === "-").length;
  return letter + 7 * (sharps + 2 * doubleSharps - flats);
}

/** Returns the name of a place on the line of fifths, with "#" and "b" for its accidentals. */
export function noteNameOf(fifths: number): string {
  const letter = LETTERS[(((fifths + 1) % 7) + 7) % 7]!;
  const alteration = Math.floor((fifths + 1) / 7);
  return letter + (alteration > 0 ? "#" : "b").repeat(Math.abs(alteration));
}

/**
 * Says whether a note, named with or without its octave, is the bass that a reading's figure names. A reading
 * offered as heard at the beat names the bass sounding then, which the bass rule's finding for the whole segment
 * of its holder need not be.
 */
export function isBassOf(reading: Reading, noteName: string): boolean {
  const bass = bassOf(reading);
  return bass === undefined || bass === noteName.replace(/-?\d+$/, "");
}

/** Returns the bass note of a reading's chord, as its root and quality spell it, if they are known. */
export function bassOf(reading: Reading): string | undefined {
  const members = (QUALITIES[reading.quality ?? ""] ?? AUGMENTED_SIXTHS[reading.quality ?? ""])
    ?.members;
  const interval = members?.[reading.inversion];
  if (reading.root === undefined || interval === undefined) return undefined;
  return noteNameOf(fifthsOf(reading.root) + interval);
}

/** Returns the names of a reading's chord members, root first, as its root and quality spell them. */
export function chordMemberNames(reading: Reading): string[] {
  const members = (QUALITIES[reading.quality ?? ""] ?? AUGMENTED_SIXTHS[reading.quality ?? ""])
    ?.members;
  if (reading.root === undefined || !members) return [];
  return members.map((interval) => noteNameOf(fifthsOf(reading.root!) + interval));
}

/**
 * Names the chord of a reading as a chord symbol, whatever key it is read in: "G7", "C/E", "F#ø7".
 * The root is spelled as the reading spells it, and a chord that is not in root position names its bass.
 */
export function chordSymbol(reading: Reading): string {
  const { root, quality = "" } = reading;
  const bass = bassOf(reading);
  if (root !== undefined && AUGMENTED_SIXTHS[quality]) return `${quality}/${bass}`;
  const known = QUALITIES[quality];
  if (root === undefined || !known) return reading.chord;
  return `${root}${known.suffix}${reading.inversion > 0 ? `/${bass}` : ""}`;
}

/** Names a chord quality in words, as "minor triad" for m, if it is a triad or seventh chord. */
export function qualityWords(quality: string): string | undefined {
  return QUALITIES[quality]?.words;
}

/** Says what a chord symbol stands for: "G dominant seventh chord, first inversion (B in the bass)". */
export function chordWords(reading: Reading): string {
  const { root, quality = "" } = reading;
  const words = QUALITIES[quality]?.words ?? AUGMENTED_SIXTHS[quality]?.words;
  const bass = bassOf(reading);
  if (root === undefined || !words || !bass) return reading.chord;
  if (AUGMENTED_SIXTHS[quality]) return `${words}, ${bass} in the bass`;
  const position = INVERSIONS[reading.inversion] ?? "inverted";
  return reading.inversion > 0
    ? `${root} ${words}, ${position} (${bass} in the bass)`
    : `${root} ${words}, ${position}`;
}

/** Names a chord with its position, as running text does: "a D major triad in second inversion". */
export function chordPhrase(reading: Reading): string {
  const { root, quality = "" } = reading;
  const words = QUALITIES[quality]?.words ?? AUGMENTED_SIXTHS[quality]?.words;
  if (root === undefined || !words) return reading.chord;
  const name = `${root.charAt(0)}${root.slice(1).replaceAll("#", "♯").replaceAll("b", "♭")} ${words}`;
  if (AUGMENTED_SIXTHS[quality]) return `an ${words}`;
  const position = INVERSIONS[reading.inversion] ?? "inversion";
  const article = /^[AEF]/.test(name) ? "an" : "a";
  return `${article} ${name} in ${position}`;
}

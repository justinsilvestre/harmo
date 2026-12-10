import type { Reading } from "../analysisDocument";
import { bassOf, chordMemberNames, qualityWords } from "./chordSymbol";
import { figureWords, noteWords } from "./explanationNotes";
import { keyWords } from "./keyWords";

const NUMERALS = ["I", "II", "III", "IV", "V", "VI", "VII"];
/** The names of the degrees that a teacher names by their role rather than by number. */
const ROLES: Record<number, string> = { 1: "tonic", 4: "subdominant", 5: "dominant" };
const ORDINALS = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh"];
const INVERSION_WORDS = ["", "first inversion", "second inversion", "third inversion"];
const AUGMENTED_SIXTHS: Record<string, string> = {
  It: "the Italian augmented sixth chord",
  Fr: "the French augmented sixth chord",
  Ger: "the German augmented sixth chord",
};

/**
 * Describes a reading in words, as a teacher would name it to a learner: the chord, then its role in its key.
 * "the D minor chord in second inversion, with A in the bass, the tonic of D minor".
 */
export function readingDescription(reading: Reading): string {
  const chord = chordDescription(reading);
  const role = roleWords(reading);
  if (!role) return chord;
  return role.startsWith("the chord on ")
    ? `${chord}, ${role.slice("the chord ".length)}`
    : `${chord}, ${role}`;
}

/** Names a reading's chord with its position: "the D minor chord in second inversion, with A in the bass". */
export function chordDescription(reading: Reading): string {
  const kind = /^(It|Fr|Ger)/.exec(reading.figure)?.[1];
  if (kind) return AUGMENTED_SIXTHS[kind]!;
  const quality = qualityWords(reading.quality ?? "")?.replace(/ triad$/, " chord");
  if (!reading.root || !quality) return `the chord ${reading.chord}`;
  const bass = bassOf(reading);
  const position = INVERSION_WORDS[reading.inversion];
  const inverted = position && bass ? ` in ${position}, with ${noteWords(bass)} in the bass` : "";
  return `the ${noteWords(reading.root)} ${quality}${inverted}`;
}

/** Says a reading's role in its key: "the tonic of D minor", "the chord on the sixth degree of F major". */
function roleWords(reading: Reading): string | undefined {
  const [main, applied] = reading.figure.split("/");
  const key = keyWords(reading.key);
  const degree = degreeOf(main ?? "");
  if (degree === undefined) return undefined;
  if (applied !== undefined) {
    const target = degreeOf(applied);
    if (target === undefined) return undefined;
    return `${degreeRole(degree)} of ${degreeName(target)} in ${key}`;
  }
  if (main?.startsWith("N")) return `the Neapolitan chord of ${key}`;
  return ROLES[degree]
    ? `the ${ROLES[degree]} of ${key}`
    : `the chord on the ${ORDINALS[degree - 1]} degree of ${key}`;
}

/** Reads the degree of a Roman numeral, whatever its case and accidentals: "bVI" is 6. */
function degreeOf(numeral: string): number | undefined {
  const match = /^[b#]*(VII|VI|V|IV|III|II|I)/i.exec(numeral);
  if (!match) return undefined;
  return NUMERALS.indexOf(match[1]!.toUpperCase()) + 1;
}

/** The chord a degree's numeral names when it is applied to another: "the dominant", "the leading-tone chord". */
function degreeRole(degree: number): string {
  if (degree === 7) return "the leading-tone chord";
  return ROLES[degree] ? `the ${ROLES[degree]}` : `the chord on the ${ORDINALS[degree - 1]} degree`;
}

/** Names a degree as the goal of an applied chord: "the dominant", "the sixth degree". */
function degreeName(degree: number): string {
  return ROLES[degree] ? `the ${ROLES[degree]}` : `the ${ORDINALS[degree - 1]} degree`;
}

/** Names the members of a reading's chord that the notes heard do not sound: "its fifth, A". */
export function missingMemberWords(reading: Reading, members: string[]): string[] {
  const names = chordMemberNames(reading);
  const order = ["root", "third", "fifth", "seventh"];
  return members.map((member) => {
    const name = names[order.indexOf(member)];
    return name ? `its ${member}, ${noteWords(name)},` : `its ${member}`;
  });
}

/** Names a reading for a learner, its key in words: "V⁷ in D minor". */
export function readingInWords(reading: Reading): string {
  return `${figureWords(reading.figure)} in ${keyWords(reading.key)}`;
}

import { expect, test } from "vitest";
import type { JointOffer } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import type { Question } from "./explanationQuestions";
import { functionHeading, whichChordSection } from "./explanationOtherChord";

test.each([
  ["V7", "Mm7", "dominant seventh"],
  ["V7/V", "Mm7", "dominant seventh of the dominant"],
  ["viio7/V", "o7", "leading-tone seventh chord of the dominant"],
  ["viio7", "o7", "leading-tone seventh chord"],
  ["I64", "M", "tonic six-four"],
])("heads a question about %s as the %s", (figure, quality, words) => {
  const inversion = figure.endsWith("64") ? 2 : 0;
  expect(functionHeading(reading("C", figure, { quality, inversion }))).toBe(words);
});

const standings = (notes: string[], outside: string[], missing: string[]) => [
  { comparison: "order.chord_tones", kind: "chord_tones", notes, outside },
  { comparison: "order.complete", kind: "complete", missing },
];

function hearings(offers: JointOffer[]): string[] {
  const input = { offers, inspected: 0, beatOf: () => undefined, measureOf: () => undefined };
  const question: Question = { kind: "chord", answers: [], pair: [0, 1] };
  return whichChordSection(input, question).sentences.map((s) => s.text);
}

const bass = (name: string) => [
  {
    rule: "chord.bass_note",
    kind: "bass",
    slice: 0,
    found_notes: [{ slice: 0, name, midi: 60, onset: 0, part: 0, melody: false, role: "root" }],
  },
];

test("says the notes form a chord only where they are the chord's notes, and otherwise what sounds and what is implied", () => {
  const rising = offer("C", "viio64/vi", {
    order: standings(["C#", "D"], ["C#"], ["G#", "B"]),
    findings: bass("D4"),
  });
  rising.reading = reading("C", "viio64/vi", { root: "G#", quality: "d", inversion: 2 });
  const whole = offer("G", "I6", {
    order: standings(["G", "B", "D"], [], []),
    findings: bass("B3"),
  });
  whole.reading = reading("G", "I6", { root: "G", quality: "M", inversion: 1 });
  const [first, second] = hearings([rising, whole]);
  expect(first).toBe(
    "Heard as vii°⁶₄/vi in C, the chord is a G♯ diminished triad in second inversion, with D in the bass; its G♯ and B do not sound and are only implied, and the C♯ that sounds on this beat is not part of it.",
  );
  expect(second).toBe(
    "Heard as I⁶ in G, the notes form a G major triad in first inversion, with B in the bass.",
  );
});

import { expect, test } from "vitest";
import type { FoundNote, RuleFinding } from "../analysisDocument";
import { offer } from "../testing/documentBuilders";
import { manyNonchordSentences, soundingSummary } from "./explanationLongSpan";
import type { ExplanationInput, Located } from "./explanationTypes";

const INPUT: ExplanationInput = {
  offers: [offer("C", "I", 0, { span: [0, 40] })],
  inspected: 0,
  beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
  measureOf: () => "1",
};

function note(name: string, midi: number, onset: number, role = "root"): FoundNote {
  return { slice: onset, name, midi, onset, part: 0, melody: false, role };
}

/** A note outside the chord at `onset`: a passing note that steps up to the next note, or a note of no kind that leaps. */
function nonchord(name: string, midi: number, onset: number, stepped: boolean): Located {
  const to = note(stepped ? "D4" : "G4", stepped ? midi + 2 : midi + 7, onset + 1, "step_to");
  const finding: RuleFinding = {
    rule: "chord.ornamental_dissonance",
    kind: "nonchord_tone",
    slice: onset,
    found_notes: [note(name, midi, onset, "nonchord"), to],
    conditions: [
      stepped ? { name: "passing_tone", bears: "for" } : { name: "no_kind", bears: "against" },
    ],
    raw: 1,
    weighted: 1,
  };
  return {
    finding,
    source: { kind: "finding", offer: 0, finding: onset },
    reading: INPUT.offers[0]!.reading,
  };
}

function cs(count: number): FoundNote[] {
  return Array.from({ length: count }, (_, index) => note("C4", 60, index));
}

test("leaves a stretch of few notes to be named note by note", () => {
  expect(soundingSummary(INPUT, [], cs(10))).toBeNull();
});

test("sums up a long stretch by its count of notes, its measures and its pitches", () => {
  const notes = [...cs(30), note("E4", 64, 31), note("G4", 67, 32), note("A4", 69, 33)];
  expect(soundingSummary(INPUT, [], notes)?.[0]?.text).toBe(
    "Over mm. 1–9, the music sounds 33 notes, most often C, E and G; it also sounds A.",
  );
});

test("leaves few notes outside the chord to be explained one by one", () => {
  const found = [0, 4, 8].map((onset) => nonchord("C4", 60, onset, true));
  expect(manyNonchordSentences(INPUT, found)).toBeNull();
});

test("sums up many notes outside the chord by pitch and by how often they are usual decorating notes", () => {
  const found = [0, 4, 8, 12, 16, 20, 24, 28, 32].map((onset, index) =>
    nonchord("C4", 60, onset, index < 6),
  );
  expect(manyNonchordSentences(INPUT, found)?.[0]?.text).toBe(
    "The C is heard outside the chord 9 times, across mm. 1–9: 6 times it is one of the usual kinds of decorating note and 3 times it is not.",
  );
});

test("counts a note found in several slices once", () => {
  const found = [0, 4, 8, 12, 16, 20, 24, 28, 32].map((onset) => nonchord("C4", 60, onset, true));
  const again = found.map((located) => ({
    ...located,
    finding: { ...located.finding, slice: (located.finding.slice ?? 0) + 1 },
  }));
  expect(manyNonchordSentences(INPUT, [...found, ...again])?.[0]?.text).toBe(
    "The C is heard outside the chord 9 times, across mm. 1–9: each time it is one of the usual kinds of decorating note.",
  );
});

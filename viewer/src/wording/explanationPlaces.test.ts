import { expect, test } from "vitest";
import { offer } from "../testing/documentBuilders";
import { atWords, onsetsWords } from "./explanationPlaces";
import type { ExplanationInput } from "./explanationTypes";

/** An input in 4/4 whose readings share the stretch from `start` to `end`, in quarter notes. */
function inputOver(start: number, end: number): ExplanationInput {
  return {
    offers: [offer("C", "I", { span: [start, end] })],
    inspected: 0,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf: () => "1",
  };
}

test.each([
  [[1], "on beat 2"],
  [[1.5], "on the off-beat after beat 2"],
  [[1.25], "on the second sixteenth of beat 2"],
  [[1.75], "on the last sixteenth of beat 2"],
  [[1.33, 1.67], "in beat 2"],
])("names the place of notes at %j within the stretch's one measure as %s", (onsets, words) => {
  expect(atWords(inputOver(0, 4), onsets)).toBe(words);
});

test("names the measure of a place where the stretch crosses a bar line", () => {
  expect(atWords(inputOver(2, 6), [5])).toBe("on beat 2 of m. 2");
});

test("names the measure of a place outside the stretch's one measure", () => {
  expect(atWords(inputOver(4, 8), [1])).toBe("on beat 2 of m. 1");
});

test("sums up more than four places by their count and measures", () => {
  expect(atWords(inputOver(0, 4), [1, 5, 9, 13, 17])).toBe("at 5 places across mm. 1–5");
});

test("names the measure of a single beat where the stretch crosses a bar line", () => {
  expect(onsetsWords(inputOver(2, 6), [4])).toBe("m. 2, beat 1");
});

import { expect, test } from "vitest";
import { offeredNote } from "./countSentences";

test.each([
  [1, "As they stood 1 quarter note after the chord began"],
  [2, "As they stood 2 quarter notes after the chord began"],
  [0.5, "As they stood 0.5 quarter notes after the chord began"],
])("a lag of %s quarter notes is written in agreement", (lag, start) => {
  expect(offeredNote(lag).startsWith(start)).toBe(true);
});

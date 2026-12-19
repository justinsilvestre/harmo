import { expect, test } from "vitest";
import { phraseEnding, reading } from "../testing/documentBuilders";
import { phraseFavourWords } from "./phraseFavourWords";
import { readingBeside, readingInKey } from "./readingWords";

test("a reading is named with its key", () => {
  expect(readingInKey(reading("G", "V7/IV"))).toBe("V7/IV in G");
});

test("beside a reading in the same key, a reading is named by its numeral alone", () => {
  expect(readingBeside(reading("G", "I"), "G")).toBe("I");
});

test("beside a reading in another key, a reading names its key first", () => {
  expect(readingBeside(reading("C", "V7"), "G")).toBe("C: V7");
});

test("an ending with no cadence, fermata or gap is placed by length and parallelism", () => {
  const trace = [{ rule: "phrase.length", found: "" }];
  expect(phraseFavourWords(phraseEnding(8, { trace }))).toBe("length and parallelism");
});

test("an ending names everything that favours it", () => {
  const trace = [
    { rule: "phrase.cadence", found: "" },
    { rule: "phrase.fermata", found: "" },
  ];
  const ending = phraseEnding(8, { trace, cadence: { kind: "PAC", key: "G" } });
  expect(phraseFavourWords(ending)).toBe("PAC in G, fermata");
});

import { expect, test } from "vitest";
import { keyChange } from "../testing/documentBuilders";
import { heardByWords, offeredKeyChangeWords } from "./offeredWords";

test("the readings that hear something are named by their rank", () => {
  const hearers = [
    { rank: 1, key: "C", figure: "I" },
    { rank: 3, key: "G", figure: "IV" },
  ];
  expect(heardByWords(hearers)).toBe(
    "heard by the readings offered there ranked first and third (I in C and IV in G)",
  );
});

test("readings that share a rank name it once", () => {
  const hearers = [
    { rank: 1, shares_rank: true, key: "C", figure: "I" },
    { rank: 1, shares_rank: true, key: "G", figure: "IV" },
  ];
  expect(heardByWords(hearers)).toBe(
    "heard by the readings offered there ranked first (I in C and IV in G)",
  );
});

test("a reading that shares its rank is one of those ranked so", () => {
  expect(heardByWords([{ rank: 2, shares_rank: true, key: "G", figure: "V" }])).toBe(
    "heard by one of the readings offered there ranked second, V in G",
  );
});

test("a key change through a pivot chord names the chord", () => {
  const change = keyChange(["C", "G"], 8, [6, "IV", "I"]);
  const until = { slice: 8, time: 8, measure: change.measure };
  expect(offeredKeyChangeWords({ ...change, until })).toBe(
    "a change of key from C major to G major through the pivot chord C: IV = G: I",
  );
});

test("a key change that may begin in a later bar says by when", () => {
  const until = { slice: 16, time: 16, measure: "5" };
  expect(offeredKeyChangeWords({ ...keyChange(["C", "G"], 8), until })).toBe(
    "a change of key from C major to G major, beginning by m. 5",
  );
});

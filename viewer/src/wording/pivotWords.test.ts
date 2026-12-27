import { expect, test } from "vitest";
import type { KeyChange } from "../analysisDocument";
import { keyChange, reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import {
  PIVOT_MEANING,
  keyChangeSentence,
  pivotFinalSentence,
  pivotHeardSentence,
  pivotHint,
  pivotStatusSentence,
} from "./pivotWords";

/** Key changes through a pivot chord, between major keys and to and from a minor key named by a vowel. */
const majorToMajor = keyChange(["C", "G"], 18, [16, "IV", "I"]);
const majorToMinor = keyChange(["C", "a"], 18, [16, "ii", "iv"]);
const minorToMajor = keyChange(["a", "E"], 18, [16, "i", "iv"]);
const withoutPivot = keyChange(["C", "a"], 18);
const ofMode = keyChange(["a", "A"], 18, undefined, { passage: "change_of_mode" });

const SENTENCES: [string, string, string][] = [
  [
    "the hover text of a pivot chord",
    pivotHint(majorToMajor),
    "Pivot chord: IV in C major and I in G major. The key changes through it.",
  ],
  [
    "the hover text of a pivot chord into a minor key",
    pivotHint(majorToMinor),
    "Pivot chord: ii in C major and iv in A minor. The key changes through it.",
  ],
  [
    "the status of a pivot chord",
    pivotStatusSentence(majorToMajor),
    "This chord belongs to both keys: it is IV in C major and I in G major. The change of key from C major to G major passes through it.",
  ],
  [
    "the status of a pivot chord out of a minor key",
    pivotStatusSentence(minorToMajor),
    "This chord belongs to both keys: it is i in A minor and iv in E major. The change of key from A minor to E major passes through it.",
  ],
  [
    "the main line's reading of a pivot chord",
    pivotFinalSentence(reading("a", "iv")),
    "In the main line, the readings ranked first two bars later, it is written as iv in A minor.",
  ],
  [
    "the moment a pivot chord was heard",
    pivotHeardSentence(majorToMinor, "m. 5, beat 3"),
    "The listener first heard it as the pivot at m. 5, beat 3, once the music had brought in A minor.",
  ],
  [
    "a pivot chord whose moment is not known",
    pivotHeardSentence(majorToMajor, undefined),
    "The analysis does not say when the listener first heard it as the pivot.",
  ],
  [
    "the note on a span that is the pivot chord",
    keyChangeSentence(majorToMinor, true, "m. 5, beat 1"),
    "This chord is the pivot chord of the change of key from C major to A minor: C: ii = a: iv.",
  ],
  [
    "the note on the first span of a key reached through a pivot chord",
    keyChangeSentence(minorToMajor, false, "m. 5, beat 1"),
    "The main line, the readings ranked first two bars later, is in E major from here. The change of key from A minor passes through the pivot chord a: i = E: iv at m. 5, beat 1.",
  ],
  [
    "the note on a key change without a pivot chord",
    keyChangeSentence(withoutPivot, false, ""),
    "The key changes here from C major to A minor without a pivot chord: no chord that belongs to both keys leads into it.",
  ],
  [
    "the note on a change of mode",
    keyChangeSentence(ofMode, false, ""),
    "The mode changes here, from A minor to A major. The tonic stays the same, so this is not a modulation and it has no pivot chord.",
  ],
  ["what a pivot chord is", PIVOT_MEANING, PIVOT_MEANING],
];

test.each(SENTENCES)("%s is said in full", (_, said, expected) => {
  expect(said).toBe(expected);
});

test.each(SENTENCES)("%s is well formed", (_, said) => {
  expect(sentenceFaults(said)).toEqual([]);
});

test("a key change without a pivot chord has no hover text for one", () => {
  expect(pivotHint(withoutPivot as KeyChange)).toBe("");
});

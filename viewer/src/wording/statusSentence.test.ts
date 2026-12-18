import { expect, test } from "vitest";
import type { Cadence } from "../analysisDocument";
import { analysis, cadence, offer, phraseEnding, segment } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import {
  cadenceStatusSentence,
  otherReadingSentence,
  phraseStatusSentence,
  readingStatusSentence,
} from "./statusSentence";

/** A span of V7/IV in G whose readings offered beside it are the given ones, open to interpretation. */
function openSpan(others: ReturnType<typeof offer>[]) {
  const top = offer("G", "V7/IV");
  return segment(0, 1, "V7/IV", {
    status: "Interpretive",
    offered: { beam_slice: 0, joint: [top, ...others] },
  });
}

function readingStatus(others: ReturnType<typeof offer>[]): string {
  const span = openSpan(others);
  return readingStatusSentence(analysis([span]), span);
}

const READING_CASES: [string, string][] = [
  ["settled", "Settled: no other Roman-numeral reading comes close."],
  [
    "open between two readings",
    "Open to interpretation: the Roman-numeral readings V7/IV in G and V7 in C are close.",
  ],
  [
    "open between three readings",
    "Open to interpretation: the Roman-numeral readings V7/IV in G, V7 in C and I in F are close.",
  ],
  [
    "open with no close reading listed",
    "Open to interpretation: another Roman-numeral reading comes close.",
  ],
];

function readingCase(name: string): string {
  if (name === "settled") {
    const span = segment(0, 1, "I");
    return readingStatusSentence(analysis([span]), span);
  }
  if (name === "open between two readings") return readingStatus([offer("C", "V7")]);
  if (name === "open between three readings")
    return readingStatus([offer("C", "V7"), offer("F", "I")]);
  return readingStatus([offer("G", "vi", { recalled: true })]);
}

test.each(READING_CASES)("a span that is %s says so", (name, text) => {
  expect(readingCase(name)).toBe(text);
});

test.each(READING_CASES)("the status of a span that is %s is well formed", (name) => {
  expect(sentenceFaults(readingCase(name))).toEqual([]);
});

test("another reading names the one ranked first at the end", () => {
  expect(otherReadingSentence(segment(0, 1, "I"))).toBe(
    "This is one of the other Roman-numeral readings offered here; the one ranked first once the whole piece is heard is I in G.",
  );
});

const CADENCE_CASES: [string | null, string][] = [
  [
    "PAC",
    "Open to interpretation: this arrival could also be heard as a perfect authentic cadence in C.",
  ],
  [
    "IAC",
    "Open to interpretation: this arrival could also be heard as an imperfect authentic cadence in C.",
  ],
  ["HC", "Open to interpretation: this arrival could also be heard as a half cadence in C."],
  ["DC", "Open to interpretation: this arrival could also be heard as a deceptive cadence in C."],
  ["EC", "Open to interpretation: this arrival could also be heard as an evaded cadence in C."],
  ["PC", "Open to interpretation: this arrival could also be heard as a plagal cadence in C."],
  [null, "Open to interpretation: this arrival could also be heard as no cadence at all."],
];

function openCadence(kind: string | null): Cadence {
  const other = kind === null ? null : { kind, key: "C" };
  const alternatives = [{ cadence: other, score_gap: 0.8, within_reading: false, trace: [] }];
  return cadence(4, 2, { status: "Interpretive", alternatives });
}

test.each(CADENCE_CASES)("a cadence open to a %s says what else it may be", (kind, text) => {
  expect(cadenceStatusSentence(openCadence(kind))).toBe(text);
});

test.each(CADENCE_CASES)("the status of a cadence open to a %s is well formed", (kind) => {
  expect(sentenceFaults(cadenceStatusSentence(openCadence(kind)))).toEqual([]);
});

test("a settled cadence says so", () => {
  expect(cadenceStatusSentence(cadence(4, 2))).toBe(
    "Settled: no other reading of this cadence comes close.",
  );
});

test("a phrase ending open to interpretation says so", () => {
  expect(phraseStatusSentence(phraseEnding(8, { status: "Interpretive" }))).toBe(
    "Open to interpretation: another reading of where the phrase ends is nearly as good.",
  );
});

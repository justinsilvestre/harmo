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
  ["settled", "No other Roman-numeral reading is offered."],
  ["open between two readings", "Here harmo also offers this Roman-numeral reading: V7 in C."],
  [
    "open between three readings",
    "Here harmo also offers these Roman-numeral readings: V7 in C and I in F.",
  ],
  ["open with no other reading listed", "No other Roman-numeral reading is offered."],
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

test("another reading names the main line's", () => {
  expect(otherReadingSentence(segment(0, 1, "I"))).toBe(
    "This is one of the other Roman-numeral readings offered here; the main line, the reading ranked first two bars later, has I in G.",
  );
});

const CADENCE_CASES: [string | null, string][] = [
  ["PAC", "At this arrival harmo also offers a perfect authentic cadence in C."],
  ["IAC", "At this arrival harmo also offers an imperfect authentic cadence in C."],
  ["HC", "At this arrival harmo also offers a half cadence in C."],
  ["DC", "At this arrival harmo also offers a deceptive cadence in C."],
  ["EC", "At this arrival harmo also offers an evaded cadence in C."],
  ["PC", "At this arrival harmo also offers a plagal cadence in C."],
  [null, "At this arrival harmo also offers hearing no cadence."],
];

function openCadence(kind: string | null): Cadence {
  const other = kind === null ? null : { kind, key: "C" };
  const alternatives = [{ cadence: other, within_reading: false, trace: [] }];
  return cadence(4, 2, { status: "Interpretive", alternatives });
}

test.each(CADENCE_CASES)("a cadence open to a %s says what else it may be", (kind, text) => {
  expect(cadenceStatusSentence(openCadence(kind))).toBe(text);
});

test.each(CADENCE_CASES)("the status of a cadence open to a %s is well formed", (kind) => {
  expect(sentenceFaults(cadenceStatusSentence(openCadence(kind)))).toEqual([]);
});

test("a settled cadence says so", () => {
  expect(cadenceStatusSentence(cadence(4, 2))).toBe("No other reading of this cadence is offered.");
});

test("a phrase ending open to interpretation says so", () => {
  expect(phraseStatusSentence(phraseEnding(8, { status: "Interpretive" }))).toBe(
    "Another placement of this phrase ending is offered.",
  );
});

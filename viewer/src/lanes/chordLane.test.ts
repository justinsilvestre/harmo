import { expect, test } from "vitest";
import type { JointOffer, Reading } from "../analysisDocument";
import { analysis, reading, segment } from "../testing/documentBuilders";
import { chordLane } from "./chordLane";
import { numeralStacks } from "./numeralLane";

const g7 = { chord: "GMm7", root: "G", quality: "Mm7" };
const gMajor = { chord: "GM", root: "G", quality: "M" };
const eMinor = { chord: "Em", root: "E", quality: "m" };

const offered = (offer: Reading): JointOffer => ({ reading: offer });

/** A span read as V7/IV in G, with the other readings given. */
function chordsOf(others: Reading[], status: "Determined" | "Interpretive") {
  const own = reading("G", "V7/IV", g7);
  const joint = [offered(own), ...others.map(offered)];
  const span = segment(0, 4, "V7/IV", { reading: own, status, offered: { beam_slice: 0, joint } });
  const document = analysis([span]);
  return chordLane(numeralStacks(document, undefined)).rows.map((row) => row[0]);
}

test("readings that differ only in key show one chord", () => {
  const rows = chordsOf([reading("C", "V7", g7)], "Interpretive");
  expect(rows.map((box) => box?.label)).toEqual(["G7"]);
});

test("a span open between readings of one chord is not open between chords", () => {
  const rows = chordsOf([reading("C", "V7", g7)], "Interpretive");
  expect(rows[0]).toMatchObject({ uncertain: false, block: undefined });
});

test("readings that name different chords are stacked in the order offered", () => {
  const rows = chordsOf([reading("G", "I", gMajor)], "Interpretive");
  expect(rows.map((box) => box?.label)).toEqual(["G7", "G"]);
});

test("a span open between different chords joins them in one block", () => {
  const rows = chordsOf([reading("G", "I", gMajor), reading("G", "vi", eMinor)], "Interpretive");
  expect(rows.map((box) => box?.block)).toEqual(["first", "middle", "last"]);
});

test("a chord in a settled span stays outside the block", () => {
  const rows = chordsOf([reading("G", "I", gMajor)], "Determined");
  expect(rows[1]).toMatchObject({ label: "G", block: undefined });
});

test("a chord's hover text names the readings that share it", () => {
  const rows = chordsOf([reading("C", "V7", g7)], "Interpretive");
  expect(rows[0]?.hint).toBe(
    "G7: G dominant seventh chord, root position. Read as V7/IV in G, m. 1. Also read as V7 in C.",
  );
});

test("selecting a chord selects the first reading listed that names it", () => {
  const rows = chordsOf([reading("G", "I", gMajor)], "Interpretive");
  expect(rows[1]?.selection).toEqual({ kind: "reading", span: 0, offer: 1 });
});

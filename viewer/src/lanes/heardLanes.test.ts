import { expect, test } from "vitest";
import { listeningOf } from "../listening/listening";
import { chorale001 } from "../testing/chorale001";
import type { LaneBox } from "./lane";
import { laneContentsAt } from "./laneContentsAt";

const listening = listeningOf(chorale001)!;
const lanesAt = (slice: number) => laneContentsAt(chorale001, { listening, slice });
const rowsOf = (slice: number, id: string) => lanesAt(slice).find((lane) => lane.id === id)!.rows;
const at = (boxes: LaneBox[], time: number) =>
  boxes.find((box) => box.start <= time && time < box.end);

test("the first row shows the reading as heard up to the playhead", () => {
  expect(at(rowsOf(51, "numerals")[0]!, 39)).toMatchObject({ label: "C: V7", revised: undefined });
});

test("a segment that later music revises says only how the listener hears it at the playhead", () => {
  expect(at(rowsOf(51, "numerals")[0]!, 39)?.hint).toBe(
    "V7 in C, m. 14 (open to interpretation: other readings are offered here)",
  );
});

test("a segment heard at the playhead selects what the listener holds, not a span of the reading ranked first at the end", () => {
  expect(at(rowsOf(51, "numerals")[0]!, 36)?.selection).toEqual({
    kind: "held",
    start: 36,
    offer: null,
  });
});

test("a segment ends where the listener holds it to end, not where the reading ranked first at the end divides it", () => {
  expect(at(rowsOf(50, "numerals")[0]!, 37)).toMatchObject({ start: 37, end: 40 });
});

test("the figure heard at the beat is offered beside the readings, in its own look", () => {
  expect(at(rowsOf(51, "numerals")[2]!, 32)).toMatchObject({
    label: "I43",
    look: "beat",
    selection: { kind: "heldBeat", start: 32, chord: 0 },
  });
});

test("the chord heard at the beat is offered beside the chords", () => {
  expect(at(rowsOf(51, "chords")[2]!, 32)).toMatchObject({ label: "Gmaj7/D", look: "beat" });
});

test("nothing is shown of the music after the slice sounding", () => {
  expect(
    Math.max(...lanesAt(51).flatMap((lane) => lane.rows.flat().map((box) => box.start))),
  ).toBeLessThan(42);
});

test("the readings offered so far are stacked under the music they were offered for", () => {
  expect(at(rowsOf(51, "numerals")[1]!, 39)?.label).toBe("G: V7/IV");
});

test("the readings of a span not yet offered are not shown", () => {
  expect(at(rowsOf(51, "numerals")[1]!, 40)).toBeUndefined();
});

test("the key lane keeps the committed key while another key only leads", () => {
  expect(rowsOf(51, "key")[0]?.map((box) => box.label)).toEqual(["G major"]);
});

test("the key that leads against the committed key is shown as its rival", () => {
  expect(rowsOf(51, "key")[2]).toMatchObject([{ start: 39, end: 42, label: "or C major" }]);
});

test("the committed key changes once the listener is committed to another key", () => {
  expect(rowsOf(57, "key")[0]?.map((box) => [box.start, box.label])).toEqual([
    [0, "G major"],
    [40, "C major"],
    [43, "G major"],
  ]);
});

test("a band of the committed key selects the key as the listener holds it there", () => {
  expect(rowsOf(51, "key")[0]?.[0]?.selection).toMatchObject({ kind: "heldKey" });
});

test("a cadence is shown once the listener has heard it", () => {
  expect([49, 50].map((slice) => rowsOf(slice, "cadences").flat().length)).toEqual([1, 2]);
});

const endingMarks = (slice: number) =>
  rowsOf(slice, "phrases")[0]!.flatMap((box) => box.mark ?? []);

test("the phrase endings shown are those of the reading as heard up to the playhead", () => {
  expect(endingMarks(51)).toEqual([10, 19, 28, 40]);
});

test("an ending that later music gives up looks like any other while the listener hears it", () => {
  expect(rowsOf(50, "phrases")[0]?.find((box) => box.mark === 37)).toMatchObject({
    selection: { kind: "heldPhrase" },
  });
});

test("no label of the listener's view is marked as revised", () => {
  const boxes = [49, 50, 51, 52].flatMap((slice) =>
    lanesAt(slice).flatMap((lane) => lane.rows.flat()),
  );
  expect(boxes.filter((box) => box.revised || box.ghost)).toEqual([]);
});

test("no label of the listener's view selects anything of the reading ranked first at the end", () => {
  const kinds = lanesAt(51).flatMap((lane) =>
    lane.rows.flat().flatMap((box) => box.selection?.kind ?? []),
  );
  expect(kinds.filter((kind) => !kind.startsWith("held"))).toEqual([]);
});

test("an ending is not shown before the listener hears it", () => {
  expect(endingMarks(49)).toEqual([10, 19, 28]);
});

test("the phrase that has not ended yet stays open", () => {
  expect(rowsOf(30, "phrases")[0]?.at(-1)).toMatchObject({ start: 20, open: true });
});

test("the final view keeps a trace of an ending that was heard at the time and given up", () => {
  const final = laneContentsAt(chorale001, undefined).find((lane) => lane.id === "phrases")!;
  expect(final.rows[1]).toMatchObject([{ mark: 37, ghost: true }]);
});

test("after the last slice the listener holds the chords of the reading ranked first at the end", () => {
  const final = laneContentsAt(chorale001, undefined).find((lane) => lane.id === "chords")!
    .rows[0]!;
  expect(rowsOf(79, "chords")[0]?.map((box) => [box.start, box.label])).toEqual(
    final.map((box) => [box.start, box.label]),
  );
});

const finalNumerals = laneContentsAt(chorale001, undefined).find((lane) => lane.id === "numerals")!
  .rows[0]!;

test("the final view marks a chord that the listener heard otherwise at the time", () => {
  expect(at(finalNumerals, 39)).toMatchObject({ label: "V7/IV", revised: true });
});

test("the final view says how a revised chord was heard at the time", () => {
  expect(at(finalNumerals, 39)?.hint).toBe(
    "V7/IV in G, m. 14. Ranked first at the time: V7 in C. Open to interpretation: other readings are offered here.",
  );
});

test("the final view leaves a chord unmarked that the listener heard the same at the time", () => {
  expect(at(finalNumerals, 36)?.revised).toBeUndefined();
});

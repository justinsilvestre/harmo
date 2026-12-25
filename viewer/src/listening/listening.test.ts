import { expect, test } from "vitest";
import { chorale001 } from "../testing/chorale001";
import { readingInKey } from "../wording/readingWords";
import { cadencesHeldAt, finalCadenceOf, firstHeldAfter, givenUpAfter } from "./heldCadences";
import { latestHeld, listeningOf, offeredBy, segmentAt, sliceAt, spanOffers } from "./listening";
import { barStep, endPosition, nearestStop, timeOfPosition } from "./playheadSteps";

const listening = listeningOf(chorale001)!;
const names = (moment: number) =>
  listening.held[moment]!.map((held) => `${held.start} ${readingInKey(held.reading)}`);
const plain = (segments: { start: number; end: number; reading: unknown }[]) =>
  segments.map(({ start, end, reading }) => ({ start, end, reading }));

test("the reading held after the last slice is the reading ranked first at the end", () => {
  expect(plain(listening.held.at(-1)!)).toEqual(plain(chorale001.segments));
});

test("a moment keeps the segments before the first one it lists", () => {
  expect(names(13).slice(0, 6)).toEqual(names(12).slice(0, 6));
});

test("a moment replaces the segments from the first one it lists", () => {
  expect(names(13).slice(6)).toEqual(["6 vi in G", "7 IV in G", "8.5 viio6 in G", "9 I in G"]);
});

test("at the downbeat of m. 15 the listener holds the dominant of m. 14 in C", () => {
  expect(readingInKey(segmentAt(listening.held[51]!, 39)!.reading)).toBe("V7 in C");
});

test("a chord's readings offered once settled replace those offered at the time when the listener has heard that far", () => {
  const span = chorale001.segments[5]!;
  const settled = { beam_slice: span.offered.beam_slice + 4, joint: [] };
  const segments = chorale001.segments.map((other) =>
    other === span ? { ...span, settled } : other,
  );
  const heard = listeningOf({ ...chorale001, segments })!;
  const at = (slice: number) => offeredBy(heard, slice, span.start)?.offered;
  expect([at(settled.beam_slice - 1), at(settled.beam_slice)]).toEqual([span.offered, settled]);
});

test("a listener can report the states of a slice only once the music the rules listened to has been heard", () => {
  const slices = chorale001.slices!.map((slice, index) => ({ ...slice, given_slice: index + 3 }));
  const heard = listeningOf({ ...chorale001, slices })!;
  expect([2, 3, 10].map((slice) => latestHeld(heard, slice))).toEqual([-1, 0, 7]);
});

test("the readings offered for a span say how long after it began they could be given", () => {
  const span = chorale001.segments[5]!;
  const offered = { ...span.offered, given_at: span.start + 3.25 };
  expect(spanOffers(chorale001, { start: span.start, offered }).lag).toBe(3.25);
});

test("a document without moments has no listening", () => {
  expect(listeningOf({ ...chorale001, moments: undefined })).toBeUndefined();
});

test("the slice sounding at a time is the one that has begun by then", () => {
  expect(sliceAt(listening, 40.5)).toBe(51);
});

test("a cadence is held from the slice that confirms it", () => {
  const held = [49, 50].map((slice) =>
    cadencesHeldAt(chorale001, slice).map(({ cadence }) => cadence.time),
  );
  expect(held).toEqual([[19], [19, 37]]);
});

test("a held cadence of the reading ranked first at the end is found among its cadences", () => {
  expect(finalCadenceOf(chorale001, chorale001.cadences.held![1]!)?.index).toBe(1);
});

test("a cadence of the reading ranked first at the end is first held after the slice that confirms it", () => {
  expect(firstHeldAfter(chorale001, chorale001.cadences.top[1]!)).toBe(50);
});

test("a cadence that was only found later was never first held", () => {
  const later = { ...chorale001.cadences.top[1]!, kind: "HC" };
  expect(firstHeldAfter(chorale001, later)).toBeUndefined();
});

test("a cadence held to the end was never given up", () => {
  expect(givenUpAfter(chorale001.cadences.held![0]!, listening.slices.length - 1)).toBeUndefined();
});

test("a cadence whose last run ends early was given up after it", () => {
  const cadence = { ...chorale001.cadences.held![0]!, moments: [[24, 30]] as [number, number][] };
  expect(givenUpAfter(cadence, 79)).toBe(30);
});

test("the playhead's last position is the end of the piece", () => {
  expect(timeOfPosition(listening, endPosition(listening))).toBe(63);
});

test("a step by bar goes to the next start of a measure", () => {
  expect(timeOfPosition(listening, barStep(listening, 51, 1))).toBe(43);
});

test("a step back by bar goes to the start of the measure before", () => {
  expect(timeOfPosition(listening, barStep(listening, 51, -1))).toBe(37);
});

const stops = [{ position: 2 }, { position: 9 }, { position: 5 }];

test("a step to a stop goes to the nearest one further on", () => {
  expect(nearestStop(stops, 2, 1)).toEqual({ position: 5 });
});

test("a step back to a stop goes to the nearest one before", () => {
  expect(nearestStop(stops, 9, -1)).toEqual({ position: 5 });
});

test("there is no stop to step to beyond the last one", () => {
  expect(nearestStop(stops, 9, 1)).toBeUndefined();
});

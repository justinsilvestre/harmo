import { expect, test } from "vitest";
import { analysis, offer, segment } from "../testing/documentBuilders";
import { laneContentsAt } from "./laneContentsAt";
import { neighbourSelection } from "./neighbourSelection";

const joint = [offer("G", "V"), offer("G", "iii")];
const lanes = laneContentsAt(
  analysis([segment(0, 2, "I"), segment(2, 4, "V", { offered: { beam_slice: 0, joint } })]),
  undefined,
);
const second = { kind: "reading", span: 1, offer: null } as const;

test("the left arrow moves to the span before", () => {
  expect(neighbourSelection(lanes, second, "left")).toEqual({
    kind: "reading",
    span: 0,
    offer: null,
  });
});

test("the right arrow stays put at the last span", () => {
  expect(neighbourSelection(lanes, second, "right")).toBeUndefined();
});

test("the down arrow moves to the other reading under the span", () => {
  expect(neighbourSelection(lanes, second, "down")).toEqual({ kind: "reading", span: 1, offer: 1 });
});

test("the up arrow moves from another reading back to the span's own", () => {
  expect(neighbourSelection(lanes, { kind: "reading", span: 1, offer: 1 }, "up")).toEqual(second);
});

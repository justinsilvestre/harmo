import { expect, test } from "vitest";
import { analysis, cadence, offeredMark, phraseEnding, segment } from "../testing/documentBuilders";
import { laneContentsAt } from "./laneContentsAt";
import { landmarksOf } from "./landmarks";

const open = { status: "Interpretive" } as const;
const lanes = laneContentsAt(
  analysis(
    [
      segment(0, 2, "I"),
      segment(2, 4, "IV", open),
      segment(4, 6, "V", open),
      segment(6, 8, "I"),
      segment(8, 10, "vi", open),
    ],
    {
      cadences: { top: [cadence(6, 4, open)], only_held_at_moment: [], only_in_top: [] },
      phrases: { top: [phraseEnding(7)], only_held_at_moment: [], only_in_top: [] },
    },
  ),
  undefined,
);
const times = (kind: Parameters<typeof landmarksOf>[1]) =>
  landmarksOf(lanes, kind).map((landmark) => landmark.time);

test("every chord of the reading ranked first at the end is a landmark where it begins", () => {
  expect(times("chord")).toEqual([0, 2, 4, 6, 8]);
});

test("a cadence is a landmark where it arrives", () => {
  expect(times("cadence")).toEqual([6]);
});

test("a cadence landmark selects its cadence", () => {
  expect(landmarksOf(lanes, "cadence")[0]?.selection).toEqual({ kind: "cadence", cadence: 0 });
});

test("a phrase is a landmark where it ends", () => {
  expect(times("phrase")).toEqual([7]);
});

test("open chords in a row make one landmark, beside each open cadence", () => {
  expect(times("open")).toEqual([2, 6, 8]);
});

test("a landmark of an open stretch selects its first chord", () => {
  expect(landmarksOf(lanes, "open")[0]?.selection).toEqual({
    kind: "reading",
    span: 1,
    offer: null,
  });
});

test("a cadence or phrase ending that only other readings offered hear is no landmark", () => {
  const offered = laneContentsAt(
    analysis([segment(0, 4, "I"), segment(4, 8, "V", open)], {
      cadences: {
        top: [],
        only_held_at_moment: [],
        only_in_top: [],
        offered: [offeredMark({ ...cadence(6, 4), kind: "HC" })],
      },
      phrases: {
        top: [],
        only_held_at_moment: [],
        only_in_top: [],
        offered: [offeredMark(phraseEnding(7))],
      },
    }),
    undefined,
  );
  for (const kind of ["cadence", "phrase", "open"] as const) {
    expect(landmarksOf(offered, kind).map((landmark) => landmark.time)).toEqual(
      kind === "open" ? [4] : [],
    );
  }
});

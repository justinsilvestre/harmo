import { expect, test } from "vitest";
import type { CadencePlace, Place, Status } from "../analysisDocument";
import { analysis, offeredMark } from "../testing/documentBuilders";
import { cadenceLane } from "./cadenceLane";
import { offeredBoxes } from "./offeredBoxes";
import { phraseLane } from "./phraseLane";

const halfCadence: CadencePlace = { kind: "HC", key: "G", slice: 3, time: 3, measure: "1" };
const ending: Place = { slice: 3, time: 3, measure: "1" };

/** A document whose readings offered hear a half cadence in G and a phrase ending at m. 1. */
function documentWith(status: Status) {
  const none = { top: [], only_held_at_moment: [], only_in_top: [] };
  return analysis([], {
    cadences: { ...none, offered: [offeredMark(halfCadence, { status })] },
    phrases: { ...none, offered: [offeredMark(ending, { status })] },
  });
}

test("a cadence that readings offered hear is labelled with the cadence itself, in its own look", () => {
  expect(cadenceLane(documentWith("Interpretive"), undefined).rows.flat()[0]).toMatchObject({
    label: "HC in G",
    look: "offered",
    selection: { kind: "offeredCadence", mark: 0 },
  });
});

test("a phrase ending that readings offered hear is labelled as an ending below the phrases", () => {
  expect(phraseLane(documentWith("Interpretive"), undefined).rows[1]![0]).toMatchObject({
    label: "end",
    look: "offered",
  });
});

test("a mark that not every reading offered there hears is open to interpretation", () => {
  expect(offeredBoxes(documentWith("Interpretive"), undefined).cadences[0]!.uncertain).toBe(true);
});

test("a mark that every reading offered there hears is not open to interpretation", () => {
  expect(offeredBoxes(documentWith("Determined"), undefined).cadences[0]!.uncertain).toBe(false);
});

test("the hover text of an open mark names the reading that hears it and says it is open", () => {
  expect(offeredBoxes(documentWith("Interpretive"), undefined).cadences[0]!.hint).toBe(
    "A half cadence in G at m. 1, heard by the reading offered there ranked second, V in G. Not every reading offered there hears it, so it is open to interpretation.",
  );
});

test("the hover text of a settled mark says that every reading offered there hears it", () => {
  expect(offeredBoxes(documentWith("Determined"), undefined).cadences[0]!.hint).toBe(
    "A half cadence in G at m. 1, heard by the reading offered there ranked second, V in G. Every reading offered there hears it.",
  );
});

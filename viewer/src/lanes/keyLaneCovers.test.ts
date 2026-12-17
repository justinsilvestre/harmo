import { describe, expect, test } from "vitest";
import type { AnalysisDocument } from "../analysisDocument";
import { listeningOf } from "../listening/listening";
import pieces from "../testing/keyLanePieces.json";
import { keyWords } from "../wording/keyWords";
import type { Heard } from "./heard";
import type { Lane, LaneBox } from "./lane";
import { laneContentsAt } from "./laneContentsAt";

/** The documents of a few pieces, each under the default search and the listener-state search (`npm run key-lane-pieces`). */
const documents = Object.entries(pieces as unknown as Record<string, AnalysisDocument>);

const laneOf = (lanes: Lane[], id: string) => lanes.find((lane) => lane.id === id)!.rows.flat();

/** The Roman numerals shown from a point of view whose key no box of the Key lane names over their chord. */
function keysMissing(document: AnalysisDocument, heard: Heard): string[] {
  const lanes = laneContentsAt(document, heard);
  const keyBoxes = laneOf(lanes, "key");
  return laneOf(lanes, "numerals").flatMap((numeral) => {
    const key = numeral.reading?.key;
    if (key === undefined) return [];
    const named = keyBoxes.some(
      (box) => box.start < numeral.end && numeral.start < box.end && box.keys?.includes(key),
    );
    return named ? [] : [`${numeral.label} at ${numeral.start}`];
  });
}

/** The boxes of the Key lane whose hover text does not name a key the box stands for. */
function keysUnsaid(boxes: LaneBox[]): string[] {
  return boxes.flatMap((box) =>
    (box.keys ?? [])
      .filter((key) => !box.hint.includes(keyWords(key)))
      .map((key) => `${box.label}: ${key}`),
  );
}

/** Every point of view of a document: the whole piece, and the listener after each slice. */
function viewsOf(document: AnalysisDocument): { name: string; heard: Heard }[] {
  const listening = listeningOf(document)!;
  return [
    { name: "whole piece", heard: undefined },
    ...listening.slices.map((_, slice) => ({
      name: `slice ${slice}`,
      heard: { listening, slice },
    })),
  ];
}

describe.each(documents)("%s", (_, document) => {
  test("at every moment, the Key lane names the key of every Roman numeral shown over its chord", () => {
    const missing = viewsOf(document).flatMap(({ name, heard }) =>
      keysMissing(document, heard).map((numeral) => `${name}: ${numeral}`),
    );
    expect(missing).toEqual([]);
  });

  test("every key a box of the Key lane stands for is named in its hover text", () => {
    const unsaid = viewsOf(document).flatMap(({ name, heard }) =>
      keysUnsaid(laneOf(laneContentsAt(document, heard), "key")).map((box) => `${name}: ${box}`),
    );
    expect(unsaid).toEqual([]);
  });
});

test("the pieces have Roman numerals in keys other than the key held, so the check is not empty", () => {
  const [, document] = documents.find(([name]) => name === "chorale001 listener")!;
  const listening = listeningOf(document)!;
  const numerals = laneOf(laneContentsAt(document, { listening, slice: 20 }), "numerals");
  expect(new Set(numerals.map((box) => box.reading?.key)).size).toBeGreaterThan(2);
});

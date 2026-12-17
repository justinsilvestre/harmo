import type { AnalysisDocument } from "../analysisDocument";
import { cadenceLane } from "./cadenceLane";
import { chordLane } from "./chordLane";
import type { Heard } from "./heard";
import { keyLane } from "./keyLane";
import type { Lane } from "./lane";
import { phraseLane } from "./phraseLane";
import { numeralLane, numeralStacks } from "./numeralLane";

/**
 * Returns the lanes for a point of view: the reading ranked first at the end of the whole piece,
 * or what the listener held after a slice, with nothing shown of the music not yet heard.
 */
export function laneContentsAt(document: AnalysisDocument, heard: Heard): Lane[] {
  const stacks = numeralStacks(document, heard);
  return [
    phraseLane(document, heard),
    cadenceLane(document, heard),
    keyLane(document, heard, stacks),
    chordLane(stacks),
    numeralLane(stacks),
  ];
}

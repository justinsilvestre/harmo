import type { AnalysisDocument, HeldSegment, OfferedHearer, Status } from "../analysisDocument";
import { offeredShownAt } from "../listening/offeredMarks";
import type { OfferedSelection } from "../selection";
import { capitalized } from "../wording/grammar";
import { keyWords } from "../wording/keyWords";
import {
  heardByWords,
  offeredCadenceWords,
  offeredStatusSentence,
  offeredKeyChangeWords,
  offeredTurnWords,
} from "../wording/offeredWords";
import { cadenceWords } from "../wording/readingWords";
import { turnLabel, turnLongLabel } from "../wording/tonicizationWords";
import { chordEndAt } from "./chordEndAt";
import type { Heard } from "./heard";
import type { LaneBox } from "./lane";
import { placeLabel } from "./placeLabel";

/**
 * The boxes of what the readings offered hear and the reading shown does not, beside those of the reading shown:
 * for the listener at a moment, only what is known by then.
 */
export interface OfferedBoxes {
  cadences: LaneBox[];
  endings: LaneBox[];
  /** Key changes and tonicizations, which the Key lane shows together. */
  keys: LaneBox[];
}

/** Builds the boxes of what the readings offered hear and the reading shown does not, from a point of view. */
export function offeredBoxes(document: AnalysisDocument, heard: Heard): OfferedBoxes {
  const shown = offeredShownAt(document, heard);
  const segments = heard ? (heard.listening.held[heard.slice] ?? []) : document.segments;
  const box = boxMaker(segments);
  return {
    cadences: shown.cadences.map((found) =>
      box(found, found.mark.time, {
        label: cadenceWords(found.mark),
        words: offeredCadenceWords(found.mark),
        selection: { kind: "offeredCadence", mark: found.index },
      }),
    ),
    endings: shown.endings.map((found) =>
      box(found, found.mark.time, {
        label: "end",
        words: "a phrase ending",
        selection: { kind: "offeredPhrase", mark: found.index },
      }),
    ),
    keys: [
      ...shown.keyChanges.map((found) =>
        box(found, found.mark.time, {
          label: found.mark.to,
          longLabel: keyWords(found.mark.to),
          keys: [found.mark.to],
          words: offeredKeyChangeWords(found.mark),
          selection: { kind: "offeredKeyChange", mark: found.index },
        }),
      ),
      ...shown.tonicizations.map((found) =>
        box(found, found.mark.start, {
          label: turnLabel(found.mark),
          longLabel: turnLongLabel(found.mark),
          words: offeredTurnWords(found.mark),
          selection: { kind: "offeredTonicization", mark: found.index },
          last: found.mark.last,
        }),
      ),
    ].sort((a, b) => a.start - b.start),
  };
}

/** What a box of an offered mark says and selects. */
interface OfferedLabel {
  label: string;
  longLabel?: string;
  /** The keys the mark names, for a mark of the Key lane. */
  keys?: string[];
  /** What the readings hear, to stand in a sentence. */
  words: string;
  selection: OfferedSelection;
  /** Where the last chord of a stretch begins, for a mark that covers several chords. */
  last?: number;
}

/** Returns a builder of the box of an offered mark, which covers the chord at its place in the reading shown. */
function boxMaker(segments: HeldSegment[]) {
  return (
    { mark }: { mark: { measure: string; heard_by: OfferedHearer[]; status: Status } },
    time: number,
    shown: OfferedLabel,
  ): LaneBox => ({
    start: time,
    end: Math.max(chordEndAt(segments, shown.last ?? time), time + 0.5),
    label: shown.label,
    longLabel: shown.longLabel,
    keepsWidth: true,
    hint: `${capitalized(shown.words)} at ${placeLabel(mark)}, ${heardByWords(mark.heard_by)}.${offeredStatusSentence(mark.status)}`,
    uncertain: mark.status === "Interpretive",
    texture: "plain",
    look: "offered",
    mark: time,
    selection: shown.selection,
    ...(shown.keys && { keys: shown.keys }),
  });
}

import type { AnalysisDocument } from "../analysisDocument";
import { type TempoMap, tempoMapOf } from "../audio/tempoMap";
import { besideExpert, expertLanes } from "../lanes/expertLane";
import type { Heard } from "../lanes/heard";
import type { Lane } from "../lanes/lane";
import { laneContentsAt } from "../lanes/laneContentsAt";
import { type Listening, listeningOf } from "../listening/listening";
import { type ScoreOutline, beatAt, measureAt, outlineEnd } from "../scoreOutline";
import type { MomentTables } from "../table/momentTable";
import type { ViewerInput } from "../viewerInput";
import { placeWords } from "../wording/placeWords";

/** What the viewer knows about the piece from the start, and never changes. */
export interface Piece {
  analysis: AnalysisDocument;
  outline?: ScoreOutline;
  /** The time at which the piece ends, in quarter notes from its start. */
  end: number;
  /** What the listener held as the piece went on, when the document tells it. */
  listening?: Listening;
  /** The lanes of the expert analyses with the marks where none of the readings harmo offers is the expert's. */
  expertLanes: Lane[];
  /** The lanes of the expert analyses alone, as they are shown beside what the listener holds at the playhead. */
  expertLabels: Lane[];
  /** The lanes of the reading ranked first at the end, with the expert lanes. */
  finalLanes: Lane[];
  spanDurations: number[];
  /** The tempos at which the score is played. */
  tempo: TempoMap;
  /** What became of the readings considered at each moment, compressed as the page carries it or read, if it is given. */
  tables?: MomentTables | string;
}

export function pieceOf({ analysis, expert, outline, tables }: ViewerInput): Piece {
  const beside = expert ? expertLanes(expert) : [];
  const finalLanes = besideExpert(laneContentsAt(analysis, undefined), beside);
  return {
    analysis,
    outline,
    end: Math.max(analysis.segments.at(-1)?.end ?? 0, outline ? outlineEnd(outline) : 0),
    listening: listeningOf(analysis),
    expertLanes: beside,
    expertLabels: expert ? expertLanes(expert, false) : [],
    finalLanes,
    spanDurations: analysis.segments.map((segment) => segment.end - segment.start),
    tempo: tempoMapOf(outline?.tempos ?? []),
    tables,
  };
}

/** Returns the lanes for a point of view, with the expert lanes. */
export function lanesAt(piece: Piece, heard: Heard): Lane[] {
  if (!heard) return piece.finalLanes;
  return besideExpert(laneContentsAt(piece.analysis, heard), piece.expertLabels);
}

/** Returns the measure number and beat of a time, when the score's outline is known. */
export function beatIn(piece: Piece, time: number): { measure: string; beat: number } | undefined {
  const measure = piece.outline && measureAt(piece.outline, time);
  return measure && { measure: measure.number, beat: beatAt(measure, time) };
}

/** Names a time in the piece by measure and beat. */
export function placeIn(piece: Piece, timed: { time: number; measure: string }): string {
  const measure = timed.measure || measureNear(piece.analysis, timed.time);
  return placeWords({ time: timed.time, measure }, piece.outline);
}

/** Returns the number of the measure in which the span sounding at a time begins. */
function measureNear(analysis: AnalysisDocument, time: number): string {
  const slice = analysis.slices?.findLast((candidate) => candidate.start <= time);
  const segment = analysis.segments.findLast((candidate) => candidate.start <= time);
  return slice?.measure ?? segment?.measure ?? "";
}

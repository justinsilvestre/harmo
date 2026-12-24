import type { AnalysisDocument } from "./analysisDocument";
import type { ExpertDocument } from "./expertDocument";
import type { DrawnScore } from "./score/drawScore";
import type { ScoreFile } from "./score/engraveScore";
import type { ScoreOutline } from "./scoreOutline";
import type { Selection } from "./selection";
import type { MomentTables } from "./table/momentTable";

/** What the viewer shows: an analysis document and, optionally, the score it analyses. */
export interface ViewerInput {
  analysis: AnalysisDocument;
  /** The piece's expert analyses, shown in lanes of their own beside the analysis. */
  expert?: ExpertDocument;
  /**
   * The measure layout of the score, for naming beats and for the ruler shown without a score,
   * and its notes and tempos, for playing it.
   */
  outline?: ScoreOutline;
  score?: ScoreFile;
  /** What became of the readings considered at each moment, as `harmo table --json` writes it, or that in gzip and base64. */
  tables?: MomentTables | string;
  /** The address of Verovio's script (verovio-toolkit-wasm.js). Without it the score is not drawn. */
  verovioUrl?: string;
}

export interface ViewerHandle {
  select(selection: Selection | null): void;
  /** Moves the playhead to the slice sounding at a time, in quarter notes from the start of the piece. */
  setPlayhead(time: number): void;
  /** Moves the playhead by a number of slices and returns its new position. */
  stepPlayhead(steps: number): number;
  /** Shows the reading ranked first at the end wherever the playhead stands, or what the listener held there. */
  showFinalReading(final: boolean): void;
  /**
   * Does what a key asks of the viewer, as when the key is pressed inside it.
   * A page that holds nothing but the viewer passes it the keys pressed while nothing has the focus.
   */
  handleKey(event: KeyboardEvent): void;
  /** Resolves when the score is drawn, or has failed to draw and the plain time axis stays. */
  ready: Promise<void>;
  /** The drawn score, for tests that check the alignment of the lanes. */
  drawnScore(): DrawnScore | undefined;
  /** The number of notes that playing has sounded so far, for tests. */
  soundedNotes(): number;
  destroy(): void;
}

import type { Detail } from "../analysisDocument";

const HINT_WORDS: Record<Detail["segmentation"], string> = {
  finer: "heard as a shorter chord within the chord of the main line",
  coarser: "heard as one longer chord that takes in the chord of the main line",
  other: "heard with the chord changes placed differently from the main line",
};

const SENTENCE_STARTS: Record<Detail["segmentation"], string> = {
  finer: "This reading hears a shorter chord within the chord of the main line",
  coarser: "This reading hears one longer chord that takes in the chord of the main line",
  other: "This reading places the chord changes differently from the main line",
};

/** Says in a few words, to follow a reading's name, how it divides the music differently from the main line. */
export function detailWords(detail: Detail): string {
  return HINT_WORDS[detail.segmentation] ?? "heard with the chords divided differently";
}

/**
 * Says in a sentence how a reading divides the music differently from the main line,
 * followed by the analysis's own account of the two chords.
 */
export function detailSentence(detail: Detail): string {
  const start =
    SENTENCE_STARTS[detail.segmentation] ??
    "This reading divides the music into chords differently from the main line";
  return `${start}: ${detail.role}.`;
}

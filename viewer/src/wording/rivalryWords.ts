import type { KeyRival, KeyStatus } from "../analysisDocument";
import { readingInKey } from "./readingWords";

type Rivalry = KeyRival["rivalry"];

/** Explains, in a sentence a student can follow, how the two readings of an open key relate. */
const RIVALRY_SENTENCES: Record<Rivalry, string> = {
  scope:
    "Both readings hear the same chord and differ over how far the music has gone: one hears a brief turn toward the other key (a tonicization), the other a real change of key (a modulation).",
  common_chord:
    "Both readings hear the same chord, and it belongs naturally to both keys (a common chord), so it can be heard in either key or as a pivot from one to the other.",
  same_chord:
    "Both readings hear the same chord, but each relates it to its own key in a different way.",
  different_chord:
    "The two readings hear different chords here, so they differ over the chord as well as the key.",
};

const RIVALRY_TITLES: Record<Rivalry, string> = {
  scope: "tonicization or modulation",
  common_chord: "a chord common to both keys",
  same_chord: "the same chord in both keys",
  different_chord: "a different chord in each key",
};

/** Names how the readings in two keys relate, as the title of the inspector's section on them. */
export function keyOpenTitle(rivalry: Rivalry): string {
  return `Two keys offered: ${RIVALRY_TITLES[rivalry] ?? "two readings"}`;
}

/**
 * Says which readings in two keys are offered, since when they have differed,
 * and how they relate: "The music here can be heard as I in G or as IV in D. …".
 */
export function keyOpenSentences(status: KeyStatus, rival: KeyRival): string {
  return [
    `Here harmo offers both ${readingInKey(status.leading_reading)} and ${readingInKey(rival.reading)}.`,
    rival.parted_measure
      ? `The two readings have gone separate ways since m. ${rival.parted_measure}.`
      : "",
    RIVALRY_SENTENCES[rival.rivalry] ?? "",
  ]
    .filter((sentence) => sentence !== "")
    .join(" ");
}

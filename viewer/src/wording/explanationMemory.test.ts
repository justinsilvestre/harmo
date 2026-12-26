import { expect, test } from "vitest";
import type { CadenceHeard, JointOffer, KeyConfirmation } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { memorySection } from "./explanationMemory";
import type { ExplanationInput } from "./explanationTypes";

/** An authentic cadence in G whose tonic arrived at m. 3, beat 1, each beat lasting a quarter note in 4/4. */
const inG: CadenceHeard = { kind: "authentic_cadence", key: "G", at: 8 };

/** An offer of a C chord at m. 4, beat 1, whose hypothesis held `held` since the opening. */
function heard(held: string, cadence: CadenceHeard, confirmed?: KeyConfirmation): JointOffer {
  return offer("C", "I", {
    reading: reading("C", "I", { root: "C" }),
    span: [12, 14],
    findings: [],
    remembered: { key: held, since: 0, home: "C", last_cadence: cadence, confirmed_by: confirmed },
  });
}

function sentencesOf(offered: JointOffer): string[] {
  const input: ExplanationInput = {
    offers: [offered],
    inspected: 0,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf: (slice) => String(Math.floor(slice / 4) + 1),
    timeOf: (slice) => slice,
  };
  return memorySection(input)?.sentences.map((sentence) => sentence.text) ?? [];
}

test("names the last cadence heard in another key", () => {
  expect(sentencesOf(heard("C", inG))).toContain(
    "The last cadence it heard was an authentic cadence in G major arriving on m. 3, beat 1.",
  );
});

test("leaves out the last cadence where it confirmed the key held", () => {
  const confirmed: KeyConfirmation = { kind: "authentic_cadence", at: 8 };
  expect(sentencesOf(heard("G", inG, confirmed))).toHaveLength(1);
});

/** The first sentence on an offer in G held since the opening, with the keys that the opening may have as given. */
function heldInG(opening_keys: string[]): string | undefined {
  const offered = heard("G", inG, { kind: "phrase_ending", at: 6 });
  const remembered = { ...offered.remembered!, opening_keys };
  return sentencesOf({ ...offered, remembered })[0];
}

test("says that the opening is open where other interpretations give it another key", () => {
  expect(heldInG(["G", "a"])).toBe(
    "Up to this chord, the opening may still be heard in G major or A minor; this reading hears it in G major.",
  );
});

test("names the main key where the reading has heard the opening in another", () => {
  expect(heldInG(["a"])).toBe(
    "Up to this chord, this reading has heard the music in G major since the opening, beside A minor, the main key on which the opening has settled.",
  );
});

test("says that the listener has held the only key the opening may have", () => {
  expect(heldInG(["G"])).toBe(
    "Up to this chord, the listener has held G major since the opening, confirmed by the phrase ending at the fermata on m. 2, beat 3.",
  );
});

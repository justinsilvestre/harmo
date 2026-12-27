import { expect, test } from "vitest";
import type { CadenceHeard, JointOffer, KeyConfirmation } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { type OfferedEvents, memorySection } from "./explanationMemory";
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

function sentencesOf(offered: JointOffer, cadences?: object[], phrases?: object[]): string[] {
  const input: ExplanationInput = {
    offers: [offered],
    inspected: 0,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf: (slice) => String(Math.floor(slice / 4) + 1),
    timeOf: (slice) => slice,
  };
  const events = {
    cadences: { top: [], offered: cadences },
    phrases: { top: [], offered: phrases },
  };
  return (
    memorySection(input, cadences && (events as unknown as OfferedEvents))?.sentences.map(
      (sentence) => sentence.text,
    ) ?? []
  );
}

test("names the last cadence heard in another key", () => {
  expect(sentencesOf(heard("C", inG))).toContain(
    "The last clear cadence before it was an authentic cadence in G major arriving on m. 3, beat 1.",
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
    "Up to this chord, the listener has held G major since the opening, confirmed by the phrase ending on m. 2, beat 3.",
  );
});

/** A cadence in `key` heard by the reading of rank `rank` where it arrives. */
const heardThere = (key: string, time: number, rank = 1, kind = "PAC") => ({
  kind,
  key,
  time,
  is_clear: kind === "PAC",
  heard_by: [{ rank }],
});

test("takes a cadence that the reading ranked first hears to confirm the key", () => {
  expect(sentencesOf(heard("C", inG), [heardThere("C", 4), heardThere("C", 8, 2)])).toEqual([
    "Up to this chord, the listener has held C major since the opening, confirmed by the authentic cadence arriving on m. 2, beat 1.",
  ]);
});

test("tells a cadence that only a less likely reading hears as no clear one", () => {
  expect(sentencesOf(heard("C", inG), [heardThere("C", 4, 2)])).toEqual([
    "Up to this chord, the listener has held C major since the opening, not yet confirmed by a clear authentic cadence, or by a phrase ending on its tonic or dominant, though a reading offered there hears an authentic cadence arriving on m. 2, beat 1.",
  ]);
});

test("names the last cadence offered before the chord, of any kind", () => {
  const cadences = [heardThere("a", 10, 1, "HC"), heardThere("C", 12)];
  expect(sentencesOf(heard("C", inG), cadences)).toEqual([
    "Up to this chord, the listener has held C major since the opening, not yet confirmed by a clear authentic cadence, or by a phrase ending on its tonic or dominant.",
    "The last clear cadence before it was a half cadence in A minor arriving on m. 3, beat 3.",
  ]);
});

test("names a later cadential six-four that went to its dominant", () => {
  const sixFour: CadenceHeard = { kind: "cadential_six_four", key: "C", at: 11 };
  expect(sentencesOf(heard("C", sixFour), [heardThere("a", 4)])).toContain(
    "The last sign of a cadence before it was a cadential six-four in C major that resolved to V on m. 3, beat 4.",
  );
});

test("takes a phrase that the reading ranked first hears end on the dominant to confirm the key", () => {
  const ending = (figure: string, time: number) => ({
    time,
    heard_by: [{ rank: 1, key: "C", figure }],
  });
  const phrases = [ending("V", 6), ending("IV", 8)];
  expect(sentencesOf(heard("C", inG), [heardThere("C", 4, 2)], phrases)[0]).toBe(
    "Up to this chord, the listener has held C major since the opening, confirmed by the phrase ending on m. 2, beat 3.",
  );
});

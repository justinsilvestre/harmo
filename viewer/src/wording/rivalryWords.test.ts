import { expect, test } from "vitest";
import type { KeyRival, KeyStatus } from "../analysisDocument";
import { reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import { keyOpenSentences, keyOpenTitle } from "./rivalryWords";

type Rivalry = KeyRival["rivalry"];

const OPENING =
  "Here harmo offers both V/V in C and V in G. The two readings have gone separate ways since m. 5.";

const SENTENCES: [Rivalry, string][] = [
  [
    "scope",
    `${OPENING} Both readings hear the same chord and differ over how far the music has gone: one hears a brief turn toward the other key (a tonicization), the other a real change of key (a modulation).`,
  ],
  [
    "common_chord",
    `${OPENING} Both readings hear the same chord, and it belongs naturally to both keys (a common chord), so it can be heard in either key or as a pivot from one to the other.`,
  ],
  [
    "same_chord",
    `${OPENING} Both readings hear the same chord, but each relates it to its own key in a different way.`,
  ],
  [
    "different_chord",
    `${OPENING} The two readings hear different chords here, so they differ over the chord as well as the key.`,
  ],
];

const TITLES: [Rivalry, string][] = [
  ["scope", "Two keys offered: tonicization or modulation"],
  ["common_chord", "Two keys offered: a chord common to both keys"],
  ["same_chord", "Two keys offered: the same chord in both keys"],
  ["different_chord", "Two keys offered: a different chord in each key"],
];

function rivalOf(rivalry: Rivalry): [KeyStatus, KeyRival] {
  const rival: KeyRival = {
    key: "G",
    reading: reading("G", "V"),
    rivalry,
    parted: 12,
    parted_measure: "5",
  };
  const status = { open: true, leading_key: "C", leading_reading: reading("C", "V/V"), rival };
  return [status, rival];
}

test.each(SENTENCES)(
  "an open key of the %s kind is explained in full sentences",
  (rivalry, text) => {
    expect(keyOpenSentences(...rivalOf(rivalry))).toBe(text);
  },
);

test.each(SENTENCES)("the sentences on an open key of the %s kind are well formed", (rivalry) => {
  expect(sentenceFaults(keyOpenSentences(...rivalOf(rivalry)))).toEqual([]);
});

test.each(TITLES)("an open key of the %s kind has a title that names it", (rivalry, title) => {
  expect(keyOpenTitle(rivalry)).toBe(title);
});

test("an open key without a measure where the readings parted leaves that sentence out", () => {
  const [status, rival] = rivalOf("different_chord");
  const unparted = { ...rival, parted: null, parted_measure: null };
  expect(keyOpenSentences(status, unparted)).toBe(
    "Here harmo offers both V/V in C and V in G. The two readings hear different chords here, so they differ over the chord as well as the key.",
  );
});

import { expect, test } from "vitest";
import type { ChordOffer } from "../analysisDocument";
import { reading } from "../testing/documentBuilders";
import { sentenceFaults } from "../testing/sentenceFaults";
import {
  BEAT_FIGURE_MEANING,
  ARPEGGIATED_BASS_MEANING,
  BASS_AT_MOMENT_MEANING,
  ROOTLESS_MEANING,
  SUBDOMINANT_SIXTH_MEANING,
  WITHOUT_SEVENTH_MEANING,
  beatFigureHint,
  beatFigureSentence,
} from "./beatFigureWords";

/** A tonic harmony in G whose bass at the beat is D and which has a seventh there. */
const figure: ChordOffer = {
  chord: "Gmaj7",
  inversion: 2,
  heard_at_beat: true,
  heard_as: reading("G", "I43", { chord: "Gmaj7", root: "G", quality: "MM7", inversion: 2 }),
  held_by: reading("G", "I64", { chord: "GM", root: "G", quality: "M", inversion: 2 }),
};

test("the hover text of a figure heard at the beat names it and the reading that holds its harmony", () => {
  expect(beatFigureHint(figure)).toBe(
    "I43 in G: the figure heard at this beat inside I64 in G, from the bass note and the seventh sounding now",
  );
});

test("a figure without its own reading is named by the reading that holds its harmony", () => {
  expect(beatFigureHint({ ...figure, heard_as: undefined })).toMatch(/^I64 in G:/);
});

/** A dominant seventh in C over D, whose root is silent, named as the leading-tone triad. */
const rootless: ChordOffer = {
  chord: "Bo",
  inversion: 1,
  heard_at_beat: false,
  rootless: true,
  heard_as: reading("C", "viio6", { chord: "Bo", root: "B", quality: "o", inversion: 1 }),
  held_by: reading("C", "V43", { chord: "G7", root: "G", quality: "Mm7", inversion: 2 }),
};

test("the hover text of another spelling of the dominant names it and the reading it renames", () => {
  expect(beatFigureHint(rootless)).toBe(
    "viio6 in C: V43 in C named the other way, since the root of the dominant does not sound now",
  );
});

/** A subdominant in C over F whose fifth is silent, with D sounding, offered as the supertonic over F. */
const sixth: ChordOffer = {
  chord: "Dm",
  inversion: 1,
  heard_at_beat: false,
  subdominant_sixth: true,
  heard_as: reading("C", "ii6", { chord: "Dm", root: "D", quality: "m", inversion: 1 }),
  held_by: reading("C", "IV", { chord: "FM", root: "F", quality: "M", inversion: 0 }),
};

test("the hover text of the supertonic over the subdominant's bass names it and the reading it comes from", () => {
  expect(beatFigureHint(sixth)).toBe(
    "ii6 in C: the sixth above the bass of IV in C sounds now in place of its fifth",
  );
});

/** A dominant seventh in C over B whose seventh is silent, offered as its triad. */
const triad: ChordOffer = {
  chord: "GM",
  inversion: 1,
  heard_at_beat: false,
  without_seventh: true,
  heard_as: reading("C", "V6", { chord: "GM", root: "G", quality: "M", inversion: 1 }),
  held_by: reading("C", "V65", { chord: "G7", root: "G", quality: "Mm7", inversion: 1 }),
};

test("the hover text of a triad without its seventh names it and the reading it comes from", () => {
  expect(beatFigureHint(triad)).toBe(
    "V6 in C: V65 in C without its seventh, which does not sound now",
  );
});

/** A tonic in F over its root, offered with its third in the bass, which the bass arpeggiates. */
const arpeggio: ChordOffer = {
  chord: "FM",
  inversion: 1,
  heard_at_beat: false,
  arpeggiated_bass: true,
  heard_as: reading("F", "I6", { chord: "FM", root: "F", quality: "M", inversion: 1 }),
  held_by: reading("F", "I", { chord: "FM", root: "F", quality: "M", inversion: 0 }),
};

test("the hover text of a chord over the other note of an arpeggiated bass names it and its reading", () => {
  expect(beatFigureHint(arpeggio)).toBe(
    "I6 in F: I in F over the other note of its arpeggiated bass",
  );
});

/** A dominant seventh in C over its root, offered over its third, to which the bass has moved within the beat. */
const momentBass: ChordOffer = {
  chord: "G7",
  inversion: 1,
  heard_at_beat: false,
  bass_at_moment: true,
  heard_as: reading("C", "V65", { chord: "G7", root: "G", quality: "Mm7", inversion: 1 }),
  held_by: reading("C", "V7", { chord: "G7", root: "G", quality: "Mm7", inversion: 0 }),
};

test("the hover text of a chord over the bass sounding at the moment names it and its reading", () => {
  expect(beatFigureHint(momentBass)).toBe(
    "V65 in C: V7 in C over the bass it has reached at this moment",
  );
});

test.each([
  ["what the figure heard at the beat is", BEAT_FIGURE_MEANING],
  ["how a figure heard at the beat relates to its harmony", beatFigureSentence(figure)],
  ["why the dominant has two names", ROOTLESS_MEANING],
  ["how another spelling of the dominant relates to its reading", beatFigureSentence(rootless)],
  ["why the supertonic is offered over the subdominant's bass", SUBDOMINANT_SIXTH_MEANING],
  [
    "how the supertonic over the subdominant's bass relates to its reading",
    beatFigureSentence(sixth),
  ],
  ["why a chord is offered without its seventh", WITHOUT_SEVENTH_MEANING],
  ["why a chord is offered over another bass", ARPEGGIATED_BASS_MEANING],
  ["how a chord over an arpeggiated bass relates to its reading", beatFigureSentence(arpeggio)],
  ["how a triad without its seventh relates to its reading", beatFigureSentence(triad)],
  ["why a chord is offered over the bass sounding now", BASS_AT_MOMENT_MEANING],
  ["how a chord over the bass sounding now relates to its reading", beatFigureSentence(momentBass)],
])("%s is well formed", (_, said) => {
  expect(sentenceFaults(said)).toEqual([]);
});

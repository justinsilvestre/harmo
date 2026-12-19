import { expect, test } from "vitest";
import type { ChordOffer, Reading } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import { beatFigures, keepsOpen, offerHint } from "./numeralStack";

/** A figure heard at the beat among the chords offered, written as the given reading. */
const beat = (heardAs: Reading): ChordOffer => ({
  chord: "D",
  inversion: 1,
  heard_at_beat: true,
  heard_as: heardAs,
  held_by: reading("G", "V"),
});

test("a reading recalled from those offered at the time does not keep a chord open", () => {
  expect(keepsOpen(offer("D", "I", { recalled: true }))).toBe(false);
});

test("a figure heard at the beat that the Roman-numeral readings already give is not listed again", () => {
  const joint = [offer("G", "V"), offer("G", "V6", { heard_at_beat: true })];
  expect(beatFigures({ beam_slice: 0, joint, chords: [beat(reading("G", "V6"))] })).toEqual([]);
});

test("the hover text of a reading offered over the bass sounding at the moment says so", () => {
  const moment = offer("C", "V65", { bass_at_moment: true });
  expect(offerHint(moment)).toBe("V65 in C, over the bass it has reached at this moment");
});

import { expect, test } from "vitest";
import type { RevisionRule } from "../analysisDocument";
import { offer, reading } from "../testing/documentBuilders";
import type { ExplanationInput } from "./explanationTypes";
import {
  type NeverHeld,
  type Unoffered,
  type UnofferedContext,
  unofferedSection,
  withForced,
} from "./explanationUnoffered";

const FIRST = reading("C", "I", { root: "C" });
const HELD = offer("a", "III", 2.4, { reading: reading("a", "III", { root: "C" }) });

function inputOf(): ExplanationInput {
  return {
    offers: [offer("C", "I", 0, { reading: FIRST }), HELD],
    inspected: 1,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf: (slice) => String(Math.floor(slice / 4) + 1),
  };
}

const CONTEXT: UnofferedContext = {
  name: "III in a",
  margin: 1.75,
  count: 4,
  place: (time, measure) => `m. ${measure}, beat ${1 + (time % 4)}`,
  summary: (rule) =>
    rule === "chord.strong_beat" ? "Prefer chord changes on strong beats. More." : undefined,
};

function share(rule: string, amount: number): RevisionRule {
  return { rule, amount, to: [], from: [] };
}

function held(rules: RevisionRule[], extra: Partial<Unoffered> = {}): Unoffered {
  return {
    status: "held",
    left_out_by: "margin",
    offer: HELD,
    first: FIRST,
    rank: 3,
    gap: 2.4,
    rules,
    ...extra,
  };
}

function texts(unoffered: Unoffered): string[] {
  return unofferedSection(inputOf(), unoffered, CONTEXT).sentences.map((s) => s.text);
}

test("a held reading says where it stands and that it lies beyond the margin where the notes state no chord", () => {
  expect(texts(held([]))[0]).toBe(
    "Heard as III in a, the chord stands third among the readings held, 2.40 below I in C. The notes here state no chord, and then only readings within 1.75 of the first are offered.",
  );
});

test("a held reading whose chord the notes do not support says so", () => {
  expect(texts(held([], { left_out_by: "evidence" }))[0]).toContain(
    "The notes heard do not support its chord",
  );
});

test("a dropped reading says where the search let it go and why", () => {
  const dropped = { time: 8, measure: "3", cause: "beam_width", score_gap: 3.1 };
  expect(texts(held([], { status: "dropped", dropped }))[0]).toContain(
    "until m. 3, beat 1, where it fell 3.10 below the best interpretation and was dropped: the search keeps only so many interpretations",
  );
});

function neverHeld(never: Partial<NeverHeld>, extra: Partial<Unoffered> = {}): Unoffered {
  const base = { cut_at_proposal: false, chord_keys: [] };
  return { status: "never_held", rules: [], never_held: { ...base, ...never }, ...extra };
}

test("a reading the search never proposed says so, with the keys that hear its chord", () => {
  expect(texts(neverHeld({ chord_keys: ["C", "e"] }))[0]).toContain(
    "The search never proposed it here. The interpretations held hear the same chord in C major and E minor.",
  );
});

test("a reading the limit on new readings left out says so", () => {
  expect(texts(neverHeld({ cut_at_proposal: true }))[0]).toContain(
    "more new readings were proposed at once than it considers",
  );
});

test("a reading that the interpretation ranked first may not open says which key it holds", () => {
  const ruled_out = { rule: "key.entry", kind: "not_entered", key: "E", held: "C", by_all: false };
  expect(texts(neverHeld({ ruled_out }))[0]).toContain(
    "The interpretation ranked first just before it holds C major, and may not hear the chord in E major",
  );
});

test("a reading that no interpretation may open is not said to be left unproposed", () => {
  const ruled_out = { rule: "key.entry", kind: "not_entered", key: "E", held: "C", by_all: true };
  expect(texts(neverHeld({ ruled_out }))[0]).not.toContain("never proposed");
});

test("a reading dropped as it was proposed gives its rank, gap and why", () => {
  const proposed = { time: 8, measure: "3", cause: "beam_width", rank: 41, gap: 1.45 };
  expect(texts(neverHeld({ proposed }))[0]).toContain(
    "proposed it at m. 3, beat 1, but it ranked 41st among the interpretations competing there, 1.45 below the best",
  );
});

test("a reading kept by a second search gives the reasons of that search", () => {
  const proposed = { time: 8, measure: "3", cause: "beam_width", rank: 41, gap: 1.45 };
  const forced = held([share("chord.strong_beat", 0.5)]);
  const unoffered = withForced(neverHeld({ proposed, forced }));
  expect(texts(unoffered)[1]).toBe(
    "The rule “Prefer chord changes on strong beats” favours I in C (by 0.50).",
  );
});

test("a reading held earlier whose holders heard the chord otherwise says how", () => {
  const unoffered = neverHeld(
    { last_held: { time: 8, measure: "3" }, then_heard_as: reading("C", "V2") },
    { rank: 3, gap: 1.17, first: FIRST },
  );
  expect(texts(unoffered)[0]).toContain("hear the chord as V⁴₂ in C instead");
});

test("a rule without worded findings is given by its summary's first sentence", () => {
  expect(texts(held([share("chord.strong_beat", 0.5)]))[1]).toBe(
    "The rule “Prefer chord changes on strong beats” favours I in C (by 0.50).",
  );
});

test("the rules on the reading's own side are given once, after those against it", () => {
  expect(texts(held([share("chord.strong_beat", -0.25)]))[1]).toBe(
    "On its side, the rule “Prefer chord changes on strong beats” favours III in a (by 0.25).",
  );
});

test("reasons beyond the first two are folded", () => {
  const rules = ["a", "b", "c"].map((name) => share(`x.${name}`, 1));
  const section = unofferedSection(inputOf(), held(rules), CONTEXT);
  expect(section.sentences.filter((s) => s.more).length).toBe(1);
});

function merged(rules: RevisionRule[]): Unoffered {
  const dropped = { time: 8, measure: "3", cause: "beam_margin", score_gap: 7.9 };
  const opened = reading("C", "ii", { root: "D" });
  const merge = { time: 8, measure: "3", opened, after: FIRST, gap: 2.05, rules };
  return held([share("chord.strong_beat", 0.05)], { status: "dropped", dropped, merge });
}

test("a reading dropped where a new chord followed another interpretation says so", () => {
  expect(texts(merged([]))[0]).toContain(
    "where a new chord begins, heard as ii in C. Just before, it stood third among the readings held",
  );
});

test("a reading dropped where a new chord followed another interpretation gives the lead-in gap", () => {
  expect(texts(merged([]))[0]).toContain(
    "Here the new chord follows the interpretation that hears this moment as I in C, which leads into it 2.05 better than the one that hears it as III in a.",
  );
});

test("a reading dropped where a new chord followed another interpretation gives the lead-in's rules", () => {
  expect(texts(merged([share("chord.strong_beat", 1)]))[1]).toBe(
    "The rule “Prefer chord changes on strong beats” favours I in C (by 1.00).",
  );
});

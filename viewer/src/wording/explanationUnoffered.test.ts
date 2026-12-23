import { expect, test } from "vitest";
import { reading } from "../testing/documentBuilders";
import type { ExplanationInput } from "./explanationTypes";
import {
  type NeverHeld,
  type Unoffered,
  type UnofferedContext,
  unofferedSection,
} from "./explanationUnoffered";

function inputOf(): ExplanationInput {
  return {
    offers: [],
    inspected: 0,
    beatOf: (time) => ({ measure: String(Math.floor(time / 4) + 1), beat: 1 + (time % 4) }),
    measureOf: (slice) => String(Math.floor(slice / 4) + 1),
  };
}

const CONTEXT: UnofferedContext = {
  name: "III in a",
  count: 4,
  place: (time, measure) => `m. ${measure}, beat ${1 + (time % 4)}`,
};

function held(extra: Partial<Unoffered> = {}): Unoffered {
  return { status: "held", left_out_by: "count", ...extra };
}

function texts(unoffered: Unoffered): string[] {
  return unofferedSection(inputOf(), unoffered, CONTEXT).sentences.map((s) => s.text);
}

test("a held reading left out for want of room says how many places the list has", () => {
  expect(texts(held())[0]).toBe(
    "Heard as III in a, the chord is held but not offered. The 4 places of the list are taken by other readings.",
  );
});

test("a held reading whose chord the notes do not support says so", () => {
  expect(texts(held({ left_out_by: "evidence" }))[0]).toContain(
    "The notes heard do not support its chord",
  );
});

test("a held inversion that only a note of a broken chord makes says so", () => {
  expect(texts(held({ left_out_by: "figure" }))[0]).toContain("only one note of a broken chord");
});

test("a dropped reading says where the listener let it go", () => {
  const dropped = { time: 8, measure: "3" };
  expect(texts(held({ status: "dropped", dropped }))[0]).toBe(
    "The listener held III in a for this moment until m. 3, beat 1, where it was dropped.",
  );
});

function neverHeld(never: Partial<NeverHeld>, extra: Partial<Unoffered> = {}): Unoffered {
  const base = { cut_at_proposal: false, chord_keys: [] };
  return { status: "never_held", never_held: { ...base, ...never }, ...extra };
}

test("a reading no interpretation opened says so, with the keys that hear its chord", () => {
  expect(texts(neverHeld({ chord_keys: ["C", "e"] }))[0]).toContain(
    "No interpretation opened it here. The interpretations held hear the same chord in C major and E minor.",
  );
});

test("a reading the limit on new readings left out says so", () => {
  expect(texts(neverHeld({ cut_at_proposal: true }))[0]).toContain(
    "More new readings were proposed at once than the listener considers",
  );
});

test("a reading that the interpretation held just before may not open says which key it holds", () => {
  const ruled_out = { rule: "key.entry", kind: "not_entered", key: "E", held: "C", by_all: false };
  expect(texts(neverHeld({ ruled_out }))[0]).toContain(
    "The interpretation held just before it holds C major, and may not hear the chord in E major",
  );
});

test("a reading that no interpretation may open is not said to be left unopened", () => {
  const ruled_out = { rule: "key.entry", kind: "not_entered", key: "E", held: "C", by_all: true };
  expect(texts(neverHeld({ ruled_out }))[0]).not.toContain("opened it");
});

test("a reading held earlier whose holders heard the chord otherwise says how", () => {
  const unoffered = neverHeld({
    last_held: { time: 8, measure: "3" },
    then_heard_as: reading("C", "V2"),
  });
  expect(texts(unoffered)[0]).toContain("hear the chord as V⁴₂ in C instead");
});

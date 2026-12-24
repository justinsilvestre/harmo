import { expect, test } from "vitest";
import {
  type Judged,
  type MomentTables,
  judgedWords,
  notesOf,
  readMomentTables,
  reasonAt,
} from "./momentTable";

const tables: MomentTables = {
  steps: [
    { id: "suggested", name: "Suggested", asks: "" },
    { id: "borne_out", name: "Borne out", asks: "" },
  ],
  lag: 8,
  readings: [{ key: "A", figure: "ii7", chord: "Bmm7", notes: "B D F# A" }],
  notes: [{ name: "B2", onset: 13 }],
  sources: [],
  reasons: [
    { step: 0, stops: false, rule: "chord.propose_templates", short: "yes", says: "", slice: 0 },
    {
      step: 1,
      stops: true,
      rule: "pool",
      short: "D does not sound",
      says: "",
      slice: 0,
      notes: [0],
    },
  ],
  moments: [{ slice: 0, until: 1, rows: [{ reading: 0, reasons: [0, 1] }], others: 2 }],
};
const row = tables.moments[0]!.rows[0]!;

test("tables written in gzip and base64 are read as they were", async () => {
  const packed = new Blob([JSON.stringify(tables)])
    .stream()
    .pipeThrough(new CompressionStream("gzip"));
  const bytes = new Uint8Array(await new Response(packed).arrayBuffer());
  const written = btoa(String.fromCharCode(...bytes));
  expect(await readMomentTables(written)).toEqual(tables);
});

test("the reason of a row at a step is the one that the step gave", () => {
  expect(reasonAt(tables, row, 1)?.short).toBe("D does not sound");
});

test("a row has no reason at a step that it did not reach", () => {
  expect(reasonAt(tables, { reading: 0, reasons: [0] }, 1)).toBeUndefined();
});

test("a reason names its notes by their places in the list", () => {
  expect(notesOf(tables, tables.reasons[1]!)).toEqual([{ name: "B2", onset: 13 }]);
});

test("a reading that one of two judges found wrong says so", () => {
  const judgement = (verdict: string) => ({ verdict, reason: "", by: "" });
  const judged: Judged = {
    time: 13,
    subject: "reading",
    named: "A: ii7",
    judgements: [judgement("wrong"), judgement("plausible")],
  };
  expect(judgedWords(judged)).toBe("judged wrong by 1 of 2");
});

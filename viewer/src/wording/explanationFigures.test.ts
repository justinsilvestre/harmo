import { expect, test } from "vitest";
import type { FoundNote, RuleFinding } from "../analysisDocument";
import { reading } from "../testing/documentBuilders";
import { noteFigure, oneFindingEachNote } from "./explanationFigures";
import type { Located } from "./explanationTypes";

function note(name: string, midi: number, role: string): FoundNote {
  return { slice: 0, name, midi, onset: 0, part: 0, melody: false, role };
}

function finding(notes: FoundNote[], slice = 0): RuleFinding {
  const conditions = [{ name: "arrival_figure", bears: "for" as const }];
  return {
    rule: "chord.ornamental_dissonance",
    kind: "nonchord_tone",
    slice,
    found_notes: notes,
    conditions,
    raw: 1,
    weighted: 1,
  };
}

function located(found: RuleFinding): Located {
  return {
    finding: found,
    source: { kind: "finding", offer: 0, finding: found.slice ?? 0 },
    reading: reading("C", "I"),
  };
}

test("a figure whose target is not found names no target", () => {
  expect(noteFigure(finding([note("Eb4", 63, "nonchord")])).words).toBe(
    "leans on the new bass and resolves by step",
  );
});

function namedFinding(notes: FoundNote[], condition: string): RuleFinding {
  const bears = condition === "no_kind" ? ("against" as const) : ("for" as const);
  return { ...finding(notes), conditions: [{ name: condition, bears }] };
}

test("a note the engine names as a passing note is described as one", () => {
  const notes = [note("D4", 62, "nonchord"), note("E4", 64, "step_to")];
  expect(noteFigure(namedFinding(notes, "passing_tone")).words).toBe(
    "is a passing note, moving on by step in the same direction to E",
  );
});

test("a note of no kind is said to be none of the usual decorating notes", () => {
  const notes = [note("D4", 62, "nonchord"), note("A4", 69, "moves_to")];
  expect(noteFigure(namedFinding(notes, "no_kind")).words).toBe(
    "leaps up to A, which makes it none of the usual kinds of decorating note",
  );
});

test("a note found in several slices keeps the finding that names its target", () => {
  const bare = located(finding([note("Eb4", 63, "nonchord")], 0));
  const aimed = located(finding([note("Eb4", 63, "nonchord"), note("D4", 62, "step_to")], 1));
  expect(oneFindingEachNote([bare, aimed])).toEqual([aimed]);
});

import { expect, test } from "vitest";
import { withOpenNote, withoutOpenNote } from "./openNote";

test("a hover text that ends a sentence gets the note as a sentence of its own", () => {
  expect(
    withOpenNote(
      "V in C, m. 4. Revised at m. 6: the reading ranked first at the end here is I in G.",
      "readings",
    ),
  ).toBe(
    "V in C, m. 4. Revised at m. 6: the reading ranked first at the end here is I in G. Open to interpretation: other readings are offered here.",
  );
});

test("a hover text that names a label gets the note in brackets", () => {
  expect(withOpenNote("I in G, m. 4", "chords")).toBe(
    "I in G, m. 4 (open to interpretation: other chords are offered here)",
  );
});

test.each(["V in C, m. 4.", "I in G, m. 4"])("the note comes off %j as it went on", (hint) => {
  expect(withoutOpenNote(withOpenNote(hint, "readings"), "readings")).toBe(hint);
});

import { expect, test } from "vitest";
import type { FoundNote, RuleFinding } from "../analysisDocument";
import moments from "../testing/explanationMoments.json";
import { inputFor, momentsOf } from "../testing/explanationMoments";
import { sentenceFaults } from "../testing/sentenceFaults";
import { explanation } from "./explanation";
import { nonchordKind } from "./nonchordKind";
import { readingDescription } from "./readingDescription";

const { catalog: CATALOG, moments: MOMENTS } = momentsOf(
  moments as unknown as Record<string, unknown>,
);

/** Words that belong to the tool, not to a guide to the music. */
const TOOL_WORDS = /listener|interpretation|the search|ranked|offered|score gap|--|\brule\b/i;

function textsOf(name: string): string[] {
  const moment = MOMENTS[name]!;
  return explanation(inputFor(moment, CATALOG)).flatMap((section) =>
    section.sentences.flatMap((s) => [s.text, s.why?.text ?? ""]),
  );
}

for (const name of Object.keys(MOMENTS)) {
  test(`the guide to ${name} speaks of the music, not of the tool`, () => {
    expect(textsOf(name).filter((text) => TOOL_WORDS.test(text))).toEqual([]);
  });

  test(`the guide to ${name} is written in well-formed sentences`, () => {
    const masked = (text: string) =>
      text.replace(/\b[A-G][♯♭]?\d?(?=[\s,.;:)/–]|$)/g, (note) =>
        "AEF".includes(note.charAt(0)) ? "Ex" : "Zed",
      );
    const faulty = textsOf(name)
      .filter(Boolean)
      .flatMap((text) => sentenceFaults(masked(text)).map((fault) => `${fault}: ${text}`));
    expect(faulty).toEqual([]);
  });
}

test("the guide gives the chord, the key so far and one other hearing", () => {
  const titles = explanation(inputFor(MOMENTS.pivot!, CATALOG)).map((s) => s.title);
  expect(titles).toEqual(["The chord", "The key so far", "Another hearing"]);
});

test("the guide says how long the music has been in its key", () => {
  const texts = textsOf("pivot");
  expect(texts).toContain(
    "The music has been in C major since m. 9, beat 2, after A minor, the home key, though no cadence or phrase ending has yet confirmed it.",
  );
});

test("another hearing argues from each rule's share where a comparison is given", () => {
  const moment = MOMENTS.pivot!;
  const input = inputFor(moment, CATALOG);
  const rival = moment.offers.find((_, index) => index !== moment.inspected)!;
  const shares = [{ rule: "function.rare_mediant", amount: 1, to: [], from: [] }];
  const texts = explanation({ ...input, rival: { offer: rival, rules: shares } })
    .find((s) => s.title === "Another hearing")!
    .sentences.map((s) => s.text);
  expect(texts[1]).toBe(
    "Against it, the triad on the third degree, iii, is the least often used triad of A minor.",
  );
});

function note(name: string, midi: number, onset: number, role: string): FoundNote {
  return { slice: 0, name, midi, onset, part: 0, melody: false, role };
}

function finding(notes: FoundNote[], accented = false): RuleFinding {
  const conditions = accented ? [{ name: "accented", bears: "against" as const }] : [];
  return {
    rule: "chord.ornamental_dissonance",
    kind: "nonchord_tone",
    found_notes: notes,
    conditions,
    raw: 0,
    weighted: 0,
  };
}

/** Beats in 4/4 from time 0: the downbeat is strongest, then the other beats, then the off-beats. */
const strength = (time: number) => (time % 4 === 0 ? 3 : time % 1 === 0 ? 2 : 1);

test("a note between two steps in one direction is a passing tone", () => {
  const passing = finding(
    [
      note("E3", 52, 2, "nonchord"),
      note("F3", 53, 1, "comes_from"),
      note("D3", 50, 2.5, "resolves_to"),
    ],
    true,
  );
  expect(nonchordKind(passing, 1, strength).kind).toBe("accented passing tone");
});

test("a note that steps away and back is a neighbour tone", () => {
  const neighbour = finding([
    note("C4", 60, 1.5, "nonchord"),
    note("D4", 62, 1, "comes_from"),
    note("D4", 62, 2, "resolves_to"),
  ]);
  expect(nonchordKind(neighbour, 1, strength).kind).toBe("lower neighbour tone");
});

test("a note struck again on the downbeat that rises by step is a retardation", () => {
  const retardation = finding([
    note("G#5", 80, 4, "nonchord"),
    note("G#5", 80, 3.5, "comes_from"),
    note("A5", 81, 6, "resolves_to"),
  ]);
  expect(nonchordKind(retardation, 4, strength).kind).toBe("retardation");
});

test("a note held into the downbeat that falls by step is a suspension", () => {
  const suspension = finding([
    note("F4", 65, 3, "nonchord"),
    note("F4", 65, 3, "comes_from"),
    note("E4", 64, 5, "resolves_to"),
  ]);
  expect(nonchordKind(suspension, 4, strength).kind).toBe("suspension");
});

test("an off-beat note reached by leap is named by its motion alone", () => {
  const plain = finding([
    note("G#3", 56, 3.5, "nonchord"),
    note("C#4", 61, 3, "comes_from"),
    note("A3", 57, 4, "resolves_to"),
  ]);
  const named = nonchordKind(plain, 3.5, strength);
  expect([named.kind, named.motion]).toEqual([undefined, "rises by step to A"]);
});

test("a reading is described by its chord, then its role in the key", () => {
  const reading = { key: "d", figure: "i64", chord: "Dm", root: "D", quality: "m", inversion: 2 };
  expect(readingDescription(reading)).toBe(
    "the D minor chord in second inversion, with A in the bass, the tonic of D minor",
  );
});

test("a reading on a degree without a name is placed on its degree", () => {
  const reading = { key: "F", figure: "vi", chord: "Dm", root: "D", quality: "m", inversion: 0 };
  expect(readingDescription(reading)).toBe("the D minor chord, on the sixth degree of F major");
});

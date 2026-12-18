import { expect, test } from "vitest";
import type { JointOffer } from "../analysisDocument";
import { conditionWords } from "./explanationFigures";
import type { Hindsight } from "./explanationHindsight";
import { figureWords } from "./explanationNotes";
import moments from "../testing/explanationMoments.json";
import {
  type Moment,
  hindsightFor,
  inputFor as momentInput,
  momentsOf,
} from "../testing/explanationMoments";
import { sentenceFaults } from "../testing/sentenceFaults";
import { explanation } from "./explanation";
import type { ExplanationInput, Sentence } from "./explanationTypes";

/**
 * The readings offered at seven moments, as `harmo analyze --json` wrote them (`npm run moments` writes them
 * again): K. 545/i, m. 15, beat 2 (key and seventh), and m. 14 (where the chord changes); Bach's chorale 3 at
 * m. 3, beat 2 (seventh); chorale 7 at m. 37, beat 1 (tonic six-four or dominant) and m. 7, beat 2 (a
 * suspension); chorale 10 at m. 9 (a pivot chord); chorale 12 at m. 6 (an applied chord or a change of key).
 */
const { catalog: CATALOG, moments: MOMENTS } = momentsOf(
  moments as unknown as Record<string, unknown>,
);

function inputFor(
  moment: Moment,
  offers = moment.offers,
  inspected = moment.inspected,
): ExplanationInput {
  return momentInput(moment, CATALOG, offers, inspected);
}

/**
 * Puts a numbered word for each note name, which the checks for articles and repeated words would otherwise
 * read as a word: "an A major triad". The word begins with a vowel where the letter's name does: A, E and F.
 */
function withNotesMasked(text: string): string {
  let count = 0;
  return text.replace(/\b[A-G][♯♭]?\d?(?=[\s,.;:)/–]|$)/g, (name) => {
    count += 1;
    return `${"AEF".includes(name.charAt(0)) ? "Ex" : "Zed"}${count}`;
  });
}

function sentencesOf(input: ExplanationInput, hindsight?: Hindsight): Sentence[] {
  return explanation(input, hindsight).flatMap((section) => section.sentences);
}

/** Returns each offer without the findings of one rule. */
function withoutRule(offers: JointOffer[], rule: string): JointOffer[] {
  return offers.map((offer) => ({
    ...offer,
    findings: (offer.findings ?? []).filter((finding) => finding.rule !== rule),
    following: (offer.following ?? []).map((segment) => ({
      ...segment,
      findings: segment.findings.filter((finding) => finding.rule !== rule),
    })),
  }));
}

/** Names the rule a sentence's source cites, or the kind of record it cites. */
function citedRule(input: ExplanationInput, sentence: Sentence): string[] {
  return sentence.sources.map((source) => {
    if (source.kind !== "finding") return source.kind;
    const offer = input.offers[source.offer]!;
    const findings =
      source.following === undefined
        ? offer.findings!
        : offer.following![source.following]!.findings;
    return findings[source.finding]!.rule;
  });
}

/** The sentences that say a question stays open, which cite no finding because none settles it. */
const LEFT_OPEN = /^(Nothing later|No later cadence)/;

for (const [name, moment] of Object.entries(MOMENTS)) {
  const input = inputFor(moment);

  const whole = hindsightFor(moment);

  test(`every sentence about ${name} cites at least one finding`, () => {
    const sentences = sentencesOf(input, whole);
    const uncited = sentences.filter((sentence) => sentence.sources.length === 0);
    expect(uncited.filter((sentence) => !LEFT_OPEN.test(sentence.text))).toEqual([]);
  });

  test(`every reason a sentence about ${name} gives bears the way its conclusion goes`, () => {
    const wrong = sentencesOf(input).flatMap((sentence) => {
      const argument = sentence.argument;
      if (!argument) return [];
      const reasons = argument.reasons.filter((c) => c.bears !== argument.conclusion);
      const concessions = argument.concessions.filter(
        (c) => c.bears === argument.conclusion || c.bears === "neither",
      );
      const conceded = argument.concessions.flatMap((c) => conditionWords(c.name) ?? []);
      const beforeAlthough = sentence.text.split(/although|even though/)[0]!;
      const misplaced = conceded.filter((words) => beforeAlthough.includes(words));
      return [...reasons, ...concessions, ...misplaced].map(
        (c) => `${JSON.stringify(c)}: ${sentence.text}`,
      );
    });
    expect(wrong).toEqual([]);
  });

  test(`every note the chord section about ${name} names is explained there`, () => {
    const chord = explanation(input).find((section) => section.title === "The chord");
    const [sounding, ...rest] = [
      chord!.sentences.slice(0, 2).flatMap((s) => s.notes),
      ...chord!.sentences.slice(2).map((s) => s.notes),
    ];
    const explained = new Set(rest.flat().map((note) => `${note.name} ${note.onset}`));
    const pitch = (name: string) => name.replace(/-?\d+$/, "");
    const explainedPitches = new Set(rest.flat().map((note) => pitch(note.name)));
    const unexplained = sounding!.filter(
      (note) =>
        !explained.has(`${note.name} ${note.onset}`) && !explainedPitches.has(pitch(note.name)),
    );
    expect(unexplained.map((note) => `${note.name} at ${note.onset}`)).toEqual([]);
  });

  test(`what later music did at ${name} is told only from what settles it or changed the hearing`, () => {
    const later = explanation(input, whole).filter((section) =>
      ["Why the hearing changed", "What later music settles"].includes(section.title),
    );
    const texts = later.flatMap((section) => section.sentences.map((s) => s.text));
    expect(texts.filter((text) => /stops hearing|left the|search/.test(text))).toEqual([]);
  });

  test(`the change of hearing at ${name} is told as a story, not as a log`, () => {
    const changed = explanation(input, whole).find(
      (section) => section.title === "Why the hearing changed",
    );
    const texts = (changed?.sentences ?? []).map((s) => s.text);
    expect(texts.filter((text) => /^(So |Just before|Still,)|trade places/.test(text))).toEqual([]);
  });

  test(`each principle about ${name} is given once, and each section gives at most one in its text`, () => {
    const sections = explanation(input, whole);
    const given = sections.flatMap((section) =>
      section.sentences.flatMap((s) => s.why?.text ?? []),
    );
    expect(given.length).toBe(new Set(given).size);
    const crowded = sections.filter(
      (section) => section.sentences.filter((s) => !s.more && s.why).length > 1,
    );
    expect(crowded.map((section) => section.title)).toEqual([]);
  });

  test(`each question about ${name} keeps at most two reasons in its text`, () => {
    const asked = explanation(input).filter((section) => section.title.endsWith("?"));
    const crowded = asked.filter(
      (section) => section.sentences.filter((s) => !s.more && s.argument).length > 2,
    );
    expect(crowded.map((section) => section.title)).toEqual([]);
  });

  test(`every finding a sentence about ${name} cites is in the document`, () => {
    const cited = sentencesOf(input).flatMap((sentence) => sentence.sources);
    const missing = cited.filter(
      (source) =>
        source.kind === "finding" && !input.offers[source.offer]?.findings?.[source.finding],
    );
    expect(missing).toEqual([]);
  });

  test(`every note a sentence about ${name} names is one a finding names`, () => {
    const found = new Set(
      input.offers.flatMap((offer) =>
        (offer.findings ?? []).flatMap((finding) =>
          (finding.found_notes ?? []).map((note) => `${note.name} ${note.onset}`),
        ),
      ),
    );
    const following = input.offers.flatMap((offer) =>
      (offer.following ?? []).flatMap((segment) =>
        segment.findings.flatMap((finding) =>
          (finding.found_notes ?? []).map((note) => `${note.name} ${note.onset}`),
        ),
      ),
    );
    following.forEach((note) => found.add(note));
    const named = sentencesOf(input).flatMap((sentence) => sentence.notes);
    expect(named.filter((note) => !found.has(`${note.name} ${note.onset}`))).toEqual([]);
  });

  test(`every rule's sentences about ${name} go when its findings are taken away`, () => {
    const rules = new Set(
      input.offers.flatMap((offer) => (offer.findings ?? []).map((f) => f.rule)),
    );
    const kept = [...rules].flatMap((rule) => {
      const only = sentencesOf(input).filter((sentence) =>
        citedRule(input, sentence).every((cited) => cited === rule),
      );
      const after = new Set(
        sentencesOf(inputFor(moment, withoutRule(moment.offers, rule))).map((s) => s.text),
      );
      return only.filter((sentence) => after.has(sentence.text)).map((s) => `${rule}: ${s.text}`);
    });
    expect(kept).toEqual([]);
  });

  test(`the sentences about ${name} are well formed`, () => {
    const faulty = sentencesOf(input, whole).flatMap((sentence) =>
      [sentence.text, sentence.why?.text ?? "Fine."].flatMap((text) =>
        sentenceFaults(withNotesMasked(text)).map((fault) => `${fault}: ${text}`),
      ),
    );
    expect(faulty).toEqual([]);
  });
}

test("each moment's questions are headed as a teacher would ask them", () => {
  const titles = Object.fromEntries(
    Object.entries(MOMENTS).map(([name, moment]) => [
      name,
      explanation(inputFor(moment))
        .map((section) => section.title)
        .filter((title) => title.endsWith("?")),
    ]),
  );
  expect(titles).toEqual({
    k545: ["Is the C a seventh?", "C major or G major?"],
    chorale003: ["Is the D a seventh?"],
    chorale007: ["Tonic six-four or dominant?"],
    pivot: ["C major or A minor?"],
    suspension: ["Supertonic seventh or dominant seventh?"],
    applied: ["C major or G major?"],
    change: ["Does the chord change at m. 14, beat 1?"],
  });
});

test("the readings of K. 545/i, m. 15 are laid out as the answers to two questions", () => {
  const table = explanation(inputFor(MOMENTS.k545!)).find((section) => section.table)?.table;
  expect(table?.rows.map((row) => row.cells)).toEqual([
    ["V⁴₃/V", "V⁶₄/V"],
    ["V⁴₃", "V⁶₄"],
  ]);
});

test("figures are set as a theory text sets them", () => {
  expect(["V64", "V43/V", "I64", "V65", "V2", "viio7", "V7/vi", "iiø65"].map(figureWords)).toEqual([
    "V⁶₄",
    "V⁴₃/V",
    "I⁶₄",
    "V⁶₅",
    "V⁴₂",
    "vii°⁷",
    "V⁷/vi",
    "iiø⁶₅",
  ]);
});

test("a seventh that sounds long enough is a reason for the seventh, and one never struck with the root is not", () => {
  const sentence = sentencesOf(inputFor(MOMENTS.chorale003!)).find((s) =>
    s.text.includes("seventh, which makes"),
  );
  expect(sentence?.text).toMatch(
    /at least half of the chord, so .* even though it is never struck/,
  );
});

test("the change of hearing at K. 545/i, m. 17 is told as a story in musical order", () => {
  const changed = explanation(inputFor(MOMENTS.k545!), hindsightFor(MOMENTS.k545!)).find(
    (section) => section.title === "Why the hearing changed",
  );
  const texts = changed!.sentences.filter((s) => !s.more).map((s) => s.text);
  const repeat = texts.indexOf("Then, in m. 17, the music repeats m. 15, and the F♯ comes back.");
  const reason = texts.indexOf("In C major the D chords of mm. 15 and 17 would each be borrowed.");
  const outcome = texts.findIndex((text) =>
    text.startsWith("The hearing turns from C major to G major there, even though"),
  );
  expect(repeat).toBeGreaterThan(-1);
  expect(reason).toBeGreaterThan(repeat);
  expect(outcome).toBeGreaterThan(reason);
});

test("the key section of K. 545/i, m. 15 keeps the strongest reason on each side in its text and folds the rest", () => {
  const key = explanation(inputFor(MOMENTS.k545!)).find(
    (section) => section.title === "C major or G major?",
  );
  const texts = key!.sentences.filter((s) => !s.more).map((s) => s.text);
  expect(texts).toContain("Hearing G major means a change of key from C major.");
  expect(texts).toContain(
    "On the other side, the F♯ in m. 15 belongs to G major but not to C major.",
  );
  expect(key!.sentences.filter((s) => s.more).map((s) => s.text)).toContain(
    "The key signature, with no sharps or flats, names C major.",
  );
});

test("without hindsight an explanation says nothing of what later music did", () => {
  const titles = explanation(inputFor(MOMENTS.k545!)).map((section) => section.title);
  expect(titles).not.toContain("Why the hearing changed");
  expect(titles).not.toContain("What later music settles");
});

test("the key so far names the key each moment's inspected reading holds, where it began and what confirmed it", () => {
  const texts = Object.fromEntries(
    Object.entries(MOMENTS).map(([name, moment]) => [
      name,
      explanation(inputFor(moment)).find((section) => section.title === "The key so far")
        ?.sentences[0]?.text,
    ]),
  );
  expect(texts).toEqual({
    k545: "Up to this chord, the listener has held C major since the opening, confirmed by the cadential six-four that resolved to V on m. 11, beat 3.",
    chorale003:
      "Up to this chord, the listener has held A minor since the opening, confirmed by the phrase ending at the fermata on m. 2, beat 3.",
    chorale007:
      "Up to this chord, the listener has held A major since m. 33, beat 1, after E major, confirmed by the phrase ending at the fermata on m. 34, beat 1.",
    pivot:
      "Up to this chord, the listener has held C major since m. 9, beat 2, after A minor, the home key, not yet confirmed by a cadence or a phrase ending.",
    suspension:
      "Up to this chord, the listener has held A major since the opening, confirmed by the phrase ending at the fermata on m. 4, beat 1.",
    applied:
      "Up to this chord, the listener has held C major since m. 2, beat 1, after A minor, the home key, confirmed by the phrase ending at the fermata on m. 4, beat 1.",
    change:
      "Up to this chord, the listener has held C major since the opening, confirmed by the cadential six-four that resolved to V on m. 11, beat 3.",
  });
});

test("the key so far is left out for the piece's first chord, which no memory precedes", () => {
  const moment = MOMENTS.k545!;
  const offers = moment.offers.map((offer) => ({ ...offer, remembered: undefined }));
  const titles = explanation(inputFor(moment, offers)).map((section) => section.title);
  expect(titles).not.toContain("The key so far");
});

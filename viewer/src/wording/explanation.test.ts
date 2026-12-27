import { expect, test } from "vitest";
import type { JointOffer } from "../analysisDocument";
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

/** The readings offered at seven moments, as `harmo analyze --json` wrote them (`npm run moments` writes them again). */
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
 * Puts a numbered word for each note name and each minor key after "in", which the checks for articles and repeated words would otherwise
 * read as a word: "an A major triad". The word begins with a vowel where the letter's name does: A, E and F.
 */
function withNotesMasked(text: string): string {
  let count = 0;
  return text.replace(
    /\b[A-G][♯♭]?\d?(?=[\s,.;:)/–]|$)|(?<=\bin )[a-g][♯♭]?(?=[\s,.;:)]|$)/g,
    (name) => {
      count += 1;
      return `${"AEF".includes(name.charAt(0)) ? "Ex" : "Zed"}${count}`;
    },
  );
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
const LEFT_OPEN =
  /^(Nothing later|No later cadence)|a reading offered there, but .* stays open to interpretation\.$/;

for (const [name, moment] of Object.entries(MOMENTS)) {
  const input = inputFor(moment);

  const whole = hindsightFor(moment);

  test(`every sentence about ${name} cites at least one finding`, () => {
    const sentences = sentencesOf(input, whole);
    const uncited = sentences.filter((sentence) => sentence.sources.length === 0);
    expect(uncited.filter((sentence) => !LEFT_OPEN.test(sentence.text))).toEqual([]);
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
      const only = explanation(input)
        .filter((section) => section.title !== "The readings")
        .flatMap((section) => section.sentences)
        .filter((sentence) => citedRule(input, sentence).every((cited) => cited === rule));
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
    k545: ["Tonic or mediant?"],
    chorale003: ["Tonic or submediant seventh?"],
    chorale007: ["Tonic six-four or dominant?"],
    pivot: ["Mediant or dominant?"],
    suspension: ["Supertonic seventh or subdominant?"],
    applied: ["Dominant seventh or supertonic?", "Does the chord change at m. 6, beat 1?"],
    change: [
      "Leading-tone chord or supertonic?",
      "Does the chord change at m. 13, beat 1?",
      "Root position or second inversion?",
    ],
  });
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

test("the change of hearing at K. 545/i, m. 15 is told as a story in musical order", () => {
  const changed = explanation(inputFor(MOMENTS.k545!), hindsightFor(MOMENTS.k545!)).find(
    (section) => section.title === "Why the hearing changed",
  );
  expect(changed!.sentences.map((s) => s.text)).toEqual([
    "At m. 15 at 57.25, the B chord comes back.",
    "The hearing turns from V⁶₄ in C to iii⁷ in G there.",
  ]);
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
    k545: "Up to this chord, the listener has held G major since m. 12, beat 2, after C major, the home key, not yet confirmed by a cadence or a phrase ending.",
    chorale003:
      "Up to this chord, the opening may still be heard in A major, A minor or E major; this reading hears it in A minor.",
    chorale007:
      "Up to this chord, the listener has held A major since m. 33, beat 1, after E major, confirmed by the phrase ending at the fermata on m. 34, beat 1.",
    pivot:
      "Up to this chord, the listener has held A minor since the opening, confirmed by the phrase ending at the fermata on m. 3, beat 1.",
    suspension:
      "Up to this chord, the listener has held A♭ major since m. 5, beat 2, after F minor, the home key, not yet confirmed by a cadence or a phrase ending.",
    applied:
      "Up to this chord, this reading has heard the music in G major since the opening, beside A minor, the main key on which the opening has settled.",
    change:
      "Up to this chord, the listener has held C major since the opening, confirmed by the cadential six-four that resolved to V on m. 11, beat 1.",
  });
});

test("the key so far is left out for the piece's first chord, which no memory precedes", () => {
  const moment = MOMENTS.k545!;
  const offers = moment.offers.map((offer) => ({ ...offer, remembered: undefined }));
  const titles = explanation(inputFor(moment, offers)).map((section) => section.title);
  expect(titles).not.toContain("The key so far");
});

test("a new chord is not said to have a bass that is struck only after it begins", () => {
  const moment = structuredClone(MOMENTS.applied!);
  const start = Math.max(...moment.offers.map((offer) => offer.span?.[0] ?? 0));
  for (const offer of moment.offers.filter((o) => o.span?.[0] === start)) {
    for (const found of offer.findings ?? []) {
      for (const note of found.found_notes ?? []) note.onset = start + 1;
    }
  }
  const change = explanation(inputFor(moment)).find((section) =>
    section.title.startsWith("Does the chord change"),
  );
  const texts = change!.sentences
    .map((s) => s.text)
    .filter((t) => t.includes("a new chord begins"));
  expect(texts.length).toBeGreaterThan(0);
  for (const text of texts) {
    expect(text).toContain(", and its bass, ");
    expect(text).toContain(" comes in at ");
    expect(text).not.toContain("in the bass");
  }
});

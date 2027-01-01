import { expect, test } from "vitest";
import { sentenceFaults } from "../testing/sentenceFaults";
import {
  COMMITTED_KEY_MEANING,
  committedKeyHint,
  keyOpenHint,
  leadingKeyHint,
  leadingStretchWords,
  rivalKeyLabel,
} from "./committedKeyWords";

const SENTENCES: [string, string][] = [
  ["what the committed key is", COMMITTED_KEY_MEANING],
  ["the hover text of a band of the committed key", committedKeyHint("G")],
  ["the hover text of a key that leads without taking over", leadingKeyHint("G", "C")],
  ["where another key led", leadingStretchWords("C", "m. 14, beat 3", "m. 15, beat 3")],
];

test.each(SENTENCES)("%s is well formed", (_, said) => {
  expect(sentenceFaults(said)).toEqual([]);
});

test("the hover text of a leading key says that the listener stays in the committed key", () => {
  expect(leadingKeyHint("G", "C")).toBe(
    "The listener also hears C major here, but some reading held is still in G major, so the listener stays in it.",
  );
});

test("a rival key is named in words where its stretch has room", () => {
  expect(rivalKeyLabel("g", 3)).toBe("or G minor");
});

test("a rival key over a short stretch is named by its letter", () => {
  expect(rivalKeyLabel("g", 1)).toBe("or g");
});

test("the hover text of an open key names both keys and no mark", () => {
  expect(keyOpenHint("G", "D")).toBe("Readings in G major and in D major are offered here");
});

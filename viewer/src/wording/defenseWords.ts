import { creditWords } from "./creditWords";

/**
 * Says how a label that is not the expert's differs from it, keyed by the id that `Kind::id` in
 * src/bench/practical_kind.rs gives.
 */
const DEFENSE_WORDS: Record<string, string> = {
  "key-respelled":
    "it names the expert's chord in the same key spelled another way, as B major for C-flat major",
  "key-placement":
    "it names the expert's chord in a key that the expert changes to or from nearby, with only chords of both keys between, so that the two place the change of key at different chords",
  "key-tonicization":
    "it names the expert's chord in a key that one of the two hears as a brief turn (a tonicization) and the other as a change of key",
  "chord-bass": "it names the expert's chord over another bass, the lowest note sounding",
  "chord-seventh": "it names the expert's chord with or without its seventh, as the notes allow",
  "chord-dominant":
    "one names the dominant chord V and the other the leading-tone chord vii°, which share most of their notes and their job",
  "chord-added-sixth":
    "one names the subdominant with an added sixth and the other the seventh chord on the second degree over the same bass, which have the same notes",
  "key-and-chord": "its key and its chord each differ in a way that the sources leave open",
  "same-chord":
    "it names the expert's chord in the expert's key under another Roman numeral, as V/IV against I, where the textbooks write the plain numeral",
  "key-parallel":
    "it names the expert's chord in the other mode of the expert's key, where the textbooks find a chord borrowed from that mode more usual than a passage in it",
  "key-relative":
    "it names the expert's chord in the relative key of the expert's, and a cadence in that key is heard nearby and none in the expert's, so the music may be heard as having moved there",
  "chord-fit":
    "it names another chord that fits the notes as well as the expert's, though the notes state the expert's chord",
  "key-and-chord-apart": "its key and its chord each differ, in two separate ways",
  "unexplained-key": "the key differs in a way that no rule accounts for",
  "unexplained-chord": "the chord differs in a way that no rule accounts for",
  "unexplained-key-and-chord": "both the key and the chord differ",
  unread: "harmo gives no reading here",
};

/**
 * Says how a label differs from the expert's, given its verdict's reason: the name of the relation on the whole label
 * that decides it, or the id of its kind.
 */
export function defenseWords(reason: string): string {
  return creditWords(reason) ?? DEFENSE_WORDS[reason] ?? "no rule accounts for the difference";
}

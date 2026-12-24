# Design: each offered reading draws on every history that leads to it

A proposal. Nothing here is built on main. The trial behind the figures is on the branch `every-history-trial`: the engine as of ff1a03b4 collects what every history hears, and a script applies the conditions below to the result.

**In short:** any history may propose a cadence, but the notes decide whether it holds, above all the bass. Tested blind on pieces that played no part in choosing the conditions, perfect cadences pass clearly: 2% of the verdicts on the added ones were "wrong", against 4% on those kept. Phrase endings pass too, on the third attempt. The added half cadences miss the limit by about a point, and the main cause lies in the key readings beneath them.

## The fault

A **history** is one way of hearing the music from the start up to now. Several histories often lead to the same reading of a chord. The engine keeps them, but it asks only the one stored first which cadences, phrase endings, key changes and tonicizations to offer with the reading. Which one that is has no musical meaning.

**Example.** The theme of Mozart's K. 331 pauses on V in bar 4: A major, I – ii6 – V. This is a half cadence, a pause on the dominant. One of the histories behind the V hears I – ii6 – V. But the history stored first hears V as having begun back in bar 3, so for it nothing arrives in bar 4, and no half cadence is offered.

Two earlier trials failed their blind samples. `cadence-after-2` kept the one stored history and only listened to what follows. `offered-cadences-4` used every history and offered 80% of the experts' perfect cadences in Mozart's sonatas instead of 19%, but too many of the added ones were wrong.

## Why "some history hears it" lets in too much

A history stays in play as long as the notes do not contradict it. That is right for a chord, but a cadence claims more: that something *arrives* here. Among the thousands of ways to hear a passage, there is nearly always one in which something arrives.

An earlier version of this design tried to repair that by comparing the histories with one another. Eight added perfect cadences were still judged wrong. This is what the notes say at each:

| Place | What a listener hears | Cause |
|---|---|---|
| K. 545, slow movement, bar 34 | The left hand plays A–D–C–D, then G. The bass is A–C–G; the D only fills in the chord | Bass |
| K. 284, finale, bar 130 | V has stopped; A–F♯–D in octaves leads down into the next phrase | Bass |
| K. 282, second movement, bar 21 | A single line, D–E♭–C–B♭, passes on after V | Bass |
| K. 283, slow movement, bar 15 | A single line runs down to B, then G; no V with its root in the bass | Bass |
| K. 310, slow movement, bar 37 | The melody lands on C alone, then the bass enters on E: I6, not I | Bass |
| Schumann, *Ein Jüngling liebt ein Mädchen*, bar 5 | The low B♭ comes first, alone. The melody then lands on D, not B♭ | Melody |
| Beethoven, op. 2/2, first movement, bar 283 | One G inside a held C major chord | The chord reading is wrong |
| K. 331, finale, bar 129 | D major is IV of A major, between two A major chords | The key reading is wrong |

So six of the eight have a sound reading beneath them and a cadence that isn't there. Five of those six come from the bass: the engine takes any low note for the bass.

## What makes a cadence, from the sources

**Perfect and imperfect cadences (V–I):**

- **The bass goes from the fifth note of the key to the first.** V must "occur exclusively in root position prior to the moment of cadential arrival", and one that "first appears inverted" makes no cadence (Caplin p. 23). In a broken chord, the notes above the real bass are "inner voices that are simply filling in the chords" (Kostka, Payne and Almén p. 115). So a note that only returns above lower notes is not the bass, nor is one that a figure reaches by leaping up from a lower note of the chord. The tonic's bass is the first note of the lowest line, not a melody note sounding alone before it.
- **The cadence arrives with the tonic's bass,** where the last chord "first appears", even if the melody settles "somewhat after" (Caplin p. 31). The melody's resolution then tells whether it is perfect. A bass note that sounds alone first is not the melody.
- **The mode is the one the notes show.** A minor piece may still end on a major chord.
- **For imperfect cadences:** the melody ends on the third of the chord. Whether an ending on the fifth counts is open: Caplin (p. 93) calls it perhaps "a highly exceptional situation", the other textbooks allow it. It is left out because the experts almost never mark one. The phrase must have begun (p. 16), and the tonic must not start the next one.

**Half cadences (a stop on V):**

- **V is the last event of its group,** and the next event starts a new one (Caplin p. 102). The signs used are a gap or rest in the melody or in all the voices, a fermata, V held for four quarter notes or more, or V prepared as a goal and then stood on. If V goes on to a sound V–I cadence with no such break, it was the last chord but one.
- **The bass moves to the fifth note here,** under a plain triad. If V already sounds, nothing arrives (p. 47).
- **The home key is in force.** A cadence is "generally prepared by a shift to the key of the cadence ... in the preceding measures" (Temperley 2007, p. 222). So the home key's tonic chord has been heard in the last two bars, and so has its own fourth note, unless the raised one hasn't been heard either. If V is itself the tonic of a V–I cadence at that moment, that cadence is offered instead.

**Phrase endings:** at a perfect or half cadence, or where all the voices fall silent or a fermata ends. "Harmonies alone do not determine where cadences occur" (Burstein and Straus p. 114). An imperfect cadence therefore no longer ends a phrase by itself: 38% of the verdicts on such endings were "wrong".

These replace the earlier condition "one dominant, heard whole". It asked where V began, but what matters is which note is its bass. It lost 29 of the experts' perfect cadences in the pieces studied, mostly where V is held or its bass leaps about. The bass condition keeps 27 of them.

## The test

The conditions were chosen on places judged in earlier samples. They were then fixed before each new sample was drawn, and two Opus judges judged each place without knowing which side it came from. The rule, also set beforehand, was that added ones may be judged wrong at most 10 points more often than those that main offers too. Each cell gives verdicts of "wrong".

| | Kept | Added | Main offers, the trial drops | Result |
|---|---|---|---|---|
| Perfect cadences (three samples, new pieces) | 5 of 136 (4%) | 4 of 192 (2%) | not sampled | passes |
| Imperfect cadences (the same) | 14 of 68 (21%) | 25 of 140 (18%) | not sampled | passes, but weak on both sides |
| Phrase endings (third sample, new pieces) | 6 of 64 (9%) | 13 of 88 (15%) | 48 of 72 (67%) | passes |
| Half cadences (fourth sample, new places) | 9 of 80 (11%) | 20 of 88 (23%) | 53 of 88 (60%) | fails by about a point |

**Attempts.** Phrase endings failed the first two samples, and half cadences passed the first and failed the second and third. Each time I found the cause and changed the conditions before drawing again. The conditions for perfect and imperfect cadences changed once, slightly, after the first sample. The figures for dropped ones come from the first two samples. The fourth sample had to use pieces already sampled, at least 16 quarter notes from any place judged.

**What is found**, in the pieces of `tune` whose experts mark cadences or phrase endings:

| | Experts' labels | Found by main, of how many offered | Found by the trial, of how many offered |
|---|---|---|---|
| Perfect cadences | 572 | 103 of 171 offered | 426 of 636 offered |
| Imperfect cadences | 127 | 17 of 145 | 57 of 337 |
| Half cadences | 415 | 214 of 1,390 | 98 of 165 |
| Phrase endings | 4,294 | 3,412 of 11,203 | 3,128 of 4,897 |

Half cadences are a real trade. By the rates above, about 56% of the half cadences main offers would be judged wrong, against about 15% in the trial. But the trial finds fewer than half as many of the experts'. In many of the lost places nothing in the notes, as the engine reads them, shows that V ends a group. In 91, no history hears a half cadence at all.

## What can't be fixed at this step

- **The key beneath is wrong.** At 7 of the 12 places where an added half cadence was judged wrong in the last sample, V is really the tonic: the music has moved to its key, and the engine still offers the old one. K. 331, bar 129, above, is the same fault. The cadence follows its reading, so the remedy belongs to the rules for when a key stops being in play. I recommend that as the next work.
- **Grouping without a gap.** A V–I in the middle of a phrase, or one step of a sequence, can have the right bass. Caplin gives no procedure for telling groups apart (p. 102). This is most of what remains wrong among imperfect cadences and phrase endings.
- **Some inverted dominants still pass** as imperfect cadences, where the bass leaves the root for another note of V on a strong beat. Leaps from root to fifth look the same.

## Key changes and tonicizations

A **tonicization** is a brief visit to another key; a **key change** stays there. Which it is depends on what follows, which the stored history never hears. For 4,192 key changes offered in 60 pieces, I followed every way the music could go on for two bars, through readings offered in turn. This was measured on an older engine.

| Is the new key left at once for the old one? | Share | An expert is in the new key there | Offer |
|---|---|---|---|
| On no way on | 18% | 27% | a key change |
| On some | 71% | 25% | one open event: a key change, or a tonicization if the old key returns |
| On every one | 6% | 12% | a tonicization only |
| Can't be told | 5% | 19% | as now |

Textbooks allow both names for a passage of the second kind (Kostka, Payne and Almén, pp. 298–299).

**One change, one event.** If the music turns from C to G over two bars, each history changes key at a different chord. Where they then come to the same state in G, they hear one change. It is offered once, with the first and last chord where it may begin. Without this, counting every history would raise the places offered in these pieces from 14,433 to 75,220, where experts mark 432 changes.

## What it touches

- **Affected:** `offers/offered/closure.rs` (cadences, phrase endings), `output/offered/moments.rs` (key changes, tonicizations) and `output/cadences/offers.rs` (other readings of a cadence).
- **Not affected:** the search, the readings offered and their order. Key decisions while listening use their own small test, `cadence` in `rules/key/in_play.rs`. It reads only the notes, the present chord and the dominant before it, which all histories of a state share.
- **Shared code:** what an explanation says about a cadence confirming a key (`memory/key.rs`) uses the same cadence detector as the offers. The conditions therefore go in a separate step.
- **Reasons:** each condition returns its reason, as every decision now does. A cadence left out names the condition that stopped it, for example "the bass goes from A to G".
- **Time:** collecting every history took 93 s of processor time on 120 pieces, against 88 s for main. The conditions read only nearby notes. For key changes, following only readings offered took over half the time of the search for one moment in six, so start with every way the search kept, which took a tenth of that.

## Building it

Each step on its own branch, with a fresh blind sample:

1. The bass line, as a reading of the notes that every rule can use. The trial finds it from the written voices.
2. Perfect and imperfect cadences from every history, with their conditions.
3. Half cadences and phrase endings.
4. Key changes as single events, after adding a measure for them to the bench.

## Decisions for you

1. **Build the perfect and imperfect cadences?** I recommend yes.
2. **Use the new conditions for half cadences?** I recommend yes. They remove most of the wrong ones main offers now, though they find fewer of the experts' and the added ones just miss the limit. The alternative is to wait until the key fault is fixed.
3. **Stop letting an imperfect cadence end a phrase by itself?** I recommend yes.
4. **Offer each key change once, with a range of places?** I recommend yes.

## What remains uncertain

- **Repeated attempts.** Phrase endings passed only on the third sample, so part of that may be luck. Perfect cadences don't have this doubt: they passed every time.
- **The conditions are a script, not engine code.** Building them may change some cases.
- **Some limits are mine, not the sources':** the two bars looked back for the home key, the four quarter notes that a phrase or a held V must last, and the two within which the melody settles.
- **Every piece of `tune` has now been sampled.** The next blind test has to use new places in the same pieces.
- **Deceptive cadences** (V going to vi) were not tested.
- **Listening experiments and work on automatic detection** could not be read, because the sandbox blocks those sites. The sources are the textbooks and Caplin.

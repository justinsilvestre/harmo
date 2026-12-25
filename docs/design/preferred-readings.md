# Design: preferred and possible readings

*The rule is built. The first section describes it as it stands. The rest is the study that led to it: a first proposal, a blind test, and the narrower form that the test suggested.*

## The rule

Of the readings that harmo offers at a moment, some are **preferred** and the others are **possible**. The one ranked first is preferred. Another is preferred if one of these can be said for it, tried in this order:

| Reason | When it holds | Source |
|---|---|---|
| **The chord of the last strong beat goes on** | It ranks first at the start of the bar or half bar and is still offered, and no later beat has stated another chord in full: a whole triad with a note outside it. | "Prefer chord-spans that start on strong beats of the meter" (Temperley 2001, pp. 150–151) |
| **It is the chord of just this moment** | In the key of a preferred reading, it leaves the fewest notes unexplained over this part of the beat, fewer than that reading does. Every note sounding belongs to it, and its own notes sound together while it lasts. | Notes are better heard as chord tones than as decorations (Temperley 2001, p. 221) |
| **It is a preferred chord in another close key** | The key explains the passage worse than the best key by less than the cost of one change of key. Something else speaks for it too: it fits the bars around better, or it is the main key, the key of the last close, or the major key on the same tonic. | "Key has inertia" (Temperley 2001, p. 188); a brief move may be heard in either key (p. 222) |
| **It is V⁷ where vii° is preferred** | It leaves no more notes unexplained. The reverse doesn't hold. | The two are "so closely related that moving from one to the other is not considered to be a 'progression' at all", and "V is the stronger sound" (Kostka, Payne and Almén 2023, pp. 102–103) |

- **Nothing is taken from what is offered,** and the order stays. The preferred readings are listed in their order and aren't equals: the first fits best. "Possible" doesn't mean wrong.
- **Each preferred reading carries its reason,** from the step that decided it. `analyze --json`, `harmo table`, `harmo explain` and the viewer show it.
- **It uses no later music.** The chord of the strong beat is read again from the same music heard as the moment itself, so the reasons can be given when the readings can.
- **Another bass and an added seventh are no reasons.** Where the bass moves through a chord, "we would not consider these notes to be creating inversions at all" (Kostka, Payne and Almén 2023, p. 115), and a seventh "could be analyzed as an NCT, as is frequently the case with seventh chords of all types" (p. 247). Such readings stay possible.

The code is `crates/harmo/src/offers/preferred.rs`, with the reasons and their sources in `preferred/rules.rs`.

On the 975 tuning pieces, at the end of the piece:

| | Readings a moment | Doubtful a moment | An acceptable reading | The experts' shared reading | Both experts' readings | Both experts' keys |
|---|---:|---:|---:|---:|---:|---:|
| All offered | 5.5 | 3.98 | 91.6% | 85.0% | 36% | 83% |
| Preferred | 1.6 | 0.53 | 84.6% | 75.0% | 12% | 47% |

These are the figures that [the study](#what-we-would-change) gave for the narrower form. The built rule differs from the study's scripts in about 7 readings per 1000 moments, for three reasons. Readings that tie are treated alike, where the scripts took the first of them. A strong beat that falls inside a held note counts, where the scripts went back to the one before. And only a beat after the strong one can end its chord, where the scripts let the strong beat itself do so. Two bars after each moment, the preferred readings hold 0.54 doubtful ones a moment and an acceptable one for 84.2% of the music.

### The two narrowed reasons on new places

The narrower form was drawn up from the verdicts of [the blind test](#the-blind-test), so its two changes were judged again on places that no judge had seen. We drew 170 moments from all the tuning pieces, and two AI judges heard each separately, by the same instructions as before. What would count as support was [fixed beforehand](../../tools/practical/preferred/built/plan.txt): for each reason, what the change takes out is called wrong clearly more often than what it keeps, and lies above the halfway point between the readings ranked first and the possible ones (44%), while what it keeps lies below it.

| Readings | Judged | Called wrong | Called good |
|---|---:|---:|---:|
| ranked first | 170 | 11% (6–19) | 71% |
| the chord of the strong beat, kept | 56 | 34% (21–48) | 45% |
| the chord of the strong beat, taken out | 47 | 71% (58–83) | 18% |
| V⁷ for vii°, kept | 45 | 11% (3–20) | 46% |
| the other answers to open questions, taken out | 74 | 44.1% (31–58) | 21% |
| possible in both forms | 160 | 84% (75–91) | 5% |

*Shares are of the judgements, weighted by the music each reading stands for, with 95% intervals in brackets.*

**Both changes hold up.** What they take out is called wrong 37 points (19–55) more often than what is kept for the strong beat, and 34 points (18–49) more often for the open questions. The second passes only just: its 44.1% stands barely above the 44% asked for, and the interval reaches well below. The judges agreed on whether a reading is wrong for 95% of the readings, and called the experts' own readings wrong in 4 of 188 judgements.

- **Rightly taken out.** In Bach's chorale 319, m. 15, F–A–C stands on beat 3, and D–F–A on beat 4. I in F was preferred on beat 4 beside vi. Both judges called it wrong.
- **Rightly kept.** In Bach's chorale 365, m. 10, B–D–F♯ sounds on beat 1. On its second half the F♯ moves to G♯ and then on to E. harmo ranks vii°⁶ in A first and also prefers ii. Both judges called ii good.
- **The cost.** In Bach's chorale 348, m. 1, C–E–G is held while the bass walks C–B–A–G. With the A on beat 2 the notes make A–C–E–G. That includes another triad, A–C–E, so I in C is only possible there. Both judges called it good, as they did 7 of the 47 readings taken out for this reason.

**Three weaknesses remain,** none of which was made into an exception:
- **A strong beat's chord can outstay its notes.** Of the 56 kept, both judges called 20 wrong. Most often the notes have moved on to a new chord that isn't there in full yet, or that enters off the beat, as when a cadential six-four resolves within the beat.
- **Another bass and an added seventh are seldom good, but not plainly wrong.** Unweighted, judges called about 40% of each wrong, 40% less usual and 20% good. "Possible" describes them well.
- **One chord can be preferred in several keys at once,** since the close keys are looked for beside every preferred chord. One reading is preferred for 59% of the music and two for 29%, but five or more for 2%. On the second half of that beat in chorale 365, nine are.

## Two examples

**One key, two chords.** In Bach's chorale 35, m. 8, beat 3 begins with A–C♯–E, an A major chord. On its second half the notes are A–B–D–G♯, and beat 4 returns to A–C♯–E. What is the harmony on the second half?

- **V⁷ in A** takes in four of the six notes heard in the beat: E, G♯, B and D. harmo ranks it first.
- **I in A** takes in only three, but it is the chord on the strong beat and goes on after. Heard this way, B, D and G♯ only pass by. Both experts hear it so.

Each has a reason that the other lacks, so both are preferred. vii° (G♯–B–D) also takes in three notes, and nothing else speaks for it, so it is only possible.

**One chord, two keys.** In Mozart's sonata K. 284, iii, m. 228, beat 2, the notes are E–G♯–B–D. One expert calls the chord V⁷ in A major. The other stays in D major and calls it V⁷/V, the dominant of D's own dominant. Both are preferred.

## What the sources say

The names come from Lerdahl and Jackendoff. Their well-formedness rules "specify the possible structural descriptions". Their preference rules pick out those "that correspond to experienced listeners' hearings" (1983, p. 9). I found no better pair of names for our own use. For learners, "fits best" and "also possible" are plainer.

- **Agreement and conflict.** Principles that agree give a strong judgment, and principles in conflict a "weak or ambiguous" one. More than one analysis can be the most preferred (p. 42). The rule rests on this.
- **No cut-off number.** They object that a threshold is "to a certain extent arbitrary: should the threshold be, say, 68 or 72?" (p. 54).
- **Passing notes or a new chord?** Temperley calls this "perhaps the most common source of uncertainty". That notes are best heard as chord tones speaks for a new chord; that chords best change on strong beats speaks against it (2001, p. 221). Textbooks allow either label, "depending on the level of detail desired" (Burstein and Straus 2016, p. 331).
- **A new key or a brief visit?** The notes of the moment speak for the new key, and the preference for few changes of key speaks for the old one (Temperley 2001, p. 222).

harmo's order compares how many notes each chord takes in and how well each key fits. It doesn't compare the chord of the moment with the chord of the strong beat, which the rule does.

## The first proposal

The study began with a wider form of the rule. The reading ranked first is preferred. Another reading is preferred too if one of these can be said for it:

1. **It is the chord of the strong beat, going on.** It ranked first at the last strong beat (the start of the bar or half bar) and is still offered.
2. **It is the chord of just this moment.** Every note sounding belongs to it, and it explains this part of the beat better than the preferred chord does. In Mozart's K. 279, iii, m. 24, beat 2, E–C♯–G is followed by D–F♯. The chord of the first three notes still ranks first under D–F♯, where V in G now fits.
3. **It is a preferred chord in another key close to the first.** Close means that the other key explains the passage worse by less than the cost of one change of key. Something must also speak for that key: it fits the bars around better, or it is the main key, the key of the last close, or the major key on the same tonic.
4. **It answers an open question the other way,** and leaves no more notes unexplained. The questions are whether the chord has a seventh, which note is its bass, and V against vii°.

Everything else offered is possible, and harmo can tell a learner why. For nine in ten of these readings the reason is that another chord accounts for more of the notes (54%) or that another key fits the music better (36%).

One number remains, the cost of a change of key. It comes from Temperley's published key model, and harmo already uses it.

## The lines tested

The line was chosen on 506 of our tuning pieces and checked on the other 469, which the table shows.

| Line | Preferred a moment | Doubtful a moment | An acceptable reading | The experts' shared reading | Both experts' readings | Both experts' keys |
|---|---:|---:|---:|---:|---:|---:|
| Everything offered, as now | 5.7 | 4.13 | 91.5% | 84.2% | 34% | 79% |
| The first rank only | 1.0 | 0.25 | 78.0% | 65.3% | 0% | 0% |
| The first two ranks | 1.9 | 0.78 | 84.5% | 74.2% | 12% | 24% |
| The first three ranks | 2.6 | 1.36 | 87.4% | 78.2% | 20% | 47% |
| At most one unexplained note worse than the best | 2.4 | 1.20 | 86.5% | 79.0% | 21% | 55% |
| Beaten by no other on every comparison | 2.1 | 1.10 | 85.7% | 74.1% | 10% | 39% |
| **Proposed** | **1.8** | **0.68** | **85.3%** | **77.0%** | **18%** | **41%** |
| Proposed, but any close key counts | 2.1 | 0.86 | 86.3% | 77.4% | 19% | 51% |

- **It beats a plain count.** The proposed line does better than the first two ranks in every column, each time beyond chance. The first three ranks keep more, but with twice the doubtful readings.
- **It held up on the second group.** The two groups differ by 0.03 doubtful readings and 0.1 points of acceptable music. I had looked at 53 of the 469 pieces early on; leaving them out changes nothing. Judged two bars after each moment instead of at the end of the piece, on 452 of the 469, the result is the same: 0.69 doubtful readings, and an acceptable one for 85.3%.
- **What we compare now allows little more.** A line learned by machine from all our facts, which could not be explained to anyone, kept an acceptable reading for about 2 points more of the music at the same number of doubtful readings.

This is what each reason adds, over all 975 pieces. The judges' readings were picked for other questions, so those columns are only a rough guide.

| Preferred because it is | Labels a moment | Acceptable | Judged | Called wrong by every judge | Called wrong by none |
|---|---:|---:|---:|---:|---:|
| ranked first | 1.03 | 73% | 391 | 10% | 86% |
| the chord of the strong beat | 0.12 | 44% | 58 | 29% | 67% |
| the chord of just this moment | 0.08 | 54% | 69 | 17% | 75% |
| the chord in another close key | 0.41 | 44% | 215 | 13% | 80% |
| the other answer to an open question | 0.34 | 35% | 182 | 37% | 55% |
| *possible only* | 5.67 | 10% | 1,368 | 47% | 45% |

The open questions are the weakest reason. Without them, though, both experts' readings would be preferred at only 10% of the places where they differ, not 18%. [The blind test](#the-blind-test) judges each reason on readings drawn for the purpose.

## The blind test

*Added after the study. The readings are those of a new run of main at 60d4ceec, in which a seventh chord lets go of a seventh that has moved on.*

I drew 300 new places, and two AI judges heard each of them separately. They saw the notes and up to seven readings of each moment, in random order. They saw no piece name, no expert's label and nothing about how harmo had sorted the readings. They called each reading good, less usual or wrong. The sample and what would count as success were [fixed beforehand](../../tools/practical/preferred/plan.txt). The shares are weighted to speak for every reading offered in the music drawn from: 378 of the pieces on which the line was checked, away from every place judged before.

| Group | Readings judged | Called wrong | Called good |
|---|---:|---:|---:|
| ranked first | 300 | 11% (7–16) | 77% |
| the chord of the strong beat | 81 | 45% (33–56) | 43% |
| the chord of just this moment | 53 | 22% (12–34) | 43% |
| the chord in another close key | 120 | 27% (19–35) | 41% |
| the other answer to an open question | 98 | 47% (36–57) | 23% |
| **all preferred** | **652** | **21% (18–26)** | **59%** |
| a close key that reason 3 leaves out | 102 | 52% (43–62) | 17% |
| the other possible readings | 510 | 79% (74–84) | 6% |
| **all possible** | **612** | **78% (73–82)** | **7%** |

*Shares are of the judgements, with 95% intervals in brackets.*

The judges can be relied on this far: they agreed on whether a reading is wrong for 94% of the readings, and called the experts' own readings wrong in only 13 of 368 judgements. They are of the same family as the agent that develops harmo, so they may share its blind spots.

### Does the line sort readings as a musician would?

**Yes.** The possible readings were called wrong 3.6 times as often as the preferred ones. We had asked for twice as often.

**It plays down few good hearings.** Both judges called 6% of the possible readings good. That is about 0.3 readings a moment, and a fifth of all the readings that both called good. About half of these are at places where the reading ranked first is wrong, so there the order is at fault, not the line. In Mozart's K. 281, i, m. 95, E♭ is decorated by its neighbors F and G♭ over a C in the bass, and G follows. harmo takes the G♭ into the chord and ranks ii° in B♭ first. ii, which both experts and both judges hear, is only possible.

### Does each reason hold up by itself?

We had asked that a reason's readings be called wrong clearly less often than the possible ones, and that their share be nearer to that of the readings ranked first. The halfway point is 44%.

- **The chord of just this moment holds up.** In Bach's chorale 344, m. 3, beat 2, B–D–F♯ sounds before the F♯ moves on to G. harmo ranks I⁶ in G first and also prefers iii. Both judges called both good.
- **The chord in another close key holds up.** The closer the key, the better: where the two keys are within a quarter of a change of key, 9% were called wrong, and beyond half a change, 41%.
- **The chord of the strong beat just misses, for a reason we can mend.** It goes on being preferred after a new chord has plainly arrived. In Bach's chorale 342, m. 6, I⁶ in A stands on beat 1 and IV, D–F♯–A, follows on beat 2. The rule still prefers I⁶ on beat 2, and both judges called it wrong. Where a later beat had stated another chord in full, 79% were called wrong; elsewhere, 32%.
- **The other answer to an open question fails.** Its parts differ:
  - *V⁷ where vii° is preferred* does well: 20% wrong, of 13 readings. In Beethoven's Op. 10 No. 2, i, m. 163, D–F–G–B passes between two C chords. harmo ranks vii°⁶ first, and V⁴₃ is the better answer.
  - *Another bass* does badly: 61% wrong, of 34. In Mozart's K. 570, ii, m. 11, G is the lowest note of an E♭ chord. The rule prefers I⁶₄ beside I⁶, though no B♭ is in the bass.
  - *A seventh added* does badly too: 46% wrong and 17% good, of 40. Where I read the places, the seventh was often only a passing or neighboring note.

### Does a close key need a further reason?

**Yes. Keep the condition.** The close keys that it leaves out were called wrong 26 points more often than those it keeps (13 to 37), and at every distance between the keys. In K. 570, ii, m. 11, the E♭ chord is also III⁶ in C minor, a close key, but the music comes from the dominant of E♭ and stays there. Both judges called it wrong. The earlier samples had suggested otherwise, but their places were picked for other questions.

The condition does cost some good hearings. In the C♯ minor prelude of Bach's *Well-Tempered Clavier*, book 1, m. 5, A–C♯–E over G♯ is VI in C♯ minor and becomes IV in E, where the sequence leads. Both judges called both good, and the rule leaves E major out.

### Are the others as good as the reading ranked first?

**No.** The other preferred readings were called wrong in 36% of the judgements, against 11%, and good in 35%, against 77%. Where a place had both, the judges put the other one first or level 28% of the time. We had asked for a third.

So "preferred" can't mean "equally good". The reading ranked first should stay first, and the others should be shown as further hearings that have something to be said for them. That is a statement about the average: at a given place any of them may be the better one, and in a fifth of the comparisons the judges put the other one first by itself.

### What we would change

1. **The chord of the strong beat** stays preferred only until a later beat states another chord in full. The first example above keeps both its readings: there G♯–B–D sounds only off the beat, so I in A stays preferred. The same leniency leaves some faults: in Reichardt's "Daphne am Bach", m. 15, a cadential 6/4 resolves to V⁷ off the beat and would still be preferred beside it.
2. **The open questions** shrink to one: V⁷ where vii° is preferred. The other bass and the added seventh become possible.
3. **The other two reasons** stay as they are.

| Line, on all 975 pieces | Preferred a moment | Doubtful a moment | An acceptable reading | The experts' shared reading | Both experts' readings | Both experts' keys |
|---|---:|---:|---:|---:|---:|---:|
| Everything offered | 5.5 | 3.98 | 91.6% | 85.0% | 36% | 83% |
| Proposed | 1.8 | 0.68 | 85.4% | 77.4% | 18% | 47% |
| **Narrowed** | **1.6** | **0.53** | **84.6%** | **74.9%** | **12%** | **47%** |
| Narrowed, but any close key counts | 1.8 | 0.70 | 85.6% | 75.5% | 14% | 56% |

With the narrowed line, 16% of the preferred readings were called wrong in this sample, and 26% of those not ranked first. The judges put one of the others first or level 36% of the time.

**These two changes were found on the same verdicts that they improve,** so their figures here flatter them. Two other sources agree with them:
- **The experts' labels on all the pieces.** Once a later beat has stated another chord in full, the chord of the strong beat is acceptable to an expert in 24% of the music where the first proposal prefers it. Elsewhere, it is in 51%.
- **The earlier samples.** Judges then called V⁷ for vii° wrong in 6% of the judgements (17 readings), another bass in 39% (111) and an added seventh in 58% (58).

**The cost** is that both experts' readings are preferred at fewer of the places where they differ: 12%, not 18%. They are still offered as often as before.

### What was decided

**The narrowed line was built,** on two conditions:
- harmo keeps the order within the preferred readings, and doesn't call them equal.
- The build is judged on [a fresh sample](#the-two-narrowed-reasons-on-new-places) of the two changed reasons, drawn where the narrowed line differs from the first proposal.

The sample, the verdicts and the scripts are in `tools/practical/preferred/`.

## Keys and chords need separate comparisons

**We compare keys well, but use the result too loosely.** Where one chord is offered in an acceptable key and a doubtful one, `order.key_fit` puts the acceptable key first 88% of the time. It is most often wrong where the keys are close:

| How far apart the two keys are | Share of the pairs | Acceptable key first |
|---|---:|---:|
| up to a quarter of a change of key | 10% | 60% |
| a quarter to a half | 9% | 70% |
| a half to one | 19% | 83% |
| one to two | 39% | 96% |
| more than two | 23% | 99% |

So one change of key is where the comparison becomes reliable. The step that decides what to offer is more generous: it takes the better of two fits, and lets some keys in at no cost. With the proposed line, doubtful keys fall from 1.2 a moment to about 0.25, and an acceptable key stays preferred for 95% of the music, against 98% offered.

**We compare chords well by their notes, but only over about a beat.** Within one key, the acceptable chord ranks above the doubtful one in 86% of pairs. What the comparison can't do is tell a passing chord from the chord it decorates. Reasons 1 and 2 add that.

## Where a doubtful reading ranks above every acceptable one

This is 14% of the music, about half of it a matter of key and half of chord.

- **Key: mostly close calls.** In 82% of these cases the two keys are less than one change of key apart. Preferring both is the honest answer.
- **Chord: a comparison is missing.** In 43% of these cases the acceptable chord explains the half bar or the bar better than the one ranked first. In 22% it is the chord of the strong beat.

The proposed line makes an acceptable reading preferred in 55% of this music. In the rest, our order is wrong and still has to be mended, or the expert's label is in doubt.

## What must still be left out altogether

"Possible" must not become a place for readings nobody would hear. The three tests that keep a reading from being offered stay as they are:

- **The notes contradict it.** An F♯ in the harmony rules out D minor.
- **Its own notes haven't sounded.** There is no D major chord where no F♯ is heard.
- **It costs too much beside the best reading,** by one change of key or more.

I found no further group that could safely be dropped. Even of the readings that another beats on every comparison, one in seven is acceptable.

## How progress could be measured by it

The bench gives the figures of the preferred readings [beside today's](../measures.md#preferred), and they decide nothing yet. The study proposed to go further:

- **The main figure** would become the doubtful readings among the preferred.
- **Three figures would guard it,** also counted among the preferred: an acceptable reading, the experts' shared reading, and both experts' views. Without them, we could improve the main figure by preferring almost nothing.
- **Today's figures would stay** for everything offered. Good readings must still be offered as often as now, and the possible readings may not grow in number without a judged sample.
- **Keys and chords** would be reported separately.
- **The next work** is the 6% of the music where the acceptable reading is only possible.

Drawing the line corrects no reading. The fall from 4.0 to 0.5 shows that harmo says which readings it stands behind, and must not be reported as if 3.5 mistakes had been mended.

## How sure this is

- **Sure:** comparing the readings separates good from doubtful, and keys and chords need different comparisons.
- **Fairly sure:** the first three reasons are the right kind. The sources describe them, and they held on the second group of pieces and, but for the end of the strong beat's chord, in the blind test.
- **Tested since:** the [blind test](#the-blind-test) found that a close key does need a further reason, that the open questions need stricter conditions, and that the line as a whole sorts readings as the judges would.
- **Not sure:** whether musicians would agree with the judges.

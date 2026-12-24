# Design: each offered reading draws on every history that leads to it

A proposal. Nothing here is built. The figures come from small trials on `tune`; [the last section](#what-remains-uncertain) says how far to trust them.

**In short:** let any history propose a cadence or a key change, but let the notes, and the other histories, decide whether it holds. Say whether all or only some of the readings hear it, and offer each key change once.

## The fault

A **history** is one way of hearing the music from the start up to now. Several histories often lead to the same reading of a chord. The engine keeps them, but it asks only the one stored first which cadences, phrase endings, key changes and tonicizations to offer with the reading. Which one that is has no musical meaning.

**Example.** The theme of Mozart's K. 331 pauses on V in bar 4: A major, I – ii6 – V. This is a half cadence, a pause on the dominant. The engine offers V there, and one of the histories behind it hears I – ii6 – V. But the history stored first hears V as having begun back in bar 3, so for it nothing arrives in bar 4, and no half cadence is offered.

In one check, 110 perfect cadences marked by experts were not offered. (A perfect cadence is V–I, both with the root in the bass, the melody ending on the keynote.) For 81 of them the stored history was at fault: in 40 it began the last chord too early, and in 41 it had no V before it.

## What has been tried

| Trial | What it changed | Experts' perfect cadences offered (Mozart sonatas) | Blind sample: added ones judged wrong, against those kept |
|---|---|---|---|
| `offered-cadences-4` | Every history before the chord; what follows is read from the notes | 19% to 80% | 13 of 56, against 0 of 56 |
| `cadence-after-2` | Still the one stored history before the chord; listens to what follows | 19% to 22% | 19 of 60, against 10 of 60 |

So the 19 wrong of 60 did not come from using every history, since that trial did not use them. But the trial that did use them failed its sample too. Simply using every history would be a third failure.

## Why "some history hears it" lets in too much

A history stays in play as long as the notes do not contradict it. That is right for a chord, but a cadence claims more: that something *arrives* here. Among the thousands of ways to hear a passage, there is nearly always one in which something arrives. Three causes stand out:

1. **The wrong mode.** In the finale of K. 284 (bar 136 by our count), V7–i arrives in D minor, with F natural sounding. Some history calls the key D major, so a cadence in D major was offered as well.
2. **A dominant begun late.** In the rondo of K. 533, a broken D major chord with A in the bass leads to G minor. A history that begins the chord later, on the note D, hears a V with its root in the bass. Heard whole, the chord has A in the bass. A root that comes last in such a figure only embellishes the real bass (Caplin p. 60).
3. **What follows is not heard.** The stored history stops at the moment itself, so a V that goes straight on to I can pass for a half cadence.

Key changes show the problem most clearly. If the music turns from C major to G major over two bars, one history changes key on the first chord the keys share, another on the next, and so on. Counting every history would offer the same change at each of those chords.

## The design

| Question | Who answers |
|---|---|
| Which chord and key came before? | Any history, if that chord was itself a reading offered at its own moment |
| Where did a chord begin? | All histories that hear the same two chords, compared |
| Major or minor? Does the bass arrive here? What comes next? | The notes, the same for every history |

### Cadences and phrase endings

Start from `offered-cadences-4`, which already takes the chords before from every history and what follows from the notes. Add two conditions:

- **The mode the notes show.** No cadence in a major key where the notes state the minor third, or the reverse. A minor piece may still end on a major chord (a Picardy third).
- **One dominant, heard whole.** Histories that hear the same V–I but begin the V at different notes are hearing one V. It is judged from its earliest beginning.

I tested these on 168 perfect cadences already judged in five earlier samples, with two verdicts each:

| Conditions | Added, judged wrong | Kept, judged wrong | Experts' perfect cadences found, of 371 in the sonatas among these pieces |
|---|---|---|---|
| None added | 31 of 138 (22%) | 15 of 198 (8%) | 278 |
| Mode | 21 of 126 (17%) | 10 of 188 (5%) | 275 |
| Mode and one dominant | 13 of 106 (12%) | 10 of 180 (6%) | 246 |

A phrase ending that rests on a cadence follows the cadence. A half cadence ends a phrase only where a new group of notes begins next, as in the trial.

**Say how widely it is heard.** A cadence is marked settled where every reading offered with the same chord root hears it, and open where only some do. With the mode condition, 2 of 52 verdicts on settled ones were "wrong", against 29 of 262 on open ones. (The output's present mark asks for every reading offered at the moment, whatever its chord. Only 4 of these cadences meet that.)

### Key changes and tonicizations

A **tonicization** is a brief visit to another key; a **key change** stays there. Which it is depends on what follows, which the stored history never hears. For 4,192 key changes offered in 60 pieces, I followed every way the music could go on for two bars, through readings offered in turn:

| Is the new key left at once for the old one? | Share | An expert is in the new key there | Offer |
|---|---|---|---|
| On no way on | 18% | 27% | a key change |
| On some | 71% | 25% | one open event: a key change, or a tonicization if the old key returns |
| On every one | 6% | 12% | a tonicization only |
| Can't be told (no way on through readings offered, or the chord is renamed) | 5% | 19% | as now |

The earlier figures, 51% on some and 12% on every, came from 40 random ways for each change, which miss some of the ways back. Textbooks allow both names for a passage of the second kind (Kostka, Payne and Almén, pp. 298–299). But the table also shows that being open does not tell good key changes from bad ones. Only the third row does.

**One change, one event.** Where histories turn from C to G at different chords and then come to the same state in G, they hear one change. It is offered once, with the first and last chord where it may begin. Without this, counting every history would raise the places offered in these pieces from 14,433 to 75,220, where experts mark 432 changes. When places up to four quarter notes apart are joined, the stored history gives 4,602 changes and every history 9,812. The experts' changes met rise about as much, from 203 to 361.

## What it touches

- **Affected:** `offers/offered/closure.rs` (cadences, phrase endings), `output/offered/moments.rs` (key changes, tonicizations) and `output/cadences/offers.rs` (other readings of a cadence).
- **Not affected:** the search, the readings offered and their order. Key decisions while listening use their own small test, `cadence` in `rules/key/in_play.rs`. It reads the notes, the present chord and the dominant before it. Histories that differ in that dominant are never merged, so all histories of one state give the same answer.
- **Shared code:** what an explanation says about a cadence confirming a key (`memory/key.rs`) uses the same cadence detector as the offers. The new conditions therefore go in a separate step, as in `offered-cadences-4`, not in the detector.
- **The trace rebuild** has just landed on main. Each reading now comes with every hypothesis it is offered from, and why (`Given`), but `closure.rs` still takes only the first. A hypothesis can stand for several histories, so its merged pasts must be asked as well. The new steps should follow the rebuild's rule: a cadence offered names a history that hears it, and one left out names the condition that stopped it. The trials' code is older and must be moved over by hand.

## Running time

Processor time on 37 pieces, mean of two runs:

| | Search | Settled readings with their cadences |
|---|---|---|
| Main, just before the trace rebuild | 15.0 s | 4.1 s |
| Every history, what follows read from the notes (`offered-cadences-4`) | 14.5 s | 6.5 s |
| One history, what follows read along the ways on (`cadence-after-2`) | 14.8 s | 8.5 s |

- **Cadences** would add about a tenth to the total. An early version was still working on one piece with long held chords after half an hour. The trial fixed that, and the fix must come along.
- **Key changes** are the risk. Following only ways through offered readings took over half the time of the search for one moment in six, so several times the search for them all. Following every way the search kept took a tenth of that, but finds fewer changes left at once on every way (3%, not 6%). Start with the cheap form.

## Building it

Each step on its own branch, with a fresh blind sample whose pass rule is fixed beforehand:

1. Cadences from every history, with the mode condition and a reason for each decision.
2. "One dominant, heard whole".
3. Key changes joined into single events, then sorted by what follows. The bench doesn't measure the key changes offered, so that measure comes first: experts' changes met, and events offered.

Tests: storing the histories in another order changes no event, and no event uses music from after the point where it is judged.

## Decisions for you

1. **How many histories must hear a cadence?** (a) Any one, with no new conditions: finds the most, but failed its sample. (b) Every one: none of the 168 judged cadences would remain. (c) Any one, under the conditions above, marked settled or open. **I recommend (c).**
2. **Is "one dominant, heard whole" worth its cost?** It narrows the gap in wrong verdicts from 11 points to 7, but loses about one in ten of the experts' cadences found. **I recommend building it as its own step** and letting a fresh sample decide.
3. **What must the added cadences pass?** Until now: judged wrong at most 10 points more often than main's own. Main offers mostly the plainest perfect cadences, so anything added is compared with the easiest cases. **I recommend keeping the rule** but reporting settled and open cadences apart. If only the open ones fail, you could accept the settled ones alone.
4. **One event for each key change, with a range of places?** **I recommend yes.** Without it, I would not use every history for key changes at all.

## What remains uncertain

- **It may still fail its sample.** I chose both conditions by looking at the same judged places I then tested them on. The gap of 7 points has an interval from −3 to 18, so the true gap could be over the limit.
- **Some wrong cadences have no remedy here.** In the slow movement of K. 545 (bar 34), V with A in the bass goes to G minor, and a perfect cadence is still offered because the accompaniment touches D last. I tried asking that the dominant's root be its lowest note, but that loses 64 of the 278 experts' cadences, so it is not proposed. Elsewhere the chord is I of the wrong key, and the cadence is only as good as its reading.
- **Half cadences and phrase endings** were not tested with the new conditions.
- **The trials predate main,** which has since stopped offering some costly readings. That should lower the number of events offered; by how much is not measured.
- **Two bars** is where the engine judges, not a musical limit. A key left in the third bar still counts as a key change.

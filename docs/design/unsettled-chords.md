# Design: a chord the notes have not yet settled

*A design, approved and partly built. Rule 4, by which a seventh chord goes back to a triad, is [decision 65](listener-state.md) of what a listener holds at each moment; its results are given there. Rules 1 to 3 are not built. The sources and abbreviations are those of that page.*

## The idea

A **triad** has three notes, such as C–E–G. A **seventh chord** adds a fourth: B♭ on top gives C7 (C–E–G–B♭), and A below gives Am7 (A–C–E–G). In Am7 the lowest note of the stack, A, is the **root**, and G is the **seventh**.

A listener who hears C–E–G hears C major. They think of C7 when a B♭ sounds, and stop thinking of it at some point after the B♭ has gone. The engine is looser at both ends. It holds a seventh chord if the missing note comes within two quarter notes, and it goes on offering one long after its seventh or root has moved away.

In Bach's chorale 259, the upbeat to m. 25 is an A major chord, A–C♯–E. On the downbeat the E moves up to F♯, and the chord is F♯ minor: F♯–A–C♯. On beat 3 the same three notes sound again. The engine still offers F♯m7 (F♯–A–C♯–E), i7 in F♯ minor, because of the E three beats earlier. No E has sounded since the F♯ minor chord began, and two judges of an earlier sample called the reading wrong.

The proposal is to hold **one chord that changes its name as notes come and go**, in place of several chords side by side.

## What a cheap test shows

The test took the readings saved from an earlier run over the 975 tuning pieces, struck out those the rule below would drop, and put the plain triad in their place where it was missing. It did not run the engine.

| Rule | Doubtful readings a moment, of 4.18 | Music that loses its last acceptable reading | Music that gains one |
| --- | --- | --- | --- |
| **Recommended:** drop a seventh chord once its root or seventh has moved on by step, except chords of the dominant kind | 0.32 fewer | 0.04% | 0.08% |
| The same for every seventh chord | 0.42 fewer | 0.28% | 0.12% |
| Drop a seventh chord as soon as its root or seventh falls silent | 0.76 fewer | 2.15% | 0.30% |
| Never offer a seventh chord before its missing note has sounded | 0.04 fewer | 0.57% | 0.10% |

So nearly all the gain lies in **letting go** of a seventh, and almost none in no longer **waiting** for one. The gain is worth building for. Judges of past rounds saw 55 of the doubtful readings that the recommended rule drops, and every judge called 50 of them wrong.

## How it would work

**1. The chord is named by what has sounded.** C–E–G is C major. C7 and Am7 are not held beside it, so they lead to no keys of their own. That is what went wrong in the first attempt, where a long C–E–G kept both open. The source is the textbook rule that a seventh chord needs both its root and its seventh: "neither root nor 7th can be omitted without losing the flavor of the seventh chord" (KPA p. 224).

**2. A seventh that arrives makes the chord more specific.** When B♭ joins C–E–G, C becomes C7, however long the C was held. It is still one chord, so its earlier beats may now be called C or C7: "either analysis is correct" (KPA p. 219). Experts do both. Where the seventh comes late, they write the seventh chord from the start about 5,600 times, and the triad first about 4,200 times.

**3. A new root under a whole triad begins a new chord.** When A enters below C–E–G, the C major chord ends and Am7 begins, since a chord is a stretch of music "with a single root" (Temperley 2001, p. 149). The one exception is already in the model: B–D–F joined by G below is G7 throughout.

**4. A seventh chord goes back to a triad when its root or seventh is left by step.** The next section explains this.

Rules 1 to 3 replace the two-quarter wait for a chord's root and seventh. No length of time takes its place, so the same music in shorter notes would no longer read differently on this account.

## How long does a seventh colour its chord?

No source gives a length, and Temperley argues against a chord that fades: "one harmony ends and is immediately replaced by another" (2001, p. 144). What the sources describe is how the note is left:

- **By step: it has gone.** A seventh "almost always resolves down by step" (KPA p. 219), and the note it moves to takes its place. The same goes for a root.
- **By leap, or into a rest: it still counts.** In a broken chord such as C–E–G–B♭–G–E, the notes are heard "as if they were played at the same time" (B&S p. 125).
- **Through a passing or neighbor note: it still counts.** In chorale 283, m. 10, beat 2, the notes are E–G–B–D. The E moves through a short F♯ to G, while the B and D are held. The F♯ only fills the gap, and the chord is still Em7, as the expert writes. Without this exception the rule would lose about half as many good readings again.
- **If the note comes back while the chord lasts, it never left.** In C–B–C over D–F–A, the B is a neighbor note. While listening, the chord is called D minor at the B, and Dm7 again once the C returns.

When the chord itself ends, its seventh ends with it.

**Chords of the dominant kind are the exception.** These are the chords that pull toward a goal, as G7 does toward C or C7 toward F, and the leading-tone sevenths such as B–D–F–A♭. For them both names stay on offer until the chord ends. "The succession V–V7 is usually labeled simply as a V7" (B&S p. 168), and experts do keep the seventh in the name after it has moved on: in chorale 257, m. 11, beat 3, second half, a B♭ over C has just stepped down to A, and the expert still writes V7. Dropping these too would remove 0.10 more doubtful readings. But where two experts label the same music, the chord they share would be offered 1.2 points less often, and both their chords, where they differ, 3.9 points less often. Under the recommended rule neither figure falls.

## What may an unsettled chord say about the key?

**Only what its notes say.** C–E–G alone may be I in C, IV in G or V in F, as any triad may. It is no sign that the music is turning to F: V/IV "sounds like I", which is why composers add the seventh to make the turn clear (KPA p. 257). The B♭ is the first sign of F, and it speaks when it sounds. Listeners shift toward a new key "as soon as chords unique to them are sounded" (Krumhansl and Kessler 1982, p. 358).

Once F is in play, the C before the B♭ may be named again as its V, back to where the chord began. When the B♭ moves on, the key does not go out with it. When a key leaves is for the key rules, which are being changed separately.

## What the learner sees

One chord with one line about the added note, instead of three chords:

- *While C–E–G sounds:* "C major."
- *Once B♭ has sounded:* "C major, which becomes C7 when the B♭ enters on beat 3."
- *Once a root or seventh has gone:* "C major. The A on beat 1 made it Am7. It moves down to G on beat 2, and C major remains."

C7 is not listed as something that might still come. A learner can't check it against the notes, and nearly any triad could take a seventh.

## How the bench judges it

Each moment is judged by the names offered there, with the present verdicts. They already accept a triad for the expert's seventh chord where the seventh is silent. **C and C7 must go on counting as two readings when both are offered.** Counting them as one, with the better verdict, would lower the number of doubtful readings without improving anything a learner sees.

## Choices for you

1. **Which sevenths to let go.** I recommend all but the dominant kind. Including them gains more, but loses names that experts use. The sources support keeping V7; that no other seventh chord needs this rests mostly on the experts' labels.
2. **What to build first.** I recommend letting go (rule 4) first and alone, since it holds the gain and can be judged by itself. Rules 1 to 3 follow as a second change. They should be judged by whether music in shorter notes reads more alike and by whether false keys stay away, not by fewer doubtful readings.
3. **Whether to name the earlier beats again when a seventh arrives.** I recommend yes. Without it, the reading that two experts share would be offered about 1.5 points less often.

## What remains uncertain

- **The size of the gain.** The test leaves out what follows from a chord no longer being held: the keys and later chords it led to, and readings that return because the ones they were compared with are gone. An earlier rule for broken chords, tested fully, came out far smaller once its losses were repaired (0.02 in place of 0.24). I expect 0.2 to 0.35, and am fairly sure that the gain is real.
- **Good keys reached through a seventh chord held early.** The first attempt found some in Beethoven's op. 18 no. 3, first movement. Naming the chord again from its start should bring them back, but this is untested.
- **Which line a note belongs to.** "Left by step" follows the voices as written. In piano music one written voice can hold several lines, so some steps will be missed or wrongly found.
- **The rest of this cause.** The rule reaches 0.16 of the 0.41 doubtful sevenths of the kind that prompted this design. Most of the others are broken chords, dominants, or notes that come back.
- **Shorter notes.** Other rules also use a two-quarter length. In the first attempt, removing this one took the share of the music that changes in shorter notes only from 20.3% to 18.2%.

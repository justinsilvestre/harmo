# Design: which chord, and which key

*A proposal, tried on saved results. Nothing here is built.*

## In short

A reading such as "I in B♭" answers two questions: which chord sounds, and which key we are in. The branch `chord-order` adds everything against a reading into one sum, so a good key can make up for a bad chord.

We tried keeping the questions apart. **Answering the chord first every time is slightly worse than the sum.** Where the notes leave the chord open, the key really does help. What goes wrong is narrower: the key outvotes a chord that the notes state in full. So the proposal keeps the sum and adds one rule:

> **The key may choose among the chords that the notes leave open. It may not put another chord before one that the notes state in full.**

The rule changes the first reading at only 0.18% of the music, so it hardly moves the figures. At such places, blind judges put its reading ahead more than twice as often as the one it replaces. It also lets harmo say which question decided.

## Two examples

**The key should not decide.** In Schubert's "Im Dorfe", m. 42, the two bars before are in B♭ major. At the end of the bar, B♭–D–F–G♯ sounds: a German sixth, which leads back to D major. The sum puts I in B♭ first, though it leaves out the G♯.

| | against the chord | against the key | sum |
|---|---:|---:|---:|
| I in B♭ | 7.5 | 0 | **7.5** |
| German sixth in D | **5.5** | 5.6 | 11.1 |

*The more there is against a reading, the less likely it is. An unexplained note counts 2.5.*

The German sixth leaves no note out. What counts against it as a chord is only that nobody expects it in B♭. It is still the better chord, and loses by its key alone.

**The key should decide.** In Mozart's sonata K. 457, i, m. 12, G lies in the bass, with E♭ above it and a passing F♯. Is this E♭ major without its B♭, or C minor without its C? As chords the two are level: 13.8 against E♭ major, 14.1 against C minor. But the music is firmly in C minor. Both experts and both our judges stay in C minor.

## What we found

**Each question has its own evidence.** We took pairs of readings where one has the better chord and the other the better key. The first table asks which of the two has the acceptable chord. The answer depends mostly on how far ahead the chord is, and only a little on how far behind its key is.

| Chord ahead by | its key a little behind (up to 1.2) | its key far behind (over 9.4, a change of key) |
|---|---:|---:|
| half a note to one note | 73% | 62% |
| one to two notes | 81% | 73% |
| two to four notes | 92% | 87% |

*Share of the music where the better chord is the acceptable one, on the 975 tuning pieces.*

Keys behave the same way. In such a pair, a key that is far behind is the acceptable one only 3–4% of the time, however good its chord is.

**A whole reading needs both answers.** To hold "I in B♭" we must accept its chord and its key, so what speaks against each does add up. The sum is the right measure of a whole reading. It is the wrong measure of which chord sounds.

**What the key leads us to expect is evidence about the chord.** In C major we expect C, G and F chords more than F♯ major. Without this expectation, an acceptable reading comes first 0.5 points less often.

**The sources agree, as far as they go.**
- Temperley splits the analysis into "two problems: root-finding and key-finding". Once both are solved, the numeral is "essentially determined" (2001, p. 138). So the chord's role in the key is not a third question.
- He keeps hearing and expecting apart: "the degree to which a chord is heard is different from the degree to which it is expected" (2001, p. 144).
- The key helps where notes are missing. E–G alone may be C major or E minor, and "in a C major key context, the root is surely more likely to be C" (2007, p. 150).
- The key model is weakest just where "Im Dorfe" goes wrong: at chromatic chords "whose tonal implications contradict the normal tonal implications of their pitch-classes" (2001, p. 197).

No source gives a general order for deciding chord and key. A helper worked out eight places from the sources without seeing harmo's readings, "Im Dorfe" among them, and arrived at nearly the same rule: "let the key choose among chords the notes allow, never replace a complete one".

## The design

**1. Each reading keeps two amounts.** Harmo shows both.
- **Against the chord:** notes it leaves unexplained, on the beat and around it; its own notes that don't sound; and how far it lies from the tonic of the likeliest key.
- **Against the key:** how much less likely it makes the music heard than the likeliest key does, by the key model we have.

These are the parts of the sum in `chord-order`, no longer hidden in one number.

**2. One question touches the other in three ways.**

| | When | Why |
|---|---|---|
| The key makes some chords more expected | always | We expect the chords of the key we are in. This counts for little more than two unexplained notes at most. |
| The key decides between chords | only while the notes leave the chord open | Something has to settle it, and the key is the best evidence left. |
| The chord speaks for a key | through the chords heard so far, as now | V⁷ and I speak for their key. |

**3. The notes state a chord in full** when it takes in every note of the beat and all its own notes sound. Suppose a rival leaves out one of those notes, and can't explain it as an ornament that steps on to a chord note. If the rival also has more against it as a chord, it can't come first by its key. In every other case the chord is open.

**4. Each use compares what it asks about.**
- **Two chords in one key, or one chord in two keys:** only the amount that differs. The sum already does this.
- **The list:** the sum, with the rule above.
- **The preferred readings:** the present reasons. Where the rule changes the first reading, the one it replaces stays preferred, since its key is acceptable four times in five.
- **Too costly to offer:** the present cost, unchanged. It asks whether a whole reading can be held, so adding is right there.

No new number is needed. The rule asks only whether a note is explained.

## How it does

On the 975 tuning pieces, judged by the experts' labels at the end of each piece:

| | main | `chord-order` | **this design** | chord always first |
|---|---:|---:|---:|---:|
| acceptable reading first | 78.0% | 79.2% | **79.2%** | 79.1% |
| acceptable reading among the first two | 85.2% | 86.9% | **86.9%** | 86.9% |
| acceptable chord first | 86.0% | 87.2% | **87.3%** | 87.2% |
| acceptable key first | 91.4% | 91.7% | **91.6%** | 91.3% |
| doubtful readings before the first acceptable one | 0.43 | 0.32 | **0.32** | 0.32 |
| preferred: an acceptable reading | 85.8% | 86.2% | **86.2%** | 86.1% |
| preferred: doubtful readings a moment | 0.55 | 0.54 | **0.54** | 0.54 |
| preferred: the experts' shared reading | 75.6% | 76.3% | **76.3%** | 76.1% |
| preferred: both experts' keys | 47.9% | 47.9% | **48.0%** | 47.3% |

- **Against main,** nearly all the gain comes from adding up, which `chord-order` already does.
- **Against `chord-order`,** the whole reading gains 0.02 points (0.00 to 0.05) and the chord 0.06 (0.04 to 0.09). The key loses 0.05 (0.03 to 0.07).
- **Chord always first** loses 0.10 points for the whole reading (0.05 to 0.14) and 0.31 for the key.
- **A separate limit for each question** is no better than the present limit on the sum: at about as many doubtful readings, it keeps an acceptable one as often.

**The blind test.** The labels helped to find the rule, so they can't confirm it. Two AI judges heard 60 new places where the sum and the better chord disagree, without knowing which was which.

| The notes | Places | Better chord judged ahead | Sum judged ahead | Better chord wrong | Sum wrong |
|---|---:|---:|---:|---:|---:|
| state the better chord in full | 22 | **59%** | 25% | 25% | 59% |
| speak for it, but not in full | 16 | 22% | **59%** | 62% | 34% |
| leave it open | 22 | 14% | **75%** | 73% | 23% |

The first and last rows come out as we expected. The middle one was open, and it shows that the chord must be stated in full. The samples are small: in the first row the better chord leads by 34 points, but the interval runs from −2 to 68, so the lead isn't quite certain. The judges are of the same family as the agent that develops harmo.

- **Mended.** In Beethoven's quartet Op. 18 No. 3, iii, m. 25, G–B–E♯ lasts a whole bar and opens out to F♯. The sum puts IV in D first. The design puts the Italian sixth in B minor first, and both judges called it good and IV wrong.
- **Made worse.** In Wolf's "Waldmädchen", m. 131, C–E–G moves to and from G major, with an A♯ that only decorates B. Together they spell a German sixth in E minor, which the design now puts first. Both judges heard IV in G.

## What it doesn't solve

- **The right answer is sometimes not on the list.** In Beethoven's *Pathétique*, i, m. 104, E♭⁷ over D♭ begins while the music is in E♭. That is V⁴₂/IV in E♭, but at first harmo offers the chord only in other keys, such as V⁴₂ in A♭. The best chord named in the best key is missing at 1.8% of the music. At a third of those places both answers are acceptable. This looks like the more useful next step.
- **An augmented sixth says nothing about the key.** The key model counts triads and seventh chords only, though an augmented sixth can "make it clear to the listener that a modulation has, in fact, occurred" (Kostka, Payne and Almén 2023, p. 383).
- **The sum trades key against chord one for one.** The key model treats each half bar as fresh evidence, so it sounds surer than it is. We found no source for another rate, and didn't fit one.

## What I recommend

Take `chord-order` as the base and add the rule. The figures don't call for it: `chord-order` alone does as well. Its value is that the key never hides a chord stated in full, and that `harmo explain` can say "the notes state this chord" or "the notes leave two chords open, and the key decides".

A build would still need a full run, the readings judged two bars after each moment, and the time it takes. This trial covers only the end of the piece.

The places judged, the verdicts and the plan are in `tools/practical/separate-questions/`.

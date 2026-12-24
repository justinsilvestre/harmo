# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them.

We check the readings against analyses written by music experts. Most figures below are shares of the music's length.

## How good the readings are

We sort each reading into five groups, by what the textbooks say of the way it differs from the expert's:

- **Right:** the label an expert wrote.
- **Same reading, written differently:** the expert's reading in another notation, for example a cadential six-four written as the tonic six-four, I64, where the expert wrote V64.
- **A defensible alternative:** another answer to a question the textbooks leave open, where the notes allow it, such as placing a key change a chord earlier, or V7 where the expert wrote V for a chord whose seventh sounds only briefly.
- **Against a tendency:** a reading the textbooks call less usual rather than wrong, such as a whole passage in the parallel minor where a single borrowed chord is more usual.
- **Unexplained:** a difference that no source accounts for, or one against what the sources fix. Not all of these are mistakes; many are readings a musician would also accept.

The first three groups are acceptable.

| | Right | Written differently | Defensible | Tendency | Unexplained |
|---|---:|---:|---:|---:|---:|
| The best of the readings it offers at the end of the piece, 5.8 on average | 77% | 1% | 14% | 0% | 8% |
| Every reading it offers at the end of the piece | 13% | 0% | 21% | 2% | 63% |
| The best of the readings it offers two bars after each moment, 5.4 on average | 76% | 1% | 14% | 0% | 8% |

We judge the readings offered for each moment at the end of the piece, once all of it has been heard, since the aim is a complete analysis. The first row takes the best of them. The second counts every one of them on its own, so its shares are of all the readings offered rather than of the music. The third is a second check: it takes the best of the readings offered two bars after each moment, which shows how the engine does while it is still listening. It does about as well at both: one of its readings is acceptable for 91.8% of the music at the end of the piece, and for 91.3% two bars after each moment.

These are the 975 pieces we develop on. On 60 pieces held back for testing, the best of the readings offered at the end is 71% right and 10% unexplained.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for 5.9% of the music, and none has an acceptable key for 2.1%.
- **Some of the readings it offers are poor.** Of all the readings it offers at the end, 63% are unexplained, which matters if a student is shown them as plausible.
- **Where two experts disagree, it often offers only one of their readings.** On the 150 pieces with two analyses, where the experts differ, it offers both their keys for 83% of the music, both their chords for 37%, and both whole labels for 41%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for 84.4% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for 89.6%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For 6.6% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for 87% of these moments, against 92% elsewhere.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.

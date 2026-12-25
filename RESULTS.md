# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them.

We check the readings against analyses written by music experts. Most figures below are shares of the music's length.

## How good the readings are

We sort each reading into five groups, by what the textbooks say of the way it differs from the expert's:

- **Right:** the label an expert wrote.
- **Same reading, written differently:** the expert's reading in another notation, for example a cadential six-four written as the tonic six-four, I64, where the expert wrote V64.
- **A defensible alternative:** another answer to a question the textbooks leave open, where the notes allow it, such as placing a key change a chord earlier, or V7 where the expert wrote V for a chord whose seventh enters partway through.
- **Against a tendency:** a reading the textbooks call less usual rather than wrong, such as a whole passage in the parallel minor where a single borrowed chord is more usual.
- **Unexplained:** a difference that no source accounts for, or one against what the sources fix. This is a ceiling on what is wrong, not a count of mistakes. To see how many are wrong, two AI judges each read 40 of them without knowing how we had sorted them (`tools/practical/earned/scheme10/readings`). Both called 26 wrong, and one of the two called 4 more wrong.

The first three groups are acceptable.

| | Right | Written differently | Defensible | Tendency | Unexplained |
|---|---:|---:|---:|---:|---:|
| The best of the readings it offers at the end of the piece, 5.8 on average | 78% | 1% | 12% | 1% | 9% |
| Every reading it offers at the end of the piece | 14% | 0% | 13% | 3% | 70% |
| The best of the readings it offers two bars after each moment, 5.3 on average | 77% | 1% | 12% | 1% | 9% |

We judge the readings offered for each moment at the end of the piece, once all of it has been heard, since the aim is a complete analysis. The first row takes the best of them. The second counts every one of them on its own, so its shares are of all the readings offered rather than of the music. The third is a second check: it takes the best of the readings offered two bars after each moment, which shows how the engine does while it is still listening. It does about as well at both: one of its readings is acceptable for 90.7% of the music at the end of the piece, and for 90.2% two bars after each moment.

These are the 975 pieces we develop on. On 60 pieces held back for testing, the best of the readings offered at the end is 71% right and 11% unexplained.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for 6.8% of the music, and none has an acceptable key for 2.3%.
- **Some of the readings it offers are doubtful.** Of all the readings it offers at the end, 70% are unexplained. Of the 40 that two AI judges read (above), both judges found only one as good as the expert's. That matters if a student is shown them as plausible. Readings that no comparison tells apart share a rank. Of the doubtful readings, 7.7% are ranked above every acceptable reading at their moment, 0.4% level with the first acceptable one, 79.8% below it, and 12.1% are at moments where nothing acceptable is offered. For 22.3% of the music the first rank holds only doubtful readings: 13.9% where an acceptable reading is offered further down, and 8.4% where none is. Counting readings in one rank as level, 18.7% of the doubtful readings are ranked above at least one acceptable reading of their moment, and 27.7% of the acceptable readings are ranked below at least one doubtful reading.
- **Where two experts disagree, it often offers only one of their readings.** On the 150 pieces with two analyses, where the experts differ, it offers both their keys for 84% of the music, both their chords for 37%, and both whole labels for 42%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for 84.9% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for 89.9%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For 6.6% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for 79% of these moments, against 92% elsewhere.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's. harmo is meant to offer several readings of a moment, so for this comparison alone we take the one it lists first at the end of the piece. We do not claim that reading is the one to prefer.

Counted the way AugmentedNet counts, on the six collections it reports, harmo's first reading is exactly the expert's label for 47.8% of the music, against AugmentedNet's 46.4%. On all 60 test pieces it is 48.9%. Some of the experts' labels are corrected here; on the labels as published, harmo's figure is 45.6% (from a fixed run on 24 December 2026). On the key alone AugmentedNet is ahead, 82.9% to 77.6%. Overall the two are about level.

| Collection | harmo, whole label | AugmentedNet, whole label | harmo, key alone | AugmentedNet, key alone |
|---|---:|---:|---:|---:|
| Songs, chorales and madrigals | 58.4% | 56.4% | 74.9% | 81.8% |
| Beethoven string quartets | 44.9% | 44.5% | 76.7% | 83.6% |
| Bach, The Well-Tempered Clavier | 40.3% | 46.2% | 71.2% | 77.2% |
| Haydn string quartets, Op. 20 | 40.8% | 48.6% | 69.9% | 81.2% |
| Mozart and Beethoven variations | 49.9% | 42.6% | 82.9% | 88.7% |
| Beethoven piano sonatas, first movements | 47.0% | 45.4% | 78.4% | 85.0% |
| Mozart piano sonatas | 57.0% | – | 87.8% | – |
| The six collections AugmentedNet reports | 47.8% | 46.4% | 77.6% | 82.9% |

A dash means AugmentedNet reports no figure for that collection. For the variations, both analyses of each piece count, as AugmentedNet counts them.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.

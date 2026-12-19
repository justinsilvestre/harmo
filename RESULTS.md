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
| The best of the readings it offers as it hears each moment, 16.8 on average | 75% | 1% | 15% | 0% | 9% |
| The best of the readings it still offers two bars later, 13.2 on average | 76% | 1% | 15% | 0% | 9% |
| Every reading it still offers two bars later | 6% | 0% | 14% | 1% | 79% |

The first two rows take, at each moment, the best of the readings offered for it. The last row counts every reading offered, each on its own, so its shares are of all the readings offered rather than of the music.

These are the 975 pieces we develop on. On 60 pieces held back for testing, the best of the readings still offered two bars later is 69% right and 11% unexplained.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** Two bars after a moment, none of its readings has an acceptable chord for 6.2% of the music, and none has an acceptable key for 2.4%.
- **Some of the readings it offers are poor.** Of every reading it still offers two bars later, 79% are unexplained, which matters if a student is shown them as plausible.
- **It drops most of its readings within two bars.** Two quarter notes after a moment, it offers 16.8 readings of it on average; two bars later, 13.2.
- **Where two experts disagree, it often offers only one of their readings.** On the 150 pieces with two analyses, where the experts differ, it offers both their keys for 84% of the music, both their chords for 39%, and both whole labels for 42%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it still offers two bars later is right or written differently for 82.1% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for 86.5%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For 6.6% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for 86% of these moments, against 92% elsewhere.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's, on the 60 test pieces. To compare, we take one of our engine's readings at each moment: the reading ranked first once the whole piece is heard, which is the first of the readings it still holds at the end. Nothing in the engine prefers it to the others it offers, so this comparison stands for one of them and leaves out the rest. On this measure the engine is right for 8% of the music, and higher than AugmentedNet on 0 of the 6 collections it reports.

| Collection | harmo | AugmentedNet |
|---|---:|---:|
| Songs, chorales and madrigals | 8% | 56% |
| Beethoven string quartets | 7% | 44% |
| Mozart piano sonatas | 6% | – |
| Bach, The Well-Tempered Clavier | 5% | 46% |
| Haydn string quartets, Op. 20 | 7% | 49% |
| Mozart and Beethoven variations | 8% | 43% |
| Beethoven piano sonatas, first movements | 11% | 45% |

A dash means AugmentedNet reports no figure for that collection.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.

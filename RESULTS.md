# Results

harmo reads a score from beginning to end, the way a listener hears it, and labels the harmony: the key at each point, and each chord as a Roman numeral in that key. Where more than one reading fits the music, it offers each of them.

We check the readings against analyses written by music experts. Most figures below are shares of the music's length. The figures on the readings cover chords and keys only; [cadences, phrase endings and key changes](#cadences-phrase-endings-and-key-changes) are checked separately, further down.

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
| The best of the readings it offers at the end of the piece, 6.7 on average | 81% | 1% | 11% | 1% | 7% |
| Every reading it offers at the end of the piece | 12% | 0% | 13% | 3% | 72% |
| The best of the readings it offers two bars after each moment, 6.3 on average | 80% | 1% | 11% | 1% | 7% |

We judge the readings offered for each moment at the end of the piece, once all of it has been heard, since the aim is a complete analysis. The first row takes the best of them. The second counts every one of them on its own, so its shares are of all the readings offered rather than of the music. The third is a second check: it takes the best of the readings offered two bars after each moment, which shows how the engine does while it is still listening. It does about as well at both: one of its readings is acceptable for 92.4% of the music at the end of the piece, and for 92.0% two bars after each moment.

These are the 975 pieces we develop on. On 60 pieces held back for testing, the best of the readings offered at the end is 75% right and 8% unexplained.

## The readings it prefers

Some of the readings offered have a good reason of their own, and harmo marks them as preferred. The first fits the music best; the others have something else to be said for them, for example that the chord of the strong beat goes on under a passing chord. The rest are possible, which doesn't mean wrong. [The design](docs/design/preferred-readings.md) gives the rule and its sources.

| | Readings a moment | Doubtful a moment | An acceptable reading | The experts' shared reading | Both experts' readings | Both experts' keys |
|---|---:|---:|---:|---:|---:|---:|
| All the readings offered | 6.7 | 5.05 | 93.2% | 86.6% | 39.6% | 86.7% |
| The readings preferred | 1.6 | 0.55 | 85.8% | 75.6% | 12.9% | 47.9% |

A preferred reading is more often right: 34% of the preferred readings are doubtful, against 75% of all those offered, so most of them are acceptable. The price is that for 7.5% of the music an acceptable reading is offered only as a possible one. Marking readings changes nothing in what is offered, so the fall in doubtful readings is not a gain in correct ones.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for 5.7% of the music, and none has an acceptable key for 1.5%.
- **Some of the readings it offers are doubtful.** Of all the readings it offers at the end, 72% are unexplained. Of the 40 that two AI judges read (above), both judges found only one as good as the expert's. That matters if a student is shown them as plausible. Readings that no comparison tells apart share a rank. Of the doubtful readings, 7.9% are ranked above every acceptable reading at their moment, 0.4% level with the first acceptable one, 81.6% below it, and 10.2% are at moments where nothing acceptable is offered. For 21.5% of the music the first rank holds only doubtful readings: 14.7% where an acceptable reading is offered further down, and 6.8% where none is. Counting readings in one rank as level, 20.7% of the doubtful readings are ranked above at least one acceptable reading of their moment, and 31.1% of the acceptable readings are ranked below at least one doubtful reading.
- **Where two experts disagree, it often offers only one of their readings.** On the 150 pieces with two analyses, where the experts differ, it offers both their keys for 87% of the music, both their chords for 42%, and both whole labels for 46%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for 86.6% of the music; leaving out the Mozart and Beethoven variations, whose analyses carry errors at many cadences, for 91.6%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For 6.6% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for 81% of these moments, against 93% elsewhere.

## Cadences, phrase endings and key changes

The figures above are about chords and keys. harmo also marks where a phrase ends, what kind of cadence ends it (perfect, imperfect, half or deceptive), and where the key changes. We check these on the 975 pieces we develop on, against the experts' labels, in the readings it offers at the end of the piece. A label counts as found when some reading it offers has the same event within a quarter note of it; a key change must also be between the same two keys.

How many of the experts' labels we find (the number of labels is in brackets):

| Collection | Perfect | Imperfect | Half | Deceptive | Phrase endings | Key changes |
|---|---:|---:|---:|---:|---:|---:|
| Beethoven string quartets | – | – | – | – | – | 25% (771) |
| Beethoven piano sonatas, first movements | 75% (108) | 20% (65) | 51% (69) | 0% (3) | 41% (272) | 30% (471) |
| Early choral | – | – | – | – | 98% (2072) | 38% (2196) |
| Haydn string quartets, Op. 20 | – | – | – | – | – | 25% (89) |
| Mozart piano sonatas | 82% (464) | 73% (62) | 57% (346) | 18% (34) | 48% (921) | 37% (250) |
| OpenScore Lieder | – | – | – | – | – | 29% (288) |
| Mozart and Beethoven variations | – | – | – | – | 38% (937) | 34% (61) |
| Textbooks | – | – | – | – | – | 27% (351) |
| Songs, chorales and madrigals | – | – | – | – | 99% (92) | 27% (1023) |
| Bach, The Well-Tempered Clavier | – | – | – | – | – | 34% (122) |
| All of these | 80% (572) | 46% (127) | 56% (415) | 16% (37) | 71% (4294) | 32% (5622) |

How much of what we offer matches none of the experts' labels (in brackets, the number of offers: an event offered at several moments of the piece counts at each):

| Collection | Perfect | Imperfect | Half | Deceptive | Phrase endings | Key changes |
|---|---:|---:|---:|---:|---:|---:|
| Beethoven string quartets | – | – | – | – | – | 94% (50777) |
| Beethoven piano sonatas, first movements | 40% (137) | 77% (56) | 88% (352) | 100% (5) | 67% (344) | 95% (22844) |
| Early choral | – | – | – | – | 7% (2220) | 89% (24032) |
| Haydn string quartets, Op. 20 | – | – | – | – | – | 92% (10049) |
| Mozart piano sonatas | 33% (563) | 86% (333) | 81% (1266) | 75% (24) | 52% (953) | 92% (28507) |
| OpenScore Lieder | – | – | – | – | – | 89% (7074) |
| Mozart and Beethoven variations | – | – | – | – | 60% (1005) | 89% (22025) |
| Textbooks | – | – | – | – | – | 91% (1926) |
| Songs, chorales and madrigals | – | – | – | – | 7% (101) | 94% (21738) |
| Bach, The Well-Tempered Clavier | – | – | – | – | – | 95% (4694) |
| All of these | 34% (700) | 85% (389) | 82% (1618) | 79% (29) | 32% (4623) | 92% (193666) |

A dash means the collection has no labels of that kind. Only some collections carry them, so most pieces are not in the first five columns. Collections with fewer than ten pieces are left out of the tables. For a key change, "matches none" leaves out the changes an expert marks as a brief excursion to the new key; by luck alone, 8.6% of the key changes would be found, because a change is offered over a stretch of the piece. On the 60 test pieces, we find 47% (611) of the cadence and phrase-ending labels, and 28% (502) of the key changes.

These figures cannot say how good the cadences are. The experts leave out real cadences, so an event that matches none of their labels is not necessarily wrong. The same holds for key changes and phrase endings. The figures show how far we agree with the experts, and no more.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's. harmo is meant to offer several readings of a moment, so for this comparison alone we take the one it lists first at the end of the piece. We do not claim that reading is the one to prefer.

Counted the way AugmentedNet counts, on the six collections it reports, harmo's first reading is exactly the expert's label for 49.1% of the music, against AugmentedNet's 46.4%. On all 60 test pieces it is 49.9%. Some of the experts' labels are corrected here. On the labels as published, on which AugmentedNet was scored, harmo's figure is 47.1% (from a fixed run on 26 December 2026), and the two are about level. On the key alone AugmentedNet is ahead, 82.9% to 79.2%.

| Collection | harmo, whole label | AugmentedNet, whole label | harmo, key alone | AugmentedNet, key alone |
|---|---:|---:|---:|---:|
| Songs, chorales and madrigals | 59.3% | 56.4% | 76.9% | 81.8% |
| Beethoven string quartets | 46.8% | 44.5% | 80.0% | 83.6% |
| Bach, The Well-Tempered Clavier | 40.8% | 46.2% | 72.0% | 77.2% |
| Haydn string quartets, Op. 20 | 41.0% | 48.6% | 70.3% | 81.2% |
| Mozart and Beethoven variations | 50.9% | 42.6% | 83.3% | 88.7% |
| Beethoven piano sonatas, first movements | 48.2% | 45.4% | 79.1% | 85.0% |
| Mozart piano sonatas | 56.5% | – | 87.4% | – |
| The six collections AugmentedNet reports | 49.1% | 46.4% | 79.2% | 82.9% |

A dash means AugmentedNet reports no figure for that collection. For the variations, both analyses of each piece count, as AugmentedNet counts them.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.

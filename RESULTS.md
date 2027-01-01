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
| The best of the readings it offers at the end of the piece, 7.3 on average | 85% | 1% | 8% | 1% | 5% |
| Every reading it offers at the end of the piece | 12% | 0% | 13% | 3% | 72% |
| The best of the readings it offers two bars after each moment, 6.7 on average | 84% | 1% | 8% | 1% | 6% |

We judge the readings offered for each moment at the end of the piece, once all of it has been heard, since the aim is a complete analysis. The first row takes the best of them. The second counts every one of them on its own, so its shares are of all the readings offered rather than of the music. The third is a second check: it takes the best of the readings offered two bars after each moment, which shows how the engine does while it is still listening. It does about as well at both: one of its readings is acceptable for 94.3% of the music at the end of the piece, and for 93.8% two bars after each moment.

These are the 975 pieces we develop on. On 60 pieces held back for testing, the best of the readings offered at the end is 81% right and 6% unexplained.

## The readings it prefers

Some of the readings offered have a good reason of their own, and harmo marks them as preferred. The first fits the music best; the others have something else to be said for them, for example that the chord of the strong beat goes on under a passing chord. The rest are possible, which doesn't mean wrong. [The design](docs/design/preferred-readings.md) gives the rule and its sources.

| | Readings a moment | Doubtful a moment | An acceptable reading | The experts' shared reading | Both experts' readings | Both experts' keys |
|---|---:|---:|---:|---:|---:|---:|
| All the readings offered | 7.3 | 5.48 | 94.9% | 92.6% | 48.8% | 88.3% |
| The readings preferred | 1.6 | 0.52 | 88.1% | 80.4% | 14.0% | 47.0% |

A preferred reading is more often right: 32% of the preferred readings are doubtful, against 75% of all those offered, so most of them are acceptable. The price is that for 6.8% of the music an acceptable reading is offered only as a possible one. Marking readings changes nothing in what is offered, so the fall in doubtful readings is not a gain in correct ones.

## Where it is weak

- **Where nothing it offers is acceptable, the chord is usually the problem, not the key.** None of its readings has an acceptable chord for 4.1% of the music, and none has an acceptable key for 1.2%.
- **Some of the readings it offers are doubtful.** Of all the readings it offers at the end, 72% are unexplained. Of the 40 that two AI judges read (above), both judges found only one as good as the expert's. That matters if a student is shown them as plausible. Readings that no comparison tells apart share a rank. Of the doubtful readings, 5.5% are ranked above every acceptable reading at their moment, 0.2% level with the first acceptable one, 86.6% below it, and 7.7% are at moments where nothing acceptable is offered. For 17.9% of the music the first rank holds only doubtful readings: 12.8% where an acceptable reading is offered further down, and 5.1% where none is. Counting readings in one rank as level, 19.1% of the doubtful readings are ranked above at least one acceptable reading of their moment, and 30.6% of the acceptable readings are ranked below at least one doubtful reading.
- **Where two experts disagree, it offers both their readings for only about half of the music.** On the 150 pieces with two analyses, where the experts differ, it offers both their keys for 89% of the music, both their chords for 52%, and both whole labels for 55%.
- **Where two experts agree, it sometimes misses their reading.** On the pieces we develop on, where two experts give the same label, one of the readings it offers at the end is right or written differently for 92.6% of the music; without the Mozart and Beethoven variations, for 95.7%. The misses there are among its clearest faults: the experts agree, and the label is usually plain from the notes.
- **Where the notes state no chord, the harmony is harder to read, and we count it apart.** For 6.6% of the music only a single line, octaves or two voices sound, and they hold no complete chord within a beat; the harmony there is implied rather than stated, and several readings may fit. A good reading is offered for 87% of these moments, against 95% elsewhere.

## Beside a third expert

Where two experts give exactly the same label, how often would a third expert give it too? We take the square root of how often two experts agree, which assumes that each works independently ([how we measure](docs/measures.md#third-expert)). harmo offers a list and an expert gives one reading, so harmo should offer the shared label at least that often. For the order the comparison is strict, since harmo can rank only one reading first. These are the pieces we develop on that have two analyses; where the two agree, the last four columns give how often harmo does each thing.

| | Experts agree | A third expert | Offered, also written differently | Offered exactly | Before any doubtful reading | Ranked first |
|---|---:|---:|---:|---:|---:|---:|
| Bach chorales | 91.6% | 95.7% | 97.6% | 97.5% | 86.4% | 78.9% |
| Mozart piano sonatas | 80.0% | 89.5% | 95.0% | 94.9% | 81.5% | 73.7% |
| Mozart and Beethoven variations | 87.2% | 93.4% | 89.0% | 87.4% | 72.7% | 64.2% |
| Together | 84.7% | 92.0% | 92.6% | 91.8% | 78.2% | 70.1% |

## Cadences, phrase endings and key changes

The figures above are about chords and keys. harmo also marks where a phrase ends, what kind of cadence ends it (perfect, imperfect, half or deceptive), and where the key changes. We check these on the 975 pieces we develop on, against the experts' labels, in the readings it offers at the end of the piece. A label counts as found when some reading it offers has the same event within a quarter note of it; a key change must also be between the same two keys.

How many of the experts' labels we find (the number of labels is in brackets):

| Collection | Perfect | Imperfect | Half | Deceptive | Phrase endings | Key changes |
|---|---:|---:|---:|---:|---:|---:|
| Beethoven string quartets | – | – | – | – | – | 25% (771) |
| Beethoven piano sonatas, first movements | 75% (108) | 22% (65) | 49% (69) | 0% (3) | 41% (272) | 30% (471) |
| Early choral | – | – | – | – | 98% (2072) | 38% (2196) |
| Haydn string quartets, Op. 20 | – | – | – | – | – | 22% (89) |
| Mozart piano sonatas | 83% (464) | 76% (62) | 58% (346) | 21% (34) | 48% (921) | 38% (250) |
| OpenScore Lieder | – | – | – | – | – | 28% (288) |
| Mozart and Beethoven variations | – | – | – | – | 39% (937) | 33% (61) |
| Textbooks | – | – | – | – | – | 27% (351) |
| Songs, chorales and madrigals | – | – | – | – | 99% (92) | 27% (1023) |
| Bach, The Well-Tempered Clavier | – | – | – | – | – | 34% (122) |
| All of these | 81% (572) | 48% (127) | 57% (415) | 19% (37) | 71% (4294) | 32% (5622) |

How much of what we offer matches none of the experts' labels (in brackets, the number of offers: an event offered at several moments of the piece counts at each):

| Collection | Perfect | Imperfect | Half | Deceptive | Phrase endings | Key changes |
|---|---:|---:|---:|---:|---:|---:|
| Beethoven string quartets | – | – | – | – | – | 94% (50165) |
| Beethoven piano sonatas, first movements | 40% (136) | 76% (59) | 88% (349) | 100% (5) | 67% (343) | 95% (22978) |
| Early choral | – | – | – | – | 7% (2220) | 89% (23718) |
| Haydn string quartets, Op. 20 | – | – | – | – | – | 92% (9896) |
| Mozart piano sonatas | 33% (580) | 87% (362) | 80% (1242) | 72% (25) | 52% (963) | 93% (28843) |
| OpenScore Lieder | – | – | – | – | – | 89% (6990) |
| Mozart and Beethoven variations | – | – | – | – | 61% (1019) | 90% (22123) |
| Textbooks | – | – | – | – | – | 91% (1916) |
| Songs, chorales and madrigals | – | – | – | – | 7% (101) | 94% (21692) |
| Bach, The Well-Tempered Clavier | – | – | – | – | – | 96% (4636) |
| All of these | 34% (716) | 85% (421) | 82% (1591) | 77% (30) | 33% (4646) | 93% (192957) |

A dash means the collection has no labels of that kind. Only some collections carry them, so most pieces are not in the first five columns. Collections with fewer than ten pieces are left out of the tables. For a key change, "matches none" leaves out the changes an expert marks as a brief excursion to the new key; by luck alone, 8.5% of the key changes would be found, because a change is offered over a stretch of the piece. On the 60 test pieces, we find 47% (611) of the cadence and phrase-ending labels, and 28% (502) of the key changes.

These figures cannot say how good the cadences are. The experts leave out real cadences, so an event that matches none of their labels is not necessarily wrong. The same holds for key changes and phrase endings. The figures show how far we agree with the experts, and no more.

## Compared with other systems

AugmentedNet, a neural network trained for the same task, gives one label for each moment and reports how often it is exactly the expert's. harmo is meant to offer several readings of a moment, so for this comparison alone we take the one it lists first at the end of the piece. We do not claim that reading is the one to prefer.

Counted the way AugmentedNet counts, on the six collections it reports, harmo's first reading is exactly the expert's label for 52.6% of the music, against AugmentedNet's 46.4%. On all 60 test pieces it is 53.4%. Some of the experts' labels are corrected here. Among them are chords of the variations that were lost when the analyses were converted to another format, which we have put back. On the labels as published, on which AugmentedNet was scored, harmo's figure is 50.1% (from a fixed run on 1 January 2027), still ahead of AugmentedNet. On the key alone AugmentedNet is ahead, 82.9% to 80.1%.

| Collection | harmo, whole label | AugmentedNet, whole label | harmo, key alone | AugmentedNet, key alone |
|---|---:|---:|---:|---:|
| Songs, chorales and madrigals | 60.2% | 56.4% | 77.1% | 81.8% |
| Beethoven string quartets | 49.3% | 44.5% | 80.0% | 83.6% |
| Bach, The Well-Tempered Clavier | 46.4% | 46.2% | 74.6% | 77.2% |
| Haydn string quartets, Op. 20 | 43.2% | 48.6% | 69.6% | 81.2% |
| Mozart and Beethoven variations | 57.1% | 42.6% | 83.1% | 88.7% |
| Beethoven piano sonatas, first movements | 52.2% | 45.4% | 82.4% | 85.0% |
| Mozart piano sonatas | 61.5% | – | 88.4% | – |
| The six collections AugmentedNet reports | 52.6% | 46.4% | 80.1% | 82.9% |

A dash means AugmentedNet reports no figure for that collection. For the variations, both analyses of each piece count, as AugmentedNet counts them.

## How these figures are made

The expert analyses come from published collections: Bach's chorales, the piano sonatas of Mozart and Beethoven, string quartets, songs, and others. We compare each reading with the expert's label at every thirty-second note, so a chord that lasts longer counts for more. Every reading is put in its group by the same rules, whatever its place in the list. [How we measure](docs/measures.md) says what each group means; the rules that decide what counts as written differently or defensible, with the sources behind each, are in [measures.md](docs/measures.md#practical-verdicts).

All figures on this page are produced by `harmo results`; the numbers change each time it runs, and the text is not edited by hand.

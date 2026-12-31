# How a passage is written down

One YAML file per passage, named after its `id`. It records what the author says about the passage, in our own words, with the page. It never says anything about harmo.

```yaml
id: kpa-18-4                      # source, page or example
source: Kostka, Payne and Almén 2023
page: "304"                       # null for an analyst's note in a corpus
example: "18-4"                   # or null
piece: Mozart, Viennese Sonatina no. 6, ii
bars: "1-8"                       # as the author numbers them
score: {corpus: textbooks-kostka-stefan-tonal-harmony-ex18-4}
# or {data: sources/…/score.mxl}, a file under data/ that is no piece of the manifest
# or {file: kpa-18-4.musicxml}, written for this set from the printed notes
score_unconfirmed: null             # or what of the score no independent source confirms; left out where all is confirmed
bar_note: "bar 5 of the book is measure 6 of the file"     # or null
kinds: [change of key, common chord]
account: >                        # the author's reasoning from start to end, 1 to 4 sentences
  …
moments:
  - at: "6.1"                     # measure.beat in the score file, beats in quarter notes from 1
    to: "7.1"                     # where the reading stops holding (exclusive); `end` for the end of the score; null for this moment only
    asks: reading                 # reading (chord and key), key, or chord
    accepts:                      # every reading the author accepts, the one they prefer first
      - {reading: "IV in C", stands: chosen}        # chosen, or equal where the author doesn't choose
      - {reading: "I in F", stands: also possible}
    argued_against: ["viio6/V in C"]                 # only readings the author names and turns down
    stated: words                 # words, label (a numeral under the notes) or diagram
    sure: true                    # false if you had to infer something; then say what in `doubt`
    doubt: null
    reasons:
      - {kind: fits one key better, says: "…in our words…", page: "304", points_to: "6.1"}
    decorates: null               # or {reading: "V in C", how: passing}: the author hears the chord at this moment
                                  # only as a decoration of that chord; `accepts` then names the main chord first
                                  # and, where the author names it, the decorating chord as `also possible`
reconsiders:                      # only where the author changes the reading of something heard earlier
  - at: "3.1"
    first: "I in C"               # null where the author only says that it was uncertain
    then: "IV in G"
    once: "3.4"                   # the moment by which the new reading is reached
    because: {kind: dominant of the new key, says: "…", page: "248"}
quote: "at most 25 words, exact"  # the words that show the reading best
# written by the scripts that divided the set:
seen_before: false                # whether the piece was worked on before
pattern: some-pattern             # what the passage is an example of, from patterns.yaml
also_shows: []                    # other patterns that it shows as well
test_piece: true                  # only on pieces of the benchmark's test split
```

**Readings** are written `FIGURE in KEY`: figures as `V65`, `viio7/V`, `iiø65`, `bII6`, `It6`, `Ger65`, `Fr43`, `I64`; keys as `C` (major), `c` (minor), `Bb`, `f#`. The cadential six-four is always written `I64` (`i64` in minor), also where the author writes V64 with its resolution; `V64` is a real dominant in second inversion. For `asks: key` write only the key (`G`), for `asks: chord` only the chord by root, quality and bass (`F# dim7 / A`).

**Passing chords.** A chord that passes between two different chords decorates neither of them, so `decorates` stays null and the chord's own name is `chosen`. Where it passes within one chord that goes on, `decorates` names that chord.

**Kinds of passage** (one to three): change of key, common chord, tonicization or modulation, opening key, sequence, main and decorating chords, six-four, chord named by its resolution, incomplete or broken chord, nonchord tones, bass and inversion, pedal, altered chord, change of mode, enharmonic, cadence, unaccompanied melody, other.

**Kinds of reason:**

| About the key | It says that… |
| --- | --- |
| dominant of the new key | the new key's dominant or leading tone arrives |
| cadence confirms | a cadence settles the key |
| no cadence | no cadence settles it |
| too brief | it lasts too short a time to be a key |
| lasts | it lasts long enough |
| old key returns | the main key comes back soon |
| fits one key better | the chords are more natural or more usual in one key |
| in both keys | the chord belongs to both keys |
| notes of the scale | the accidentals or scale degrees point to the key |
| key held so far | a key already heard goes on unless something changes it |
| starts or ends the phrase | a phrase or section begins or ends on the tonic |
| goal | the music is heading for this key or chord |

| About the chord | It says that… |
| --- | --- |
| notes make the chord | the notes that sound make up this chord |
| resolution | the reading depends on what the chord or one of its notes goes on to |
| spelling | the reading depends on the way the notes are written |
| bass | the reading depends on which note is, or is implied in, the bass |
| implied note | a note not sounding is understood |
| strong or weak beat | the reading depends on the place in the bar |
| length | the reading depends on how long the chord lasts, or how fast the harmony changes |
| by step | the notes move by step, as passing or neighbor notes |
| same chord on both sides | the chord returns after it |
| broken chord | notes sounding one after another make one chord |
| usual progression | the succession of chords is the usual one |
| unusual progression | another reading would make an unusual succession |
| cadential role | it is part of a cadence |
| pedal | a held note doesn't belong to the chords over it |
| emphasis | the reading depends on loudness, register, texture or a climax |

| About either | It says that… |
| --- | --- |
| sequence | the reading follows the pattern of a sequence |
| like passage | the reading depends on the same music elsewhere |
| tempo | the reading depends on the speed |
| other | say what |

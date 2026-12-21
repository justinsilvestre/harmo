# Design: what a listener holds at each moment

*This is the design of harmo's search: a model of a listener's understanding, taken from the sources, in which events in the notes decide which readings are held. Where the sources leave a point open, the design makes a choice and numbers it as a **decision**. The numbered list at the end gathers the decisions, and the code and `harmo explain` cite them by number. Parts of the design that are not built are marked as such.*

## Summary

A listener does not weigh every chord and key the notes fail to rule out. They hold the key they are in, the chord they hear, and what each note outside that chord may turn out to be, and they consider another reading only when something in the notes points to it. Where the notes so far leave a matter undecided, such as a chord whose third has not yet sounded, they hold one less specific reading ("a chord on D") that becomes more specific as the music goes on, not one reading for each way it could end.

A search that held every reading the notes fail to rule out would hold far more than a listener does: almost every triad is a chord of the key held, and almost every note outside a chord fits some kind of nonchord tone. The model avoids both with one principle: a reading enters only by evidence in the notes, and what the notes have not yet decided is held as one reading, not many.

The sections below give the states a reading can be in, the principles of the model, what a state holds, how the notes are grouped into voices, and then the chord, the key and the cadence: for each, the events that bring a reading into play, settle it or rule it out, each with its source and page.

## Sources

Sources are those of [open-and-determined.md](../open-and-determined.md), cited the same way: Kostka, Payne and Almén 2023 (KPA); Burstein and Straus 2016 (B&S, ebook pages); Caplin 2024; Temperley 2001 and 2007; Condit-Schultz et al. 2018. Also cited:

- Rothstein, *Phrase Rhythm in Tonal Music*, on phrase endings;
- on texture, Davis 2011, "Stream Segregation and Perceived Syncopation" (*Music Theory Online* 17.1), and McAdams, Goodchild and Soden 2022, "A Taxonomy of Orchestral Grouping Effects" (*Music Theory Online* 28.3), both by paragraph; Couturier, Bigo and Levé 2022, "A Dataset of Symbolic Texture Annotations in Mozart Piano Sonatas" (ISMIR 2022), by page;
- on streams within a line, Huron 2001, "Tone and Voice" (*Music Perception* 19.1), Huron 2016, *Voice Leading*, and Bregman 1990, *Auditory Scene Analysis* (1994 paperback), by page;
- on pedal points and polyphonic melody, Aldwell, Schachter and Cadwallader 2019, *Harmony and Voice Leading*, 5th ed. (ASC); Piston, *Harmony*, 1948 and 5th ed. 1987; Caplin 1998, *Classical Form*.

Every page cited was checked against the text of the source.

## Four states of a reading

A **reading** is any part of what is heard that a listener comes to understand: which chord sounds, what a note outside it is, which key the music is in, whether a cadence is under way. Each reading held at a moment is in one of four states.

- **Settled:** the notes heard have decided it. A D major chord is settled once D, F♯ and A have sounded in it.
- **Unsettled:** the notes so far leave it among a few named options, and later notes can decide between them. It is held as one less specific reading: "a chord on D, third not yet heard"; "a note outside the chord, approached by step, its kind not yet shown".
- **Open:** the sources leave the question to the analyst, so either answer is correct even after every note is heard: whether a seventh heard for part of a chord is a member, or whether a short turn to another key is a tonicization or a modulation. An open question stays open and is offered both ways.
- **Contradicted:** the notes rule it out by something the sources fix, such as a member of the chord sounding altered (F♯ against a D minor chord). A contradicted reading leaves play.

The difference between unsettled and open is Temperley's: a passage "interpreted first one way, then another" shows "diachronic (across-time) ambiguity"; one that supports two readings "even from a particular vantage point in time" shows "synchronic (at-one-moment-in-time) ambiguity" (Temperley 2001, p. 219). Temperley's models express both as scores; this model expresses neither as a score. The search leaves the options unranked ([What the model leaves unranked](#what-the-model-leaves-unranked)), and only the order in which the readings offered are listed prefers one to another ([The order of the readings offered](#the-order-of-the-readings-offered)).

A settled reading of an earlier moment may still be heard again in the light of later music (Temperley 2001, pp. 206–207, 215), but only through events the sources name, such as the immediate return to the home key after a cadence in another ([A return to the key before](#applied-chords-a-return-relative-and-parallel-keys)).

## How readings enter, sharpen and leave

Five principles govern every part of the model.

1. **A reading enters only by an event in the notes.** The key held goes on until a sign points to another: "we tend to assume that the current key remains in force, unless there is strong evidence to the contrary. For example, a G major triad in the context of C major will normally be heard as V of C rather than I of G" (Temperley 2007, p. 83). A chord enters where its notes sound. Nothing is held merely because nothing rules it out.
2. **What the notes leave undecided is one unsettled reading.** It names its options and becomes more specific when a note distinguishes them.
3. **An open question does not multiply readings.** Its answers are offered as alternatives, but the reading that carries them is one, because both answers leave the same state for what follows: a span heard as a tonicization of G within C, or as a short modulation to G, leaves the same chords, the same two keys and the same expectations (decision 1).
4. **A reading leaves play when the notes contradict it, or when an unsettled reading becomes more specific and excludes it.** It does not leave because time has passed or because another reading seems likelier; no source gives a time after which an unsupported reading lapses (decision 3).
5. **Interpretations so far that leave the same state are one.** Two histories that hold the same readings now, with the same expectations open, are held once, and the differing pasts are kept beside the state, so that each earlier moment can still be offered as it was heard. Temperley's models keep only "the best analysis of the piece so far ending in" each key (2001, p. 189); this model keeps the rest as the pasts of one state, since which is best is a tendency (decisions 2 and 31).

A **history** here is one interpretation of the music from its start to the current moment; a **past** is a history kept beside a state that another history holds; a **way on** from a state is one way the music went on after it, as a later history held it.

## What a listener state holds

A listener state at a moment holds:
- **the chord**, settled or unsettled, with the members heard and its bass (where it began belongs to the pasts, since the level of detail is open);
- **the notes outside the chord** whose kind their leaving has not yet shown;
- **the home key**, the key the opening settled on;
- **the key held**, and any other key in play, with whether a cadence has confirmed it, and the key before it while it is unconfirmed;
- **the expectations open**: a dominant whose goal has not yet been heard, a cadential six-four whose dominant has not arrived, a cadence under way;
- **the cadences heard**, and whether a phrase ending is in play.

### What a state needs to hold for these rules

The conditions test only the current chord and its notes, the notes outside it, the home key, the key held with any key in play and the key before it, whether a cadence has confirmed the area, and the expectations open. The memory also keeps how long a key area has lasted (`memory.key_held`), which no condition tests, and where the current chord began, which no condition tests either: the level of detail at which a span is labelled is open (B&S p. 331). Under principle 5, neither keeps histories apart. A different chord, key or expectation does.

## Texture: the voices the notes are heard in

The texture analysis groups the notes into the voices a passage implies, before any chord: it takes the notes in lines, and a line that leaps back and forth as more than one voice. It is computed only where the setting `texture_analysis` is on (off by default). No chord condition uses it yet; `harmo explain` reports it, and `harmo probe-texture` compares it with the experts' chords ([commands.md](../commands.md#probes)).

The reason for it is that chords are often stated in succession: "Very often the notes of a chord are stated in sequence rather than simultaneously, as in an arpeggiation" (Temperley 2001, p. 140), and to find the harmony of an arpeggiation one should "imagine the notes as if they were played at the same time" (B&S p. 125). Melodies "belong to, or are computed within, auditory streams, not across them" (McAdams, Goodchild and Soden 2022, [5.2]). The sources' terms are stream segregation (Bregman 1990) and implied polyphony or compound melody (Davis 2011; ASC p. 367 calls it polyphonic melody); what the analysis leaves for the chords is close to a textural reduction (KPA p. 115). In WTC I/1 m. 21, the bass F2 and tenor F3 are held while the upper line plays A3–C4–E4 twice in each half bar, each note stopping as the next is struck: no slice sounds F, A and C together, though the bar states F major.

The texture analysis depends only on the notes, so it is the same for every history and adds nothing to a listener state (principle 5).

### Lines

Polyphonic music "generally consists of several monophonic 'lines'—streams of non-overlapping notes, proximate in pitch" (Temperley 2007, p. 212, note 11). The lines are the parts and voices as written (decision 33). Whether written lines should be joined or split by pitch proximity is open (Temperley 2001, p. 224), and the preferences for it (proximity, few streams, no crossing; pp. 91, 100, 110) are tendencies.

### Implied voices: a line that leaps back and forth

A single line can carry more than one voice: "most instances of compound melody see the line regularly leaping back and forth from one implied voice to the next" (Caplin p. 26, note 86), and the note the line leaps away from is still heard: "A4 and G4 are the basic notes of the melody in mm. 7–8, whereas the D4 is only a quick arpeggiation" (KPA p. 76). The voices a figure implies take part in the voice leading (KPA pp. 135–136).

A note the line leaps away from (by a third or more, the interval of an arpeggiation, KPA p. 189) is heard sounding until the line returns to it, where all of the following hold (decision 34):

- **The line comes back** to the note's pitch, or leaps to a note a step from it, and every note between was reached by leap and lies more than a step from it. In a polyphonic melody "we hear important connections not just from one tone to the next but also among tones that are not immediately consecutive" (ASC p. 367). In an Alberti bass C–G–E–G–C, the C is heard to its return.
- **The line moves on its own.** Every note of the line after the note, up to the return, is struck where no other line strikes a new pitch, and somewhere between the note and its return two successive notes of the line have no note of another line struck between them. Notes that start together group together: "synchronous onsets and offsets were most important" among the cues to one stream (Huron 2016, pp. 168–169), and short notes off the beat "tend to group with the stressed notes that precede or follow them" (Bregman 1990, p. 480). A bass that leaps from chord to chord, with new notes struck above each of its notes, is a bass, not a figure.
- **The pattern of leaps has come round again**: the line came to the note by the same leaps, interval for interval, or it leaps from the return as it first leapt from the note. "The tendency to hear a pattern of alternating pitches as two separate streams increases with the number of repetitions of the pattern" (Temperley 2001, p. 91), and a single leap does not split a line (Bregman 1990, p. 464).

A note struck again in the line ends the figure. The sources also tie the hearing of two streams to tempo (Davis 2011, [8]; Huron 2016, p. 72), which the engine does not read, so no condition uses it.

The voice is heard only from the slice where the pattern comes round, and only once that slice has sounded by the moment's report point (the end of the engine's look-ahead of two quarter notes, [search.md](../search.md)). So an implied voice never brings a later note into an earlier slice. No beat or window bounds the voice; Temperley rejects a chord that decays after its notes stop: "one harmony ends and is immediately replaced by another" (2001, p. 144). An implied voice is heard as sounding, not as a chord tone: which chord it belongs to is for the chord conditions.

In WTC I/1 m. 21 the A3 is heard through C4 and E4 to its return, so F, A and C are heard together at two sixteenths of each half bar.

### Where a turn of a figure ends

A note heard to its return would carry into the next chord where the figure goes on over a new harmony. In Beethoven's op. 14 no. 1/i, m. 76–77, the left hand plays C3–E3–G3–C4 on each beat and then B2–E3–G3–B3: the last C4 of m. 76 returns only at the B3 of m. 77, and would be heard over E minor. The sources hear each turn of a figure as one sonority, replaced as a whole by the next (Temperley 2001, p. 144); an accompaniment figure is a bass with "inner voices that are simply filling in the chords" (KPA p. 115), and Mozart's accompaniment figures are arpeggios "in which notes of the current harmony are played one by one" (Couturier, Bigo and Levé 2022, p. 512).

A **turn** runs from a note of a line to the line's return to it, with no lower note between, or to a note the line strikes below it (decision 35). At the turn's end, the notes struck since it began are heard only while they sound, and at a note struck below it, the turn's first note as well. Where a turn ends at a note struck below it, a turn begun inside it on a higher note ends it once that higher turn comes back to its own first note, so a bass that leaps up is not held over bars of later turns. A turn ends this way whether or not the line moves on its own, since all it does is stop notes from being heard past their sounding. The voices themselves go on.

The turn whose first note is the lowest gives the figure's bass: the "real bass line" of an accompaniment (KPA p. 115), of the factors "metric placement, duration, and register" (p. 134) the one the notes alone give. Its first note is the bass at every slice of the turn, where it shows an implied voice and no lower note is heard.

### Uses of the texture that are designed and not built

- **The chord conditions reading the notes the texture analysis finds sounding** (decision 37): a chord's entry, the members heard, a line's implied harmony and the bass would use the notes sounding together with the implied voices, and the kinds of nonchord tone would be read within each implied voice, as "delayed resolution of dissonances" belong to one implied voice (Davis 2011, [5]).
- **A single chord skip while the other notes hold** (decision 36): a leap "between chord tones while a chord is repeated or sustained" (B&S, glossary) would keep the note leapt from heard.
- **The test of a change reading the texture** (decision 38): the change placed where the notes that state it began, as a textural reduction writes the chord (KPA p. 115).
- **A seventh chord's root and seventh heard together** (decision 39), at one slice or within one turn.

Each was measured and lost acceptable readings, mostly by bringing in chords the notes do not state where the chord held was let go.

## Chords

### Which chord sounds

| state | the reading held |
|---|---|
| unsettled | the members heard and the chords they leave open: "a chord on D, third not yet heard"; "A and C, root not yet clear" (A minor or F major) |
| settled | the members that identify it have sounded, or the chord before identifies an incomplete one |
| contradicted | a member's letter sounds altered in the member's place, or a note sounds that cannot be a nonchord tone of it |

- **Brings into play:** notes of the chord sounding, together or in succession (B&S p. 125). Two pitches, or one, may be a harmony: "dyadic subsets of triads (i.e., consonant intervals), and even unisons/octaves are permitted" (Condit-Schultz et al. 2018, p. 68).
- **Keeps in play while incomplete:** the fifth is "often omitted" (KPA p. 82; "it will almost always be the 5th", p. 121), and in a dominant seventh "examples with the 3rd omitted are not rare" (p. 224).
- **Settles:** the identifying members sounding: the root, the third, any seventh, and the fifth unless it is perfect, since a diminished or augmented fifth distinguishes the chord from the triad on its root. The chord before can settle an incomplete chord: "the listener recognizes the sonority as representing a I6 because it follows a V chord" (KPA p. 122). A diminished seventh's root is settled by its resolution (KPA p. 407; Temperley 2001, p. 222).
- **Borne out:** a reading of an earlier moment, from any history that leaves a state, is borne out by the notes where its bass is the bass heard there and its identifying members sound in the moment's slice, its beat, or the span of its chord as that history heard it (decision 24). E–G bears out E minor, not a diminished triad on E whose B♭ has not sounded. No measure of fit decides between chords the notes bear out alike. Where the notes bear out no reading at all, every reading in play is offered.
- **Contradicts:** a seventh chord whose root or seventh has not sounded is not in play: "neither root nor 7th can be omitted without losing the flavor of the seventh chord" (KPA p. 224). A seventh that sounds by the report point counts from the chord's start (p. 219), but only at slices where no other chord the notes state is in play over the chord, since a note of a neighbor chord over a pedal belongs to that chord (decision 30; B&S p. 128). The same holds for an augmented triad's raised fifth. A member's letter sounding altered rules the chord out where the member does not sound with it, as F♯ does D minor.
- **Not a contradiction:** a member's letter altered beside the member. A nonchord tone is "a tone, either diatonic or chromatic, that is not a member of the chord" (KPA p. 185), and a note enharmonic with a member is that member, since "the listener is entirely unaware of the enharmonic spelling" (p. 404) (decision 28).
- **Open:** IV against ii6 without its root, "either analysis is correct" (KPA p. 122); a diminished seventh as vii°7 or a rootless dominant ninth (Temperley 2001, p. 163).

### Where the chord changes, and whether a short chord is a harmony

| state | the reading held |
|---|---|
| continuing | the notes are members of the chord held, or nonchord tones of a kind still open |
| change in play | the chord held X, and a chord Y the notes now state; whether Y is a harmony or an embellishment of X not yet shown |
| embellishing chord | Y lies between two statements of X over a passing or neighbor bass, or over a pedal |
| change settled | Y is heard as a harmony of its own |

- **Brings a change into play:** the notes stating another chord once the embellishing tones are set aside (B&S p. 128): a note outside the chord held is struck, and the notes sounding hold a whole triad with it. A seventh above the chord's root counts as no note outside it (KPA p. 219), and the leading-tone triad within a dominant seventh is no change (decision 11). A whole triad of a held seventh chord's members without its root, while no note of the root sounds, also states another chord: E–G–B over E with C silent is E minor, not C major seventh without its root (decision 38; KPA p. 224). At a cadence the new chord "begins as soon as the tonic note is reached in the bass" (KPA pp. 198, 211).
- **A chord begins only where the chord changes** (decision 20). A chord restated, restruck, sounded again after notes outside it, or over a new bass is the same harmony going on: a chord-span is "any continuous span of music with a single root" (Temperley 2001, p. 149), and KPA "do not repeat the roman numeral when only the inversion changes" (p. 98). A new bass among the members of the chord held is an answer to the question of its bass. Where every note sounding is a member of the chord held and no note outside it is struck within a quarter note, the notes restate that chord (KPA p. 122).
- **Keeps the chord before in play beside the new one:** only a passing or neighbor chord, one "that involve[s] a passing or neighbor tone in the bass" (B&S p. 330), or chords over a pedal point (KPA p. 210) (decision 9). A bass struck at the change must come to it by step or from the same pitch; a bass not struck there is held. A chord that merely shares notes with the next does not stay held through it.
- **A rest in the bass's line:** a note entering after silence is approached by no note (B&S pp. 128–129), so a bass struck just after its line rests rules out hearing the chord before going on. The exception is a bass struck again at the pitch its line rested on, since "a pedal point may also contain rests" (KPA p. 211), but only under a chord it sounded under before the rest and whose root it is: a pedal "begins as a chord tone" (p. 210) and is "almost always the root of the basic chord" (ASC p. 407; Caplin 1998, p. 25).
- **Settles as embellishing:** the return of X after Y (KPA pp. 137, 140). Y goes on until X returns, not only while all its notes sound together (B&S p. 125): X returns where no note of Y outside X still sounds and a member of X that Y lacks sounds. A bass that moves on before X returns rules out hearing X going on.
- **A chord heard wrong:** where the notes rule out the chord a history holds, nothing in that says the key was wrong: "key has inertia" (Temperley 2001, p. 188). A new chord may enter at that slice, after the same history and in its keys; the tests that keep a chord from giving way do not apply, since the chord is no longer held. Without this, the history would end, and its key with it, though no key condition had ruled the key out. `crates/harmo/src/engine/search/listener/rehear.rs` builds this.
- **Not a change:** a move between V and vii°, which "is not considered to be a 'progression' at all" since "they share the dominant function" (KPA p. 102). One reading, "dominant, V or vii°", continues (decision 11).
- **Not conditions:** Temperley's model "simply disallows harmonic changes at time-points which are not beats" (2001, p. 151), and the chorales' "harmonic rhythm cannot be syncopated" (Condit-Schultz et al. 2018, p. 68). The first is a choice of his model and the second a convention of chorales (decision 12).
- **Open:** whether to label every chord or "just the underlying harmonies, depending on the level of detail desired" (B&S p. 331); whether something is a chord or "just an ornamental event", which "we hear ... both ways at once" (Temperley 2001, pp. 221–222).
- **Tendencies:** harmony changes preferably on strong beats (Temperley 2001, p. 151); three or more ornamental tones together tend to be heard as a harmony (p. 161).

### Notes outside the chord

Nonchord tones are classed by how they are approached and left (KPA p. 186; B&S p. 128): a passing tone by step on in the same direction, a neighbor tone by step back to the same note, a suspension held over and resolved down by step, a retardation resolved up, an appoggiatura approached by leap and left by step, an escape tone approached by step and left by leap the other way, an anticipation moving early to a note of the next chord ([open-and-determined.md](../open-and-determined.md#what-the-sources-fix) gives the pages). A note's approach is heard when it begins; its leaving is heard later.

| state | the reading held |
|---|---|
| kind not yet shown | the kinds its approach allows: by step (passing, neighbor, escape tone, anticipation); by leap (appoggiatura, free anticipation); held over (suspension, retardation) |
| kind shown | its leaving fits one kind |
| no kind | its leaving fits none: the note is a chord tone, and a chord that lacks it is contradicted |

- **Brings into play:** a note sounding that the chord held lacks. A note "might be an NCT throughout its duration, or for only a portion of its duration" (KPA p. 185). An accented one "appears at the very start of the chord" (B&S p. 128), and "the complete harmony might appear only when the embellishment resolves" (p. 285).
- **Brings in the chord the voices resolve to:** on a beat, the chord that a suspension or appoggiatura resolves into (`chord.propose_resolution`), since the resolution is a chord tone (KPA p. 195; B&S p. 285). It holds the bass and any two of the pitches. With `chord.propose_resolution.holds` at 1, it must hold every note a voice moves to; at 2, the upper notes that do not move as well. Whether those held notes are chord tones or later-resolving suspensions is open, and the setting is off by default (decision 41). No such chord is proposed on a beat whose notes are a whole major or minor triad over its root and nothing else: that beat states its chord, and its moving voices are passing or neighbor notes (B&S p. 290).
- **Keeps in play:** an embellished suspension, where "other tones ... may appear after the suspended tone but before the true resolution" (KPA p. 197); an anticipation, settled only when the chord it anticipates arrives (p. 208).
- **Contradicts the chord:** a note whose leaving fits no kind. Condit-Schultz et al. state this for chorales: "any note that fails any of these rules must be a chord tone" (p. 68). The model applies it to all music, since otherwise no note outside a chord would ever contradict one (decision 10). A note whose leaving falls beyond the report point is reported as of a kind not yet shown.
- **Contradicts the chord by where it goes:** a nonchord tone that moves, while the chord goes on, to a note that is neither a member nor a nonchord tone of a kind its own line shows. Passing tones "fill in the space between two different chord tones" and neighbor tones return to one (B&S p. 129), and "the antecedent and consequent note of each nonchord tone must be consonant" (Condit-Schultz et al. p. 68). KPA allow a passing tone to move to another nonchord tone (p. 187), so the next note may itself be a nonchord tone, judged in its turn. A leap is different: an arpeggiation connects two members of one chord (KPA p. 189), so a nonchord tone left by leap must leap to a member, unless the line comes back by step on the next note, as a neighbor group does (p. 207). A tone that moves after the chord has changed is judged by the next chord.
- **An accented tone moves to a member:** while its chord goes on, a nonchord tone struck on a beat stronger than the note it moves to, or held into the chord on one, resolves "to the chord tone" (B&S p. 285), not to another note outside the chord. A passing tone is the exception, since the tones it connects "might be NCTs themselves" (KPA p. 187) whatever beat it falls on. In Monteverdi's madrigal 4/6, m. 5, the upper voice moves A4–G4–F4 over D and returns to G4 where the bass moves to B♭: under V in G minor the G on beat 2 is a passing tone and the F its lower neighbor, so V is heard to beat 3 (decision 10).
- **A resolution owed within the chord:** a history whose chord holds a suspension or retardation not yet resolved, or an accented neighbor tone or appoggiatura (or a note entering after silence and left by step) not yet resolved, cannot begin a new chord: the sources place these resolutions inside the chord the note embellishes (KPA pp. 195–196; B&S pp. 129, 285). An unaccented neighbor tone or appoggiatura may resolve at the next chord's first slice, its tone "heard both before and after" it (KPA p. 195): in Bach's chorale 341, m. 7, the neighbors F♯4 and D♯4 return to G♯4 and E4 where the chord changes, and E major is heard on beat 4. A passing tone may reach into the next chord, since the tones it connects "may belong either to the same or to different chords" (KPA p. 187); a run of passing tones lets the chord give way before it reaches a member only where it goes on by step to a member of the chord that begins. The test is made at the next chord's first slice, by the line as far as the look-ahead from there, so it uses no hindsight; `harmo explain --trace` names the note (decision 10).
- **Not where the notes state no chord:** the accented tone's move to a member rests on a harmony that the notes state and the resolution completes, "the complete harmony might appear only when the embellishment resolves" (B&S p. 285). In a bare line or two voices the chord is implied, never stated: "NCT analyses based on melodies alone are arbitrary", and with two voices "the chords are necessarily incomplete" (KPA pp. 213, 153). So a nonchord tone struck where the notes state no chord may move to another, judged in its turn. In Schubert's "Die Wetterfahne", m. 9, the octave line E–D–C–F–E–D♯ goes on under the Italian sixth that some histories hear from m. 8, and the sixth is offered as the line reaches F, where the expert hears it begin. A resolution owed within the chord is still asked there: letting it go too changed nothing measurable. **Finding:** with the two tests above and this exception, against the scoring engine's saved run, the engine offers about 0.54 fewer poor readings a moment on `tune` than without the tests, and acceptable readings at 0.14 points less of the music; every check that passed still passes. Judged blind where the tests act, the readings they drop were wrong at 27 of 32 judgements and plausible at 1; those that come in were wrong at 15 and plausible at 7, from a pool about a thirtieth the size.
- **At a rest of every voice in a bare line:** where the notes state no chord and every voice rests, a note outside the chord next to the silence has no chord tone beside it (B&S pp. 125, 129), and fits no kind. A note entering after silence is judged by its leaving: left by step, it is an appoggiatura; left by leap, it fits no kind. In a texture whose notes state a chord, a rest of every voice ends no chord.
- **Not conditions:** the chorales' rules that nonchord tones "cannot sustain across metric positions that are stronger than their own" or "through changes of harmony" (Condit-Schultz et al. p. 68), since a pedal point sustains through changes of harmony (KPA p. 210).
- **Open:** whether the tones before and after a nonchord tone may be nonchord tones (KPA pp. 187, 195, 207 allow it; B&S p. 129 and Condit-Schultz et al. p. 69 do not); B&S's incomplete neighbor against KPA's escape tone and appoggiatura (B&S p. 133; KPA pp. 205, 207); whether a consonant note can be a nonchord tone (KPA p. 197).
- **Tendencies:** suspensions "almost always fall on accented beats" (KPA p. 195); "metrically weak ornamental dissonances are preferred", and there is "always a preference for considering events as chord-tones" (Temperley 2001, pp. 153–154).

### A seventh that sounds for part of the chord

"A chord on G with a seventh heard for part of it, member or passing" is open: "the chord may be labeled either as a 7th chord or as a triad with an NCT; either analysis is correct" (KPA p. 219). The seventh's arrival is no change of chord (p. 219). Before the seventh sounds, the seventh chord is not in play (p. 224).

The ninth above a seventh chord's root is open in the same way: "the 9th of the chord often can be analyzed as an NCT", and some ninth chords "maintain the quality of a ninth chord right up to the resolution" (KPA pp. 426–427). A major or minor ninth above a dominant seventh's root, or a major ninth above a minor seventh's root, is therefore not judged as a nonchord tone, where it lies above the bass and its line leaves it down by step, leaps down to a member, or strikes it again, as the ninths KPA show do (decision 27). Until its line leaves it, its kind is not yet shown. A whole triad with the ninth, as D–F–A over G–B–F, still states another chord: a ii that "contains three of the five notes of a V9" (p. 427).

### The bass, and a pedal point

- **The bass names the inversion** (KPA p. 43), but which note is the real bass "will depend on the context, taking into account such factors as metric placement, duration, and register" (p. 134). Where the lowest voice moves among the chord's members, the bass is open (p. 134; Caplin p. 60).
- **The bass of an accompaniment figure:** within a beat, the member of a reading's chord lowest in register among the notes sounding in the beat, up to the report point, is the bass at every slice of the beat, beside the lowest note at the moment itself (decision 25). Fast accompaniment figures "are not part of the bass line" (KPA p. 115), and register is the factor a figure's lowest note keeps wherever it falls in the beat. So C: I is borne out at every sixteenth of an Alberti bass C–G–E–G.
- **The bass under a nonchord tone in the bass:** a passing or neighbor tone in the bass is a nonchord tone like those above it (B&S pp. 128–129; KPA pp. 188–189). Where the lowest note at the moment is no member of a reading's chord, the bass for that reading is the member last heard lowest since the chord began in its history (decision 21). In a D major chord over F♯3, where E3 passes to D3, the half beat is offered as I⁶ as well as I.
- **A pedal point** "begins as a chord tone, then becomes an NCT as the harmonies around it change, and finally ends up as a chord tone when the harmony is once more in agreement with it" (KPA p. 210). It may be struck again and "may also contain rests" (p. 211), with no length given, so its line is followed through its pitch class across a rest of any length (decision 3). The chord held is kept beside the chords stated over the pedal (decision 9): "it is customary to note the presence of the pedal function side by side with the harmonic functions" (Piston 1987, p. 196; also Caplin 1998, p. 25; ASC p. 515). A pedal is the root of the chord it prolongs (Caplin 1998, p. 25; ASC p. 407), so a held bass that is the root of the chord stated over it is no pedal of the chord held. A bass arriving at a cadence's tonic is no pedal (KPA pp. 198, 211).
- **A pedal judged by its end:** "most often a pedal point begins and ends with a statement of the chord it prolongs" (ASC p. 407). The held bass under a chord that lacks it is of a kind not yet shown until its line leaves its pitch class. Left while that chord goes on, it is judged by its approach and leaving like any other note; left where another chord begins, it must agree with that chord.
- **A pedal above the bass:** "inverted pedal points" (KPA p. 211; ASC p. 406). A note above the bass whose line has sounded its pitch class since a slice where it was a member of a whole triad stands outside the chords that follow.

### Six-four chords

A triad with its fifth in the bass is passing, pedal, arpeggiated or cadential (KPA p. 133). At the six-four the reading is "a six-four over X, kind not yet shown", whose chord is settled once its members sound.

- **Passing:** the bass moves on by step in the same direction, "a three-note scalar figure in the bass" (KPA p. 137).
- **Pedal:** the third and fifth return by step over the held bass (KPA pp. 139–140).
- **Arpeggiated:** the bass moves among the triad's members (KPA p. 134); the inversion is the open question of the bass.
- **Cadential:** see [The cadential six-four](#the-cadential-six-four).
- **Open:** a numeral or none for a passing six-four (KPA p. 137).

### The dominant and the leading-tone chord

Where the dominant's root does not sound, "dominant, V or vii°" is open: the two "share many pitch classes and have similar musical function" (Condit-Schultz et al. 2018, p. 67), and V43 and vii°6 are "extremely similar" (B&S p. 198). It settles as V when the root sounds.

### The harmony of a single line or two voices

Where the notes state no chord, the reading is "the harmony these notes imply", unsettled among the chords that hold the notes sounding (decision 13). "The harmonies implied are not fully stated" (Temperley 2001, p. 159), and "more than one good solution is possible" (KPA p. 131). A chord that takes a note of the line as outside it is no option of this reading, since "NCT analyses based on melodies alone are arbitrary" (KPA p. 213); it is a reading of its own, the line heard as decorating a chord heard earlier, held and offered alone.

The options narrow as the line goes on: each note joins the line heard so far while some triad holds every note of it, and otherwise begins a new implied harmony. A seventh chord is not an option until its root and seventh have sounded (KPA p. 224). In a line C–A–F after a G major chord, the C brings in the chords that hold C, the A narrows them to A minor and F major, and the F to F major. A new chord enters only where a note of the line lies outside the chord held.

## Keys

### The key at the opening

Before any note, no key is held: "for the initial segment of a piece, all 24 keys ... are equally probable" (Temperley 2007, p. 83), and the first chord need not be the tonic (Caplin p. 21).

- **The reading held:** "a key whose scale holds the notes heard so far", one unsettled reading (decision 4). A scale here is the major scale, or the minor scale with both forms of its sixth and seventh degrees. This is Temperley's elimination model, which "eliminates all keys whose scales do not contain that pitch" and undoes a step that would eliminate every key (2001, pp. 169, 181). Its weakness for Temperley, that the notes give "no basis for choosing between" keys that share them (p. 182), is in this model the reason those keys stay one reading until a sign distinguishes them. The scale test holds for every note, including chromatic passing notes.
- **Settles:** the first sign settles the opening reading on its key. The signs are those of [Another key in play](#another-key-in-play-tonicization-or-modulation), and a sign counts only where the notes sounding state the tonic the sign points to. The lowest note must be a member of the tonic triad, and for a cadence its root, since the final tonic of a cadence "appears as a consonant triad in root position" (Caplin p. 62). No other major or minor triad may sound whole beside it, and a major triad must not sound with its minor seventh, which makes it V7 of another key (KPA p. 256). Other notes outside the triad, as a suspension over it, leave it stated. A sign depends only on the notes, so it settles the opening for every history.
- **A cadence in a local tonic at the opening** settles the opening on that tonic, since a modulation's tonic is "confirmed as such by cadential function" (Caplin p. 588). The chord at which a sign settles the opening is named in the key settled on.
- **A cadence in the opening reading's key** settles it only where its dominant is not a major triad whose own key's scale also holds the notes so far: a C major arpeggio is "also present in G major and F major" (Temperley 2001, p. 182), so a cadence onto such a tonic is no clearer than the tonic itself.
- **A chord at the opening** is named only in a key whose scale holds the notes heard so far.
- **Beginning again:** where every history has left, the search begins again as at the opening, keeping the keys that signs settled the opening on, since the signs heard before still bear on the key after, and the home key, the first of them.

### The key held

The key held stays held with no further sign: "key has inertia: we prefer to remain in the key we are in, unless there is strong and persistent evidence to the contrary" (Temperley 2001, p. 188), and chromatic notes alone "do not prevent a strong implication of C major" (p. 169). In Temperley's models inertia is a fixed cost for each change of key (2001, p. 188; 2007, p. 83). In this model it is the state itself: nothing is needed to keep the key held.

### The home key

The key the opening settles on is the home key, and every state holds it from then on, whatever key areas follow: "even the most firmly established key areas function as offshoots of the main key" (ASC p. 246), and Caplin names a new key by its relation to the home key, "C major (HK: III)" (pp. xix, 90). A return home is heard against the key area it comes from ([below](#applied-chords-a-return-relative-and-parallel-keys)).

### Another key in play: tonicization or modulation

| state | the reading held |
|---|---|
| not in play | the key held K alone |
| in play | "a local tonic X, heard within K": tonicized in K or modulated to, open |
| confirmed | a cadence in X has been heard; the question stays open |
| ended | the music goes on in K; the span in X stays open between the two readings |

- **Brings X into play** (the signs of a key):
  - a note X's scale has and K's lacks, at the chord where the music turns: the point of modulation "often ... contains an accidental not found in the first key or is a tonic six-four chord (I64 or i64) in the second key" (KPA p. 304); "with the exception of modulation from a minor key to its relative major, modulations always involve accidentals" (B&S p. 380);
  - a chord that functions "more naturally in the second key than in the first one" (KPA p. 304);
  - a chord "very unlikely" in K, or mixture in the new key, "a signal to the listener that a modulation is taking place" (KPA p. 371);
  - an applied chord, whose accidentals "create a leading tone to the root of the chord being tonicized" (KPA p. 256);
  - an augmented sixth chord, or a tonic six-four in X resolving to its dominant ([below](#applied-chords-a-return-relative-and-parallel-keys));
  - while K is the home key's dominant key, K's tonic chord with the home key's fourth degree added, which brings the home key back ([below](#applied-chords-a-return-relative-and-parallel-keys));
  - at the start of a phrase, a direct modulation, which "most frequently occur[s] between phrases" (KPA pp. 322–323).
- **A chromatic passing tone is no accidental of a chord.** "The G♯ and the E♯s are clearly chromatic passing tones, but the A♯s belong to an F♯ major triad" (KPA p. 256). A chord's note foreign to K counts toward a sign except where it sounds as a chromatic passing or neighbor tone in its line, up to the look-ahead, with no other member of the chord sounding beside it (decision 44).
- **Confirms:** a cadence in X. A modulation's tonic is "confirmed as such by cadential function"; "a tonicized region does not receive cadential confirmation" (Caplin pp. 588, 591); "a modulation to any key requires a cadence" (B&S p. 380).
- **Ends:** the music going on in K, as a passage that ends "with an authentic cadence" in the first key is no modulation (KPA pp. 256, 304). A chord K has and X lacks, a cadence in K, or a sign of a third key ends X's span.
- **A chord is named only in a key in play**, at every slice it sounds (decision 22). A history that names a chord in a key whose span has ended, or that a cadence has dropped, leaves play there; the histories that name it in a key still in play go on. A common chord is "first interpreted in one way ... and then in another way" (Temperley 2001, p. 217), and the reading in the key that has left play is the first of these.
- **Open, even after a cadence in X:** "there is no right or wrong here—there are just the interpretations of different listeners" (KPA p. 299); "there is no strict dividing line" (B&S p. 374). Caplin and B&S require a cadence for a modulation; KPA count other signs (p. 299), and hear a passage with cadences in C and G minor as "embellishments of V and ii" in F (p. 154). So the model keeps both readings of X's span in every case.
- **One reading** (decision 5): X is held as "a local tonic X within K", answered both ways when offered, so the chords in X's span are named both ways (V/V and V in G). Where X comes into play while a chord sounds, the chord is named in X as well, from where it began, since a listener renames the chord without hearing it begin again.
- **Which local tonic, if any, is one open question** (decision 18): listeners differ on whether a short passage tonicizes a key at all (KPA pp. 298–299), and the goal of an applied chord is "still heard in relation to the home tonic" (Caplin p. 121, note 198). Histories that differ only in which local tonic they hold, or whether they hold one, are one state, "K, with X or Y possibly in play". Each possibility follows its own events, and a cadence in one keeps only that one. A chord is offered paired with the one local tonic it points to.
- **Tendencies:** a modulation "tends to be a key change that is long and substantial, involves a pivot chord"; "a few chords in a new key in mid-phrase" are usually a tonicization (B&S p. 374); "most modulations ... are between closely related keys" (KPA p. 300).

### Pivot chords and where the change is placed

A common chord is heard first in the key held and then "subsequently reinterpreted in the new key"; "pivot chords must be diatonic in both keys" (B&S p. 371). The common chord "itself does not signal the modulation but just smooths it out" (KPA p. 304).

- **The reading held:** at the common chord, K alone. Once a sign of X is heard, the change is placed somewhere among the common chords before the sign, one reading. Where exactly is open, "open to differing interpretations" (KPA p. 304), and "a very common situation" (Temperley 2007, p. 126).
- **When it is offered** (decision 6): the reading of the common chord in X is added once a sign of X is heard within the look-ahead, so a pivot heard at once is offered at the time; otherwise it appears once the moment has settled.
- **Borne out by the sign:** a history that names a chord in X before X is in play, and then begins a chord in another key with X still out of play, has not heard the sign it named the chord for, and leaves play. A past is offered only where its history heard the key it names the chord in as in play at some slice up to the report point.
- **A key area, not a chord tonicized:** a pivot belongs to a modulation, found by backing up one chord from "the point of modulation" (KPA p. 304). The chord before an applied chord is no pivot: the applied chord "has tonicized the Bm chord ... but a change of tonic has not taken place" (p. 256). So the common chord is named in X only on a way on that holds X as a key area by the report point: X established, a local tonic brought in by a sign other than an applied chord, or a local tonic with a cadence in it open.

### Applied chords, a return, relative and parallel keys

- **An applied chord** is named in the key of the passage (KPA p. 256) and brings its goal into play as a local tonic. Its goal is an expectation open, "dominant of X, goal not yet heard"; a goal not heard contradicts nothing, since "deceptive resolutions of secondary functions certainly do occur" (p. 286). A diminished seventh points four ways (p. 407) and a dominant seventh two, as V7/IV or a German sixth (p. 406).
- **What an applied chord tonicizes is a chord, not a key area** (decision 17): "a change of tonic has not taken place" (KPA p. 256), and the goal "is still heard in relation to the home tonic" (Caplin p. 121, note 198). The local tonic lasts through the applied chord and the chord after it, and lapses as the next chord begins, unless a cadence in it is open, a further sign brings it in again, or it is the dominant's key held by its accidental (below). A dominant diatonic in K followed by its tonic is no sign, since such a chord "would usually be analyzed" as a chord of K (p. 257).
- **The dominant key over the home key:** KPA name "the consistent use of accidentals that distinguish the second key from the first key" among the signs that may convince a listener of a modulation (p. 299). A local tonic on the dominant brought in by an applied chord stays in play while the raised fourth of K is the last form of that degree heard, and a V/V in it brings it in again (decision 17).
- **An augmented sixth chord of X** brings X in (decision 29): its two tones a half step from X's dominant approach it from both sides, "the chord being approached is the V chord" (KPA p. 382), and it is "frequently used just after a modulation to make it clear to the listener" (p. 383). It counts only once the augmented sixth itself (the raised fourth and lowered sixth) has sounded with the chord's notes foreign to K, and brings X in minor until its tonic settles the mode ("the +6 originated in the minor mode", p. 383). The chord is named only in X, and the local tonic lasts as an applied chord's does.
- **A tonic six-four in X resolving to its dominant** brings X in (KPA p. 304) where K lacks X's leading tone: "the cadential I64 stands for the V that it is delaying" (p. 286). The local tonic lasts through the six-four, its dominant and the chord after it (decision 19).
- **A return home** while the key area is the home key's dominant key is heard at the area's tonic chord with the home key's fourth degree added as its seventh, a note the area lacks: the dominant key reverts to "its permanent and basic function—that of dominant in the main key" by "turning the chord into a dominant seventh by adding a minor 7th (4̂ in the main key)", since "4̂ must be restored in the return to the home key" (ASC p. 252). The chord brings the home key in as a local tonic, not as the goal of an applied chord: its span lasts past the chord after it, until a cadence confirms it or the music goes on in the area (decision 45). In the home key itself, the same seventh chord is V⁷/IV, an applied chord whose goal lasts only through its resolution (decision 17).
- **A return to the key before** is heard against it: "upon hearing the immediate return to the home key, we can readily reinterpret" the local tonic as "'becoming' (⇒) the dominant of the original home key" (Caplin p. 121). So the key before stays in the state while X is in play and unconfirmed, and is dropped once a cadence confirms X or X's span ends (decision 7).
- **A parallel key** is no modulation: "the term change of mode, or mode mixture, is used instead" (KPA p. 300). The tonic is held, and the mode is a separate part of the reading. The third degree distinguishes the modes: in minor, "the raised 3̂ is the only scale degree that can be borrowed" (p. 357); "the minor mode takes over in m. 31, and major is not reestablished until the arrival of the D♮ in m. 36", and "because B♭ is the tonal center throughout, this is not a modulation" (p. 362). A key in play names chords in its other mode only while that mode has taken over: from where the other mode's third sounds without the key's own third, until the key's own third sounds again (decision 23). Otherwise a borrowed chord is named in the key's own mode, as mixture (p. 357).
- **The major tonic of a minor key** is mixture, the Picardy third, "the only case in which a chord is 'borrowed' from the major mode for use in minor" (KPA pp. 357, 381; B&S p. 399), or V/iv on the way to the subdominant. A minor key stays minor at its major tonic triad where the minor third was the last third heard and no new group has begun since; it turns major at a chord off its tonic heard while the major third is still the last mark of the mode (decision 23).
- **A chord borrowed by way of the lowered seventh degree** in a major key (♭VII, ♭III) brings no key in: it is mixture in the key held, and "least common are those that use ♭7̂" (KPA pp. 362–363) (decision 43).
- **A relative key** is a modulation (KPA p. 300), but no accidental marks the move from minor to its relative major (B&S p. 380). From minor, the relative major enters as a local tonic only on its own dominant–tonic or a cadence in it (decision 8).

### A minor key's scale, as the signs read it

The opening reading takes a minor key's scale with both forms of its sixth and seventh degrees. For its relations the sources use the natural minor: "in minor, use the natural minor scale in determining the closely related keys" (KPA p. 300). The raised forms belong to the key in their own use, ascending by step (p. 55) and as the leading tone of the dominant (B&S p. 72), and "a strongly emphasized subtonic VII can undermine a minor key tonality" (B&S p. 300).

So in a minor key held or in play, a raised sixth that moves up by step to the lowered seventh (C♯–D in E minor), or that sounds in a major chord on the fourth degree going to the major chord on the lowered seventh (G–B–D to C–E–G in D minor), is a note the key lacks in that use. It brings in the key whose scale holds it, and the chord on the fourth degree is heard as that key's dominant. That key lapses as an applied chord's goal does (decision 17). A raised sixth moving otherwise is no sign, since melodic minor "is a guideline, not a rule" (KPA p. 55).

### Signs of a key the model does not use

The sources name further signs that no condition uses:
- the lowered seventh in a chord heading to III, or in a cadence, as a sign of the relative major (B&S p. 382; KPA p. 105);
- a cadential six-four in X that a key in play also names diatonically (KPA pp. 135, 299);
- an authentic cadence in a key not in play, as a sign that brings it in (B&S p. 380; Caplin p. 588);
- the length of time spent in a key (KPA p. 299), since no source gives a duration (decision 3);
- an enharmonic key as the same key (KPA pp. 300, 404).

Each brought in about as many wrong readings as right ones where it was measured.

## Cadences and phrase endings

Caplin separates the cadential arrival, "where the final harmony of the cadential progression first appears", from cadential function, the span before it that announces a cadence (p. 31). A listener holds both: the expectation of a cadence while it is under way, and the type of cadence once its arrival is heard.

### A cadence under way

| state | the reading held |
|---|---|
| in play | "a cadential progression in the key held, goal not yet heard" |
| expected | a root-position dominant heard: "a cadential dominant, last chord or second to last not yet known" |
| arrived | an authentic cadence, a half cadence, or a deviation |
| converted | the dominant inverted: the progression is heard as prolongational |

- **Brings into play:** a root-position dominant, which strongly implies "a resolution to a stable, root-position tonic" (Caplin p. 23); as signs, a shift from I to I6, a pre-dominant over the fourth degree with the bass rising toward the fifth (p. 23), an Italian sixth (p. 104).
- **Converts it:** the dominant inverted: "a potentially cadential situation becomes abandoned" (Caplin pp. 23, 178). Where no dominant comes, "we often cannot identify an actual point in time" of the abandonment (p. 178), so the expectation lapses when a chord after the pre-dominant is not a root-position dominant and the progression goes on as a prolongation (decision 16).
- **Open:** where the cadential progression began, which "may only be understood retrospectively" (Caplin pp. 31–32); whether IV between two statements of I6 is a prolongation or an abandoned cadence (p. 186).

### The arrival, and what it does to the expected cadence

- **Authentic cadence:** settled at the final chord's first sounding (Caplin p. 31), unless "a significant grouping discontinuity" is heard there (p. 211).
- **Deceptive cadence:** the final tonic "is replaced by some other harmony", most often VI (Caplin p. 151). A deceptive progression "is often used not to really end a phrase but to extend it" (KPA p. 147).
- **Evaded cadence:** in place of the tonic "appears an event ... that groups forward as the start of a new phrase or idea" (Caplin p. 169); known only once that event begins a new group.
- **Half cadence:** never known at the dominant itself: "the subsequent event is heard to initiate a new group" (Caplin p. 102). Until then the reading is "a cadential dominant, last or second to last".
- **Open:** deceptive or evaded (Caplin pp. 209, 211); half cadence or evaded cadence, where "listeners may disagree" (p. 103); half cadence or dominant arrival (p. 209); I–V–I as a cadence or a prolonged tonic (p. 24); the readings of two cadences in a row (p. 45); a cadence in the dominant's key followed at once by the home key, heard also as a half cadence (pp. 121–122).
- **Grouping** (decision 15): the questions that turn on grouping (half cadence or evaded, deceptive or evaded, I–V–I) stay open, both readings held, unless a phrase boundary is heard. Bar position, a fermata and a closing melody order them but do not decide them. A cadence elsewhere than at the opening confirms its key only as a new group begins.

### The cadential six-four

Its function is fixed: "the cadential I64 does not represent a tonic triad" (KPA p. 135); its sixth and fourth "function as suspensions (or appoggiaturas)" over the dominant (Caplin p. 59). Its label is open, I64–V or V64–53 (KPA p. 135; B&S p. 235): one reading written two ways.

- **Brings into play:** the tonic six-four over the fifth degree, which "occurs either on a stronger beat than the V ... or on a stronger portion of the beat" (KPA p. 135). B&S make the metric position a condition (p. 231), and KPA name an exception in triple metre (p. 136), so it is a sign, not a condition (decision 14).
- **Contradicts:** coming right after a dominant (B&S p. 228); after V it is the pedal six-four (KPA p. 140).
- **Settles:** the root-position dominant over the same bass, however long it takes: "no matter what the length of the cadenza, it eventually reaches V" (KPA p. 136).
- **Converted:** the bass moving on to make an inverted dominant abandons the cadence (Caplin pp. 179, 211).

### Phrase endings

A phrase ending is in play at a cadence, a gap or a goal-like chord, and is settled when the next group is heard to begin. Finding cadences is not enough, "because subphrases frequently end with progressions that could be cadences" (KPA p. 151). Temperley places boundaries at large gaps between onsets (2001, p. 68), known only once the next onset is late. Once a phrase is heard as complete, "its completeness cannot be revoked by the addition of new material following the cadence" (Rothstein p. 96).

- **Brings into play:** a cadence's arrival, "usually the final event in the group" (Caplin p. 16); the dominant of an authentic cadence, as the half cadence it may make; a gap, on the last onset before the next group (Temperley 2001, p. 68); the last onset of the piece (p. 71).
- **Settles:** the next group heard to begin, by a gap in the texture or the onset after a fermata.
- **Contradicts:** a new group beginning on the cadence's arrival (Caplin p. 169); for a half cadence on the dominant of an authentic cadence, the tonic after it heard without a new group beginning (p. 102).
- **Where it falls:** at a gap, on the last onset before it, unless that onset lies within the final harmony of a cadence, whose arrival is then the phrase's last event (Caplin p. 31).
- **Offered** (decision 26): every phrase ending in play that the notes have not contradicted, settled or open. Bar position, phrase length and parallel placement (Temperley 2001, pp. 69–70) are tendencies. The gap and the fermata are the only cues to a new group used: the other cues the sources name, such as a change of texture or a return of earlier material, are given as preferences, "to be assessed on a case by case basis" (Caplin p. 103).
- **Open:** phrase or subphrase (KPA p. 151); whether a phrase must end with a cadence, where KPA say it is "terminated by a cadence" (p. 150) and Caplin that there is "simply no consensus" (p. 17, note 27).

## How long a reading stays in play without support

No source gives a time after which an unsupported reading lapses:
- **Keys.** The durations in the literature are settings of models: a half-life of 4 seconds (Huron and Parncutt, in Temperley 2001, pp. 198–200), the previous 40 notes (Vos and Van Geenen, in Temperley 2007, p. 55), a constant chance of staying in the key per segment (2007, p. 83).
- **Chords and nonchord tones.** No source bounds how long a member may be missing or a note may wait for its resolution; a suspension waits for its "true resolution" across ornamenting notes (KPA p. 197).
- **Pedal points and six-fours** last until the harmony agrees with the pedal again (KPA p. 210) or the dominant arrives (p. 136).
- **Cadences.** Cadential function may last "four or more bars" (Caplin p. 31).

So the model has no time limits (decision 3). A reading leaves play only by an event in the notes: a contradiction, a more specific reading, a return, or another key confirmed. A key in play with no further sign stays in play until the music goes on in the key before or a sign brings in another key. The look-ahead decides when a moment is reported, not when a reading is judged: a reading still unsettled at the report point is reported unsettled.

## How the rules map onto the model

The rules in `crates/harmo/src/rules/`, which `harmo rules` lists under the chord, key and function layers, each take one of these places. The other events of the model are conditions of the search itself: those on chords in `crates/harmo/src/rules/chord/condition/`, those on keys in `crates/harmo/src/rules/key/`, what a history remembers in `crates/harmo/src/memory/`, and the states in `crates/harmo/src/engine/search/listener/`.

**Conditions:** a rule states something the sources fix, as an event that brings a reading into play, settles it or contradicts it.

| rule | the event it is |
|---|---|
| `chord.propose_templates` | brings a chord into play when notes it holds sound (KPA pp. 38–40; the two-pitch threshold follows Condit-Schultz et al. p. 68) |
| `chord.propose_resolution` | a note on a beat that moves by step brings in the chord it resolves into (KPA pp. 195, 205; B&S p. 285) |
| `key.entry` | contradicts a reading in a key neither held nor being entered at that chord (KPA pp. 302–304, 313–314, 370–371, 406–407; B&S pp. 453, 457, 460) |
| `function.vocabulary` | which readings a chord can be brought into play as, in a key (KPA pp. 54–62, 256–260, 357–364, 382–389) |

**Open questions:** a rule keeps the answers to a question the sources leave open, each held and offered.

| rule | the question |
|---|---|
| `chord.bass_note`, `chord.bass_restruck`, `chord.bass_rivals` | which note is the bass (KPA pp. 115, 134) |
| `chord.propose_cadential_dominant` | the cadential six-four written I64 or V64 (KPA p. 135); it holds the dominant over any six-four before its kind is shown |
| `function.minor_scale` | in minor, whether a chord in the key's scale, such as IV7, is diatonic or applied to VII, and the subtonic triad VII or V/III (KPA pp. 65, 263) |

**Covered by the model's states:** `key.propose_all`, since the opening reading holds every key the notes allow, with enharmonic keys told apart by spelling.

**Without a source:** the readings in minor that `function.vocabulary` leaves out (IV7 and the raised vi° and viø7 read only as applied to VII; ii7 and the major seventh on the subtonic not read) have no page, and `function.minor_scale` adds them back as diatonic, after KPA p. 65. The numbers of the bass rules (an octave for the register of a root above the fifth, two strikes on strong beats for a restated bass) are chosen, not cited.

No rule holds a tendency.

## What the model leaves unranked

The model computes no score. No rule weighs a reading, and the search never cuts the candidates at a slice, so only the conditions decide which readings are held, merged, offered or marked open. Where the search stores one history for a state, it stores the first proposed, and the others are its pasts; which one it stores decides nothing (decision 31). The tests check this by running the search with the histories of every slice reversed and shuffled, and any function that computes a fit of the notes to a chord or key fails if called while the search runs (`crates/harmo/src/engine/unscored.rs`).

Where an output needs an order, the order is fixed and expresses no preference: the states in the order their histories were first proposed at the slice, and the options of an unsettled reading in a fixed order of their labels. The readings offered for a moment are the exception: once chosen, they are put in order by comparisons that the sources state ([below](#the-order-of-the-readings-offered)), and where none tells two apart they keep the order of the states held at its slice (decision 32). "The reading ranked first", where an output names one, is the first in that order. The guard on running time stops the search with a report where a slice leaves more states than it allows; it never cuts.

The tendencies the sources name, none of which decides what is held or offered; those that order the readings offered are named in the next section:
- **chords:** a change of chord on a strong beat, notes heard as chord tones rather than ornaments, which order the readings offered, ornaments that move on by step and fall on weak beats (Temperley 2001, pp. 151, 153–154), a complete chord rather than an incomplete one, which orders the readings offered (KPA pp. 82, 121);
- **keys:** the key profiles and inertia, which order the readings offered (Temperley 2001, pp. 181–182, 188; 2007, pp. 83–90), closely related keys (KPA p. 300), the signs that make a modulation more convincing (p. 299), short turns within a phrase heard as tonicizations (B&S p. 374), minor drifting to its relative major (KPA p. 105), a piece beginning on its tonic (Caplin p. 7), the key signature, a key area that lasts;
- **cadences and phrases:** phrases of about eight notes beginning at parallel points in the bar (Temperley 2001, pp. 69–70), cadences at bars 4 and 8 of tight-knit themes (Caplin p. 103), the slowing of note values at a cadence (KPA p. 145), the formal context of I–V–I (Caplin p. 24), the first of a run of cadences as the closing one (Rothstein p. 116), the chorales' fermata ending a phrase (Condit-Schultz et al. p. 69), and what begins a new group with no gap (Caplin pp. 103, 140, 172–174; Rothstein p. 31; Temperley 2001, pp. 68–69, 75).

## The order of the readings offered

The readings offered at a moment are ranked, the likeliest first. The search decides which readings are offered and computes no score; the ranks are decided after it, from the readings offered alone, and change neither what is held nor what is offered. A **comparison** is a preference that a source states between two hearings of the same notes: it looks at one thing in each reading and prefers the reading that stands better on it. The comparisons are taken in a fixed order, and the first that tells two readings apart decides which ranks higher. Readings that none tells apart share a rank: by the comparisons they are equally likely. Within a rank they are listed in the order of the states they come from, which expresses no preference (decision 32), and the analysis output, `harmo explain` and the viewer show the rank of each reading, so that this order is never presented as one. Since each comparison compares one quantity, the order is consistent: it never puts A before B, B before C and C before A. A comparison removes nothing, and no margin or count has a part in it: a reading that every comparison puts last is still offered. Whether a comparison may ever rule a reading out is a separate question, not settled here.

`harmo explain` says what each comparison found in each reading offered, and so why they rank as they do, from the same code that ranks them (`crates/harmo/src/offers/order.rs`).

The comparisons, in the order they decide:
1. **Notes heard as chord tones** (`order.chord_tones`). Of the notes sounding in the moment's beat, up to the report point, the reading whose chord takes in more as chord tones comes first, since "there is always a preference for considering events as chord-tones" (Temperley 2001, pp. 153–154). A note counts once for each pitch class, and a note enharmonic with a member counts as that member (decision 28). In Bach's chorale 1, m. 1, beat 3, where F♯, A and D sound, V⁶ in G now comes before IV⁶ in G, which hears all three as notes outside its chord. **Finding:** by the [order figures](../measures.md#order-figures) on `tune`, an acceptable reading is listed first at 58.0% of the music against 38.4% in the order of the states, and among the first two at 71.7% against 53.2%; the poor readings listed before the first acceptable one fall from 2.38 to 1.21 a moment, and every order figure improves in every collection. The scoring engine, which offered about two readings a moment, listed an acceptable one first at 81.3%.
2. **The key that best accounts for the bars heard** (`order.key_fit`). Of readings that hear the same notes as chord tones, the reading whose key gives the likelier analysis of the music heard up to the report point comes first. The analysis is Temperley's polyphonic key-finding model, which proceeds "in a left-to-right fashion (just as a listener would)" (2007, p. 88): each bar is a segment (2001, p. 188), a key generates the pitch classes present in a bar with the probabilities of its profile, from the Kostka-Payne corpus (2007, table 6.1, p. 86; eq. 6.3, p. 87), and the key stays from one bar to the next with probability .998, the value the model was tested with (table 6.2, p. 90), so that "we prefer to remain in the key we are in, unless there is strong and persistent evidence to the contrary" (2001, p. 188). Of the analyses that put the reading's key at the moment's bar, the likeliest counts, taking in the bars heard since, as the model revises its "initial interpretation of a segment based on subsequent events" (2007, p. 89). It comes after the chord tones, since it tells apart keys, not chords: placed first, it lowered the chord listed first. **Estimates** before building, on a sample of `tune`, of the change in how often an acceptable reading came first when each key preference broke the ties of the chord tones: this model +10.5 points; the key profiles of the moment's bar or two bars alone, +6 to +9; the key offered longest so far (inertia alone), −2; a key on the piece's first bass note (Caplin p. 7), −3; a key closely related to the first key offered (KPA p. 300), 0. **Finding:** on `tune`, an acceptable reading is listed first at 68.5% of the music against 58.0%, and among the first two at 79.1% against 71.7%; the key alone first at 88.7% against 70.5%, the chord alone first at 77.6% against 76.8%; the poor readings listed before the first acceptable one fall from 1.21 to 0.78 a moment, and every order figure improves in every set and collection. The scoring engine: 81.3%, 87.6%, 95.0% and 85.8%.
3. **A chord that sounds complete** (`order.complete`). Of readings that the chord tones and the key do not tell apart, the reading whose chord has fewer of its members missing from the notes of the moment's beat, up to the report point, comes first, since "all members of the triad are usually present", in three parts "complete triads are commonly used", and "inverted triads are usually complete" (KPA pp. 82, 121). A member counts as present where a note of its pitch class sounds. Where G, B and D sound, I in G now comes before vi⁷ in G, whose root E does not sound. It comes after the key: placed before it, it lowered the key listed first. **Estimates** before building, on `tune-order100`, of the change in how often an acceptable reading came first: fewer members missing, after the key, +2.3 points, with every order figure better or unchanged; the same before the key, +2.1, but the key listed first −0.2 and the chord among the first three −0.4; a complete chord against an incomplete one, without counting the members missing, +1.7; the fifth's absence counted after the other members', since "if a member of the triad is omitted, it will almost always be the 5th" (p. 121), +1.7, but every figure among the first two and three lower; notes outside the chord that move on by step (Temperley 2001, p. 153), +0.7, the chord among the first three −0.5; fewer notes outside the chord at the beat's onset, where ornaments are metrically strong (p. 154), +0.6 to +0.8 placed before or after the chord tones, the chord among the first two −1.4 to −1.8. **Finding:** on `tune`, with tied readings counted in every order alike, an acceptable reading is expected first at 69.4% of the music against 66.1%, and among the first two at 79.5% against 78.4%; the chord alone first at 78.5% against 75.4%; the poor readings expected before the first acceptable one fall from 0.83 to 0.76 a moment. Every expected figure is better or unchanged in every set and collection, and the readings offered are the same at every moment. The first rank holds 1.32 readings a moment against 1.65, and a tie decides the first place at 24.6% of the music against 40.1%. The scoring engine: 81.3% and 85.8%.
4. **A root close to the chord before** (`order.progression`). Of readings that the comparisons before do not tell apart, the reading whose chord's root lies closer on the line of fifths to the root of the chord heard just before it comes first, since listeners "prefer roots that are close to the roots of nearby segments on the line of fifths" (Temperley 2001, p. 152, the harmonic variance rule). The chord before is the one heard before the reading's chord in a way the music was heard, up to the report point, that holds the reading at the moment; of several such ways, the closest root counts. For a reading that no way holds, such as another answer to a question the notes leave open, the ways that hear its root at the moment count, and for a root that no way hears, such as another spelling of a chord heard, every way; at the opening, where no chord was heard before, a reading comes after those that have one. Only the chords before count, since the listener has not yet heard those after, and only the nearest one, not the centre of all the roots heard before, weighted by length and recency, that Temperley's program computes (p. 157), whose weights he leaves open. Where B and D sound after a chord on D, I⁶ in G, whose root G lies one fifth from D, now comes before iii in G, whose root B lies three fifths from it; each takes in both notes and lacks one note of its chord. It comes after the chord that sounds complete: placed before it, it lowered the reading listed first. **Estimates** before building, on `tune`, of the change in how often an acceptable reading is expected first (whole reading, chord alone), each placed after the chord that sounds complete: this comparison +1.0, +1.0, with no expected figure lower in any set or collection; placed before it, on `tune-order100`, −0.1, −0.1; the norms of progression in a key that Kostka, Payne and Almén chart (pp. 103, 106), +0.4, +0.5; the bass struck with the chord at the beat's onset as its real bass (pp. 115, 134), +1.0, +0.9; a triad not heard in second inversion, which "is not used as a substitute for the more stable root-position or first-inversion sonorities" (p. 133), +0.8, +0.8; a chord that begins by the beat's onset (Temperley's strong beat rule, p. 151), +0.5, +0.4; the last three with this comparison, +2.1, +2.0; notes outside the chord counted, before the chord tones, only where they are not metrically weak and left by step (the ornamental dissonance rule, pp. 152–154), +0.9, +1.0, but the chord among the first three −0.3. A chord in root position before one inverted would add +2.2, +2.1, but no source states it as a listener's preference, and Temperley finds that a common-practice listener does not prefer the bass note as the root (p. 295). **Finding:** on `tune`, an acceptable reading is expected first at 70.3% of the music against 69.4%, and among the first two at 79.8% against 79.5%; the chord alone first at 79.5% against 78.5%; the key alone is unchanged; the poor readings expected before the first acceptable one fall from 0.76 to 0.74 a moment. Every expected figure is better or unchanged in every set and collection, and the readings offered are the same at every moment. The first rank holds 1.14 readings a moment against 1.32, and a tie decides the first place at 12.8% of the music against 24.6%. The scoring engine: 81.3% and 85.8%.
5. **The bass at the beat's onset** (`order.bass`). Of readings that the comparisons before do not tell apart, the reading whose bass is the note sounding lowest at the onset of the moment's beat comes first, since "your analysis of the 'real' bass note will depend on the context, taking into account such factors as metric placement, duration, and register" (KPA p. 134), the note at the start of a bass arpeggiation being "the primary bass note" (p. 115), and Lerdahl and Jackendoff's listener prefers "a metrically stable bass" (Temperley 2001, p. 47). Only the onset counts, which has been heard by the report point. A bass enharmonic with that note counts as that note. Where no note sounds at the onset, or a single line in unison or octaves, whose lowest note may be a melody note with no bass under it, the comparison tells no readings apart. Where B sounds lowest at the start of the beat, with C♯, D, F♯ and A above it (Bach's chorale 92, m. 11), i in B minor, whose bass is B, now comes before III⁶ in B minor, whose bass is F♯; each hears two of the notes outside its chord and sounds complete. It comes after the root close to the chord before: placed before it, it raised the reading listed first more (+0.63 points on `tune`) but lowered the key among the first three on `tune` and failed five collections. The first version also took the lowest note of a single line as the bass; Textbooks then lost the chord among the first two, where a lone melody note began the beat. Where the chord changes in the middle of the beat, the bass of the beat's onset still counts, as the beat's real bass; taking instead the lowest note where each reading's chord begins kept only a third of the gain in the estimate. **Estimates** before building, on `tune`, replaying the ranks recorded with `order.progression` (whole reading, chord alone, expected first among moments where an acceptable reading is offered): this comparison +0.50, +0.42 after `order.progression` and +0.69, +0.56 before it; without single lines, +0.53, +0.45; at the onset of each reading's chord, +0.18, +0.19. A triad not heard in second inversion would add +0.36, +0.33 after `order.progression`, +0.70, +0.65 before it, but no source states it as a listener's preference: KPA say the six-four "is not used as a substitute for the more stable root-position or first-inversion sonorities", a matter of the style's usage, and that "our twenty-first-century ears might not easily hear the dissonance" (p. 133), and ASC find the six-four consonant or dissonant by how it is used, not by the chord itself (pp. 341–342). **Finding:** on `tune`, an acceptable reading is expected first at 70.8% of the music against 70.3%, and among the first two at 79.9% against 79.8%; the chord alone first at 79.9% against 79.5%; the key alone is unchanged; the poor readings expected before the first acceptable one fall from 0.737 to 0.729 a moment. Every expected figure is better or unchanged in every set and collection, and the readings offered are the same at every moment. The first rank holds 1.07 readings a moment against 1.14, and a tie decides the first place at 6.9% of the music against 12.8%. The scoring engine: 81.3% and 85.8%.

## How the states read in an explanation for a learner

Explanations of the readings offered are for learners: they start with the music, in plain sentences, with no terms of the model ("in play", "unsettled", "the listener"). Explanations of a reading that is not offered are for developers and may name rules and events.

- **Settled:** "G, B, D and F sound together: a dominant seventh chord, V7 in C."
- **Unsettled chord:** "So far only D and A have sounded, so the chord is built on D; its third has not yet sounded, so it could still be major or minor." Then: "The F♯ on beat 3 makes it D major."
- **A note whose kind is not yet shown:** "The E on the beat is not part of the chord. It is approached by step; how it moves on will show whether it is a passing tone or a neighbor tone."
- **Open question:** "Either reading is correct here. The F sounds for only part of the chord, so it can be heard as the seventh of V7 or as a passing note over V."
- **Key at the opening:** "The first notes fit C major, G major and A minor alike; nothing yet points to one of them."
- **Another key in play:** "The F♯ and the move from D major to G major make G sound like a tonic. Whether this is a brief turn toward G within C or a change of key is a matter of hearing, and both are correct analyses."
- **A pivot:** "This C major chord is I in C. The F♯ that follows shows the music turning to G, and in that light the chord can also be heard as IV in G."
- **An expectation open:** "This dominant may end the phrase as a half cadence, or lead on to the tonic."
- **Contradicted** (developers only): "ruled out at beat 2: F♮ sounds where D major has F♯ (the chord's third, KPA pp. 38–40)."

## Decisions the sources do not settle

1. **An open question is one reading** with the question marked, split only where a later event bears on its answers differently (principle 3).
2. **The state is what the conditions test**, not what the tendencies use; histories that leave the same state are one, with their pasts kept beside it (principle 5).
3. **No time limits.** A reading leaves play only by an event in the notes; a pedal's line is followed across a rest of any length.
4. **The opening key** is the keys whose scale holds the notes heard, one unsettled reading, settled by a sign whose tonic the notes state.
5. **A key in play is one reading**, "a local tonic X within K", answered both ways when offered, even after a cadence in X; the chord that brings X in, or sounds as X comes in, is named in X as well, from where it began.
6. **A pivot's reading in the new key** is added once a sign of the new key is heard within the look-ahead, on a way on that holds the new key as a key area; a history that names a chord in a key it never hears brought in leaves play.
7. **The key before** is held while another key is in play and unconfirmed, and dropped once a cadence confirms the new key or its span ends.
8. **Minor to its relative major** enters only on the relative major's own dominant–tonic or a cadence in it.
9. **The chord before stays held through a chord the notes state** only over a passing or neighbor bass, struck by step, or over a pedal point that is not the new chord's root, until the chord before returns. A bass struck just after its line rests is approached by no note, unless struck again at the same pitch under a chord it sounded under before the rest and whose root it is.
10. **A note whose leaving fits no kind** contradicts the chord in all music; a nonchord tone must move to a member or to a nonchord tone of a kind its line shows, and one left by leap must leap to a member unless its line comes back by step. Where the notes state no chord, a note next to a rest of every voice fits no kind.
11. **V and vii° in turn** are no change of chord.
12. **Temperley's beats-only harmonic changes** and the chorales' unsyncopated harmonic rhythm are not conditions.
13. **The implied harmony of a line** is one unsettled reading of the chords that hold the notes sounding; a chord that takes a note of the line as outside it is a reading of its own.
14. **The cadential six-four's metric position** is a sign, not a condition.
15. **Questions that turn on grouping** (half cadence or evaded, deceptive or evaded, I–V–I) stay open unless a phrase boundary is heard.
16. **An abandoned cadence with no dominant** lapses when a chord after the pre-dominant is not a root-position dominant.
17. **The local tonic of an applied chord** lasts through the applied chord and the chord after it, unless a cadence in it is open, a further sign brings it in again, or it is the dominant's key with the raised fourth the last form of that degree heard. A dominant diatonic in the key held brings in no key, except a minor key's relative major (decision 8) and the key on a minor key's lowered seventh ([A minor key's scale](#a-minor-keys-scale-as-the-signs-read-it)).
18. **The local tonics possible are one set** in a state, each following its own events; a cadence in one keeps only that one.
19. **The local tonic of a tonic six-four** lasts through the six-four, its dominant and the chord after the dominant.
20. **A chord begins only where the chord changes**: restated, restruck, over a new bass or named in another key, it goes on; a new bass among its members, with no note outside it within a quarter note, brings in no other chord.
21. **The bass heard under a nonchord tone in the bass** is the member of a reading's chord last heard lowest since that chord began in its history.
22. **A chord is named only in a key in play**, at every slice it sounds.
23. **The other mode of a key in play** names chords only while it has taken over, from its third heard without the key's own third until the key's own third sounds again. A minor key stays minor at its major tonic triad where the minor third was the last heard and no new group has begun.
24. **A reading of an earlier moment is borne out** by its bass heard and the members that identify its chord, in the moment's slice, its beat or its chord's span as its history heard it, from every history alike and with no measure of fit. Where the notes bear out none, every reading in play is offered.
25. **The bass of an accompaniment figure** within a beat is the member of a reading's chord lowest in register among the notes in the beat, at every slice of that beat.
26. **Every phrase ending in play that the notes have not contradicted is offered.**
27. **A seventh chord's ninth** above the bass, left down by step, by a leap down to a member or struck again, is member or nonchord tone, open: its leaving rules nothing out.
28. **A member's letter altered** rules the chord out only in the member's place; a note enharmonic with a member is that member.
29. **An augmented sixth chord**, its augmented sixth sounding, brings in the key whose dominant it leads to, lasting as an applied chord's local tonic does.
30. **A seventh chord's root and seventh**, and an augmented triad's raised fifth, count as heard only where no other chord the notes state is in play over the chord.
31. **Histories that leave one state share their past and their future.** The readings of a moment are offered from every state held at its slice that leads on to the report point, from every history that left the state and every way the music went on from it; which history the search stored decides nothing.
32. **Which state is listed first decides nothing.** A reading held by several states is offered from all of them alike, and its open questions are answered from each. Readings offered that no comparison tells apart share a rank, and are listed within it in the order of the states that give them.
33. **The lines** are the parts and voices as written.
34. **A note a line leaps away from is heard sounding to the line's return**, where the line comes back to it with every note between reached by leap, moves on its own, and repeats its pattern of leaps; it is heard from the slice where the pattern comes round, once that slice has sounded by the report point.
35. **A turn of a figure** runs from a note to the line's return to it with nothing lower between, or to a lower note; at its end the notes struck since are heard only while they sound. The turn whose first note is lowest gives the figure's bass.
36. **A single chord skip** while every other line holds keeps the note leapt from heard while it fits one triad or seventh chord with the notes sounding. Not built.
37. **The chord conditions read the notes the texture analysis finds sounding**, and the kinds of nonchord tone are read within each implied voice. Not built.
38. **A change comes into play** where a note outside the chord held is struck and the notes sounding hold a whole triad with it, or a whole triad of a held seventh chord's members while its root is silent. A seventh above the root counts as no note outside the chord. Reading the change from the texture analysis and placing it where its notes began is not built.
39. **A seventh chord's root and seventh** count as heard only where both sound at one slice or within one turn of a figure. Not built.
40. **A note exactly the look-ahead after the moment is within it.** Times are sums of written durations in floating point, so after triplets a note written exactly at the end of the look-ahead can still fall just past it.
41. **A chord brought in by the notes the voices move to** holds the bass and any two pitches by default; `chord.propose_resolution.holds` 1 requires every note a voice moves to, and 2 the upper notes that do not move as well.
42. **A short measure is measured from its end, as an upbeat** to the music after it: its beats are counted back from the barline that ends it, and its first note is no downbeat. B&S describe this for a piece's first and last measures (p. 37); the model applies it to every short measure.
43. **A chord a major key has only as borrowed by way of its lowered seventh degree** (♭VII, ♭III) brings no key in (KPA pp. 362–363).
44. **A chord's notes foreign to the key held count toward a sign** except as a chromatic passing or neighbor tone with no other member of the chord beside it.
45. **The home key comes back** while the key area is its dominant's key at the area's tonic chord with the home key's fourth degree added as its seventh, the root, third and seventh heard and the seventh sounding as a sign's notes do: the home key comes into play as a local tonic, lasting as one brought in by any sign other than an applied chord (ASC p. 252; Caplin p. 121).

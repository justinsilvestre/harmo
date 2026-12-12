# Design: a listener's memory

*Status: in progress. Step 1, a measurement, is done. Step 2 has built the memory and moved the key-area rules to it, with every result unchanged ([what step 2 built](#what-step-2-built)). Step 3 has made the first rule that the memory changes, crediting a dominant's goal from the open items ([what step 3 built](#what-step-3-built)). Step 4 has replaced the beam's fixed count with a criterion of plausibility ([what step 4 built](#what-step-4-built)). Step 5 has made one mechanism for judgments that settle later, and used it to count part of a tonicless key area as the area opens ([what step 5 built](#what-step-5-built)). Steps 6 and 7 are not being pursued.*

## Summary

A listener hears each chord in the light of what they have already heard: the key they are in, the chord that came before, a cadence a few bars back, how fast the harmony has been moving. In harmo, a **rule** is a piece of code that raises or lowers a reading's score according to a principle from a cited source. Few rules take earlier music into account today. Those that do each compute what they need from the earlier music separately, over a span chosen for that rule alone, and the result is used only in that rule's score.

We propose to give the engine a memory: one place that keeps what the listener has heard so far and updates it as the music arrives. Rules will get what they need about earlier music from the memory instead of each computing it separately. The memory will let context shape every part of the analysis: which readings the search keeps, how readings are ranked and offered, and how keys, chords and their functions are scored. It will also let explanations say what the listener remembered and where they heard it.

We plan to start with a measurement that tells us which kinds of memory separate good readings from poor ones, and to build those first.

## Background

### What we mean by context

By context we mean anything the listener has heard up to now that bears on a reading, apart from the notes sounding at that moment. Some examples of what we have in mind:
- what was heard before the moment: the key established, the chords leading in;
- what has been heard since the moment: a seventh that fell, a cadence that arrived, a resolution that did not come;
- what the listener has built up over the piece: the metre, how fast the chords have been changing, where they are in the phrase;
- how a reading's own layers fit together: whether its chord functions in its key as its Roman numeral claims.

The listener only reflects on what has been heard. A reading of an earlier moment can change in the light of music heard since, but nothing is ever judged from music not yet heard.

Two terms matter throughout. A **reading** is how one stretch of music is heard: a chord, its key, and so its Roman numeral, such as V⁷ in G. An **interpretation so far** is a sequence of readings covering all the music heard up to a moment, with the key changes and cadences that follow from them; where the sentence has just said "so far", we write simply "interpretation". During the search the engine holds many interpretations so far at once, and keeps the best-scoring ones in its **beam**. At each moment it offers several readings, taken from different interpretations.

### How the engine uses context today

The engine already uses some context, but in a limited way:
- **Each rule uses its own span of earlier music.** `key.context_profile` uses the notes of roughly the last 64 quarter notes, halving their weight every 16. `key.area_duration` uses everything since the current key began. `function.diatonic_preference` uses the one or two chords before. When two rules need the same fact, such as whether a cadence has confirmed the key, each computes it separately. (The appendix lists every rule that uses earlier music.)
- **Context only adds to a score; it never changes how a judgment is made.** For example, the penalty for a note outside the chord is the same in the middle of a phrase as at a cadence, and the same whatever key the passage has been heard in. Context comes in only as other rules' scores, added alongside.
- **Explanations can't say what was remembered.** `harmo explain` can say "the music heard so far fits C major best", but not "the listener has heard G confirmed by the cadence at m. 26", because nothing records that cadence as something remembered.

### Why this matters now

Recent rounds point to context as the missing piece.

- **The search throws away good readings.** Round 38 found that 96% of the expert readings missing from what the engine offers two bars later were not cut by the offer margin: the search had already discarded them. It decides what to keep by scores built almost entirely from the notes at each moment. A listener keeps a reading in mind because it is plausible given what they have heard, and that takes context.
- **The rules can't tell apart readings of the same notes.** Rounds 36 and 37 found that the good readings the search holds but ranks too low are mostly the same notes heard another way: another inversion, a seventh chord that absorbs a passing note, or the same chord in another key. Rules that score only the notes sounding at the moment cannot separate these. Round 37 named the evidence that might: the bass a held note sounds over, and the key context. Both are context.

### A lesson from earlier rounds

Rounds 10 to 12 tried rules that raised an interpretation's score for its own past, and every one made the engine less accurate. They rewarded things like how long a key area had lasted, or whether a cadence had confirmed it.

The trouble is that a wrong interpretation so far builds up the same kind of past as a right one. Take a passage in C major that turns briefly toward G: a D7 chord, then a G chord. One interpretation hears a turn within C (V⁷/V, then V); another hears a change of key to G (V⁷, then I). Both heard the same notes. But only the second remembers "a cadence in G", because only it chose to hear those chords as one. A rule that raises the score of a confirmed key therefore raises this interpretation's score for its own way of hearing the chords, and does the same for every interpretation that changes key at a dominant and its tonic, right or wrong. Rewarding a key for lasting long fails the same way: a wrong interpretation in G lasts exactly as long as a right one.

So the design follows one principle: **no rule raises an interpretation's score for what that interpretation remembers of its own hearing.** What decides between interpretations is memory the notes write: things every interpretation heard, but which fit one better than another. In the example, that would be how firmly C was established before the two interpretations parted (by cadences in C that both remember), and whether what has been heard since bears out the change of key (F♯ kept and F♮ not heard again) or not (the music turning back to C).

## Goals

We want:
- One memory from which every rule gets what it needs about earlier music, so each fact is computed once.
- Context that can change how a rule scores an interpretation so far, not only add a separate score.
- Explanations that say what was remembered and where it was heard.
- How long each kind of thing is remembered set in one place, per kind, and easy to change.

We want to avoid:
- Looking ahead in the music. The memory holds only what has been heard.
- One shared hearing for all interpretations so far. Harmonic analysis is interpretive, and harmo is meant to show the different ways music can be heard, not to settle on one. Each interpretation keeps its own memory of how it heard the music.
- A single memory length or window for everything.

## The design

### Two parts: shared and per-reading

Some of what the listener remembers depends only on the notes: which pitch classes have sounded and how recently, and the metre. Every interpretation so far would remember these alike, so we'll compute them once per moment and share them.

The rest depends on how the music was heard: the key held, the cadences heard, an applied chord still waiting for its goal. An interpretation that hears m. 2 in B♭ major remembers a different past from one that hears it in C. Each interpretation will therefore keep its own memory. We considered a single memory for all interpretations, but it would have to pick one hearing to remember, committing the listener to one interpretation. An earlier study measured what that costs with a single key for all interpretations, changed only when another key led clearly: the key at the time matched the expert's 2.5 points less often.

### What the memory holds

We'll start with the kinds of memory below, chosen because existing rules already compute them or recent rounds pointed to them. They are a starting point, not a limit: anything the listener hears that bears on a reading can become a new kind in the same way.

- **Pitch memory** (shared): how much each pitch class has sounded, recent music counting most. This replaces the window that `key.context_profile` keeps today. Temperley's key model hears each passage in the light of the music before it, with the key tending to persist (2001, pp. 187–188).
- **Metre and pace**: the metre comes from the score and is shared. The pace, meaning how fast the chords have been changing, depends on where an interpretation so far has heard the changes, so each interpretation keeps its own. Kostka, Payne and Almén call this the harmonic rhythm (2023, p. 149), and Temperley's metrical model prefers evenly spaced beats (2001, p. 34).
- **The key held** (per interpretation): the key, where it began, what confirmed it and where (a cadence, a fermata, a cadential six-four), the key before it, and the home key heard at the opening. A cadence is what confirms a key (Caplin 2024, p. 23); time alone does not. Kostka, Payne and Almén name a cadential six-four and dominant in the new key, the time spent there and its accidentals used consistently among the factors that may convince a listener of a modulation (2023, p. 299).
- **Open items** (per interpretation): things heard whose completion hasn't been heard yet, such as an applied chord waiting for its goal, a dominant waiting for its tonic, or a seventh or suspension not yet resolved. An item closes when its completion is heard, or when something else is heard instead, which is itself worth knowing: a resolution that did not come, as in a deceptive cadence (Kostka, Payne and Almén 2023, pp. 147, 256–260).
- **Cadences heard and place in the phrase** (per interpretation): the last cadence heard (its kind, key and place) and how far into the current phrase the listener is. Caplin ties kinds of progression to places in a phrase: progressions that prolong the tonic to beginnings, cadential progressions to endings (2024, pp. 21–22). For now phrase endings are known only from printed fermatas, so this will be exact only in the chorales.

Working memory holds only a few items at once (Cowan 2001), so we'll keep each kind small: one open item per kind of chord, for instance, and one cadence.

### How long things are remembered

No rule will set its own span of earlier music. Instead, each kind of memory has its own way of lasting:
- pitch memory fades gradually;
- the key held lasts until another key replaces it, and the home key lasts the whole piece;
- an open item lasts until it is completed or something else is heard instead;
- pace is a running estimate, updated at each change of chord.

A new kind may need another way of lasting. Where a kind has a number, such as a rate of fading, the number belongs to the kind, with a default and a source like any rule parameter, so we can change it without touching a rule. Where the literature gives an event rather than a length, as with a cadence confirming a key, the event is the boundary and there is no number at all.

### How rules use the memory

A rule will look up what it needs in the memory instead of computing it from the earlier music: which key is held and what confirmed it, whether an applied chord is waiting for this chord as its goal, how fast the chords have been changing, whether a phrase has just ended on this tonic. Each value comes with the memory item it was taken from, so the rule's finding (the record of what it scored and why, used by explanations) can cite it.

Memory can then change how a rule scores an interpretation so far in two ways:
- **It can decide which test applies.** For example, a change of chord on a beat would be scored against the pace heard so far, not against the metre alone.
- **It can decide how much something counts.** For example, a note the reading has already explained as part of an earlier chord would not count a second time as evidence for another key.

Each such change will be a new form of a rule, with its own citation, switched off until it passes the usual checks ([measures.md](../measures.md#keeping-a-change)).

The search uses the same scores, so memory will shape it too. Which readings stay in the beam, which earlier reading a new chord or key builds on, and which chords are proposed at each moment are all decided by scores. A score that reads memory lets the search keep a reading because it is plausible given what has been heard, not only because its notes fit the moment.

One limit comes from the layers. The engine first identifies chords without reference to a key, then interprets them in keys. So a chord rule may use only the shared memory and the chord layer's own memory, never anything that depends on a key; a key-layer rule may use both.

**The memory uses only music already heard.** Every memory item is formed from music already heard, plus the two quarter notes after each moment that rules may already use. So the existing test that what is heard at each moment does not change when later music is removed will cover the memory without change.

**A rule uses only its own interpretation's memory.** Some facts describe the whole set of interpretations the engine holds, not any one of them: "the key has been uncertain since m. 2", for instance, meaning the interpretations held disagree about it. A rule must not use such a fact, because then one interpretation's score would depend on which other interpretations the engine happens to hold. Facts like this can appear in reports and explanations, but not in scores.

### When something settles later

Often a judgment depends on something that hasn't settled yet. Is this F chord the goal of the applied chord before it, or the start of a new key? We'll score such judgments under what is known so far. When the matter settles (a key is confirmed, an applied chord reaches its goal, a seventh resolves), we'll add the difference to the score of the interpretation so far at that moment, citing both the memory item and the earlier judgment.

We won't rewrite earlier scores, because the search has already compared and discarded readings by them. Two rules already work this way: `key.unconfirmed_departure` subtracts part of its penalty when a key area opens and adds it back when a cadence confirms the key, and `chord.implied_harmony` does the same for a chord change heard in a single melodic line. We'll make that pattern general.

Round 12 gives a warning here: leaving penalties out of the search's comparisons for a while favoured every early change of key, right or wrong. So we'll set and measure, for each kind of judgment, how much of it counts before it settles.

### Explanations

The search will store only the values that scoring needs. When someone asks for an explanation, we'll rebuild the memory along the interpretation so far that the reading belongs to, recording the rule finding that formed each item, just as findings are rebuilt today ([engine.md](../engine.md)). This costs nothing during the search, and the record can't drift from the scores. `harmo explain` will then say what was remembered, and with `--sources`, which rule finding formed it.

## Examples

Three places in the Bach chorales show the kind of evidence memory adds. In each, the engine holds a good reading but ranks it below another reading of the same notes.

**The same chord in another key: chorale 11, m. 2, beat 1.** An F major chord, with four readings offered: V in B♭, I in F, IV⁶ in C and IV in C. Two quarter notes later the engine ranks V in B♭ first and holds I⁶ in F, an expert's label, just below it. Its reasons today are all additive: the change from C costs something, the B♭ counts against C, and the music so far fits C best. What a listener also remembers is that m. 1 ended on V⁴₂/IV in C, an applied chord whose goal is this very F chord, and that the B♭ in its bass was its seventh. With memory, the F chord arrives as the goal of an open item, and the B♭ has already been explained as part of a chord pointing to F within C. The explanation could say: "The listener has heard C major since the opening and, at m. 1, beat 4, an applied chord, V⁴₂/IV, whose goal is this F chord. The B♭ in its bass points to F within C rather than to B♭ major."

**An inversion and a cadence: chorale 45, m. 10, beat 1.** A D major chord over F♯ on the beat, with E in the bass on the off-beat and D on beat 2. The engine holds I⁶ in D, a defensible reading, well below I in D, an unexplained one, and at first hears a perfect authentic cadence in D. In this chorale the chords have been changing every beat or half beat, so a listener who has heard that pace expects I⁶ on beat 1 and a new chord on beat 2; one chord held across both beats over a moving bass would be unusually long. Memory of the pace is the evidence. The cadence also shows why cadences must be remembered per interpretation so far: only interpretations with root-position I there hear one. When the hearing turns to B minor at beat 4, the interpretation ranked first no longer remembers a cadence in D, and the explanation can say so.

**A tonic at the start of a phrase: chorale 91, m. 5, beat 1.** The phrase before ends at m. 4 on I in A, with a fermata. At m. 5 the engine ranks IV⁶₅ first and holds I in A, an expert's label written another way, below it. The rule that penalises notes outside the chord lowers I more than any other rule does, because it penalises them the same way anywhere in a phrase. A listener remembers that a phrase has just closed on this tonic and a new one is beginning, where a progression prolonging the tonic is usual (Caplin 2024, pp. 21–22). The rule here would be narrow: a key-layer rule that weighs notes outside the chord differently for a tonic at the start of a phrase that follows a cadence on that tonic. Rounds 36 and 37 found that lifting readings held back by this charge without such a condition costs about thirty times what it gains, so we'd test this one before building it.

## Changes to the search

The search works as follows today. The engine moves through the score one **slice** at a time, a slice being a stretch of music in which no note starts or stops. At each slice it extends every interpretation so far that it holds by one step, scores the results, and keeps the best-scoring ones (until step 4, the best 80). The memory changes it in two ways.

**Each interpretation's memory is stored where its chord begins.** Most of what an interpretation remembers changes only when its chord or key changes, not at every slice. So we'll store each interpretation's memory where a new chord begins, and the slices that continue that chord will share it. The shared memory, pitch memory and metre, is the same for every interpretation, so we'll store it once per slice. This takes little space compared with what the search already stores. It will change how fast the engine runs, though, in one direction or the other, and we'll measure by how much when we first build it.

**Interpretations are merged only when their memories agree.** When a new chord begins, several interpretations may hear it the same way, as the same chord in the same key, while disagreeing about the music before it. The search then continues only the highest-scoring of them, and the others' version of the earlier music is dropped, on the reasoning that the music still to come will affect them all in the same way. Once rules use memory, that reasoning no longer holds: a dropped interpretation may remember a different past, such as a cadence that only it heard, and a rule using the memory would score what follows differently. So we'll merge interpretations only when they hear the new chord the same way and their memories agree on everything a rule uses; otherwise each continues. The cost is room in the beam, which holds a fixed number of interpretations: some of that room will go to interpretations that hear the present alike and differ only in what they remember. We'll measure how much, and whether it pushes out interpretations that hear the present differently.

## Plan

We'll do the work in seven steps. The first is a measurement that tells us which kinds of memory to build first. Whatever it finds, we'll go on to build the memory, since it is meant to replace every rule's own handling of earlier music; the later steps build it, start using it, and extend it.

**Step 1: find where to start.** This step changes nothing in the engine. We'll take a few facts the memory would hold, and check which of them tell good readings from poor ones. The candidates are: the key held and whether a cadence confirmed it; an applied chord or dominant still waiting for this reading's chord as its goal; how fast the chords have been changing, compared with where this reading's chord changes; a phrase that has just ended on this reading's tonic; and a cadence just heard. Following the principle in the background section, each fact is taken from what the compared interpretations so far heard in common before they parted, plus whatever each has left unresolved. We'll check the facts in two places:
- **Readings the search keeps but ranks too low.** `harmo probe-ranked-low --contrast`, a diagnostic command from round 36, compares each such reading with the one ranked first. We'll extend it to count, for each fact, how often the fact favours a good reading over a poor one ranked above it, against how often it favours a poor reading over a good one. If readings were lifted at random, the first would happen about once for every twenty times the second does; round 37's best attempt managed about one in nine.
- **Readings the search throws away.** `harmo probe-lost`, from round 35, finds good readings that the search dropped. We'll extend it to record the facts for the last interpretation that still held such a reading, and for the interpretations that outscored it. This shows which facts would have kept good readings, which matters most, since round 38 found that this is where most expert readings are lost.

The facts that best separate good readings from poor ones will decide which kinds of memory we build first, and whether our first use of them is in what the search keeps or in how readings are ranked.

**Step 2: build the memory without changing any result.** We'll build the shared pitch memory and each interpretation's memory of its key, and change the four rules that currently compute these for themselves (`key.context_profile`, `key.area_duration`, `key.unconfirmed_departure` and `key.absent_tonic`) to take them from the memory instead. Every figure from `harmo bench` must stay exactly the same, and we'll measure how much faster or slower the engine runs. `harmo explain` will then be able to name the key remembered, where it began and what confirmed it. We'll add a test that lists the rules still computing from earlier music for themselves, and move them over in groups, each move again leaving every figure the same. The risks are small differences from adding numbers in a different order, and lookups that turn out slower than expected.

<a id="what-step-2-built"></a>**What step 2 built.**
- **Where it lives.** The kinds of memory are in `crates/harmo/src/memory/`, each described with its sources like a rule; [engine.md](../engine.md#what-the-listener-remembers) describes them. The pitch memory is formed once per slice as the search reaches it. Each interpretation's memory is formed as a segment closes, from the memory before it and the segment as finally heard, and is stored once where the next segment opens; a hypothesis that continues a segment points to it.
- **Facts, not verdicts.** The memory keeps what was heard, such as the metric level at which each cadence's tonic arrived, and the rule decides by its own parameter whether that confirms the key. Numbers that shape the memory itself, the pitch memory's half-life and reach, moved from `key.context_profile` to the kind, as `memory.pitch.half_life` and `memory.pitch.reach`.
- **Open items from the start.** The cadences that confirm a key are found through open items: a root-position dominant, or a cadential six-four, left open by the last chord and completed or closed by the next. Step 3's applied chords and their goals can be added as further open items without changing how the memory is formed or stored.
- **Rules moved.** `key.context_profile`, `key.area_duration`, `key.unconfirmed_departure` and `key.absent_tonic`. A test lists the rule files that still compute from the earlier music for themselves.
- **Explanations.** `harmo explain` names the key the reading's interpretation held as its chord arrived, where the area began and what confirmed it, from the memory stored in the search rather than rebuilt, since that memory is already formed along every interpretation kept.
- **Running time.** Unchanged within the noise of a run: the memory is formed once per slice and once per kept segment, against walks back through the earlier music at every departure and close.
- **Not yet changed.** The search still merges interpretations that hear a new chord alike without comparing their memories, since no rule yet scores the memory differently from the earlier music it replaced; merging only where memories agree waits for the first rule that does.

**Step 3: the first rules that use memory to change a score.** Guided by step 1, we'll write new versions of rules that let the memory change how they score. Step 1 points first to open items, raising a reading whose goal has been heard (a goal not heard is no evidence against a reading, as at a half or deceptive cadence), and then to the key held, between readings of the same chord in different keys only. It also points to what the search keeps rather than to how readings are ranked, since these facts separate good readings from poor ones better among those the search drops than among those it ranks low. Each must pass the usual checks, and we'll compare the explanations from `harmo explain` before and after at the places it was aimed at. A change aimed at ranking also changes what the search keeps, so we'll judge every change on all the checks, not only those for the part it targets.

<a id="what-step-3-built"></a>**What step 3 built.**
- **A goal awaited.** The open items now also hold a dominant chord, in its key or applied to another degree, waiting for the chord it points to. The item outlasts a change of key, since the goal may be heard in a new key, and it is remembered from the first of a run of dominants on the same root.
- **One rule in place of two.** `function.goal_reached` reads the item and replaces `function.applied_resolution` and `function.dominant_resolution`. It credits the goal's arrival as they did, but no longer charges an applied chord whose goal is not heard.
- **Explanations.** `harmo explain` names the dominant the reading's interpretation remembered, as it heard it and where, and says when the reading's chord is its goal, as in "At m. 1, beat 4, it heard an applied chord, V⁴₂/IV, whose goal is this F chord."
- **Merging is still safe.** The rule scores as a new chord opens, and the search compares the interpretations that lead into a chord with that score included, so a merged interpretation's goal has already counted. What it leaves awaited depends only on the chord just heard, apart from where the run of dominants began, which no score reads.

**Step 4: keep interpretations by plausibility instead of a fixed count.** The beam now keeps the best 80 interpretations so far at each slice. That number is a limit on running time, set in round 4, not a musical one: after a clear cadence only a handful of interpretations deserve keeping, and in an ambiguous passage many more do. Round 35 found that simply widening the beam mostly kept poor readings, because the scores that decide what to keep depend almost only on the notes of the moment. Once those scores use the memory, we'll replace the fixed count with a criterion: keep every interpretation that is plausible given what has been heard, such as every interpretation within some score distance of the best. A ceiling will remain, but only as a safety limit on running time. This also means interpretations that hear the present alike but remember differently no longer take room from the others. We'll set the criterion from a stated principle, check how sensitive the results are to it, and judge the change by the usual checks.

<a id="what-step-4-built"></a>**What step 4 built.**
- **A margin, not a count.** The beam keeps every interpretation within 3.5 of the best. Beyond that gap, fewer than one interpretation in a thousand still has a reading offered later, which `harmo probe-recovery` measures. The level is stricter than the offer margins' one in fifty, since an interpretation dropped never returns.
- **One interpretation per key.** The beam also keeps the best interpretation of each key it would otherwise drop, whatever its score, since round 38 found that the gap does not tell apart readings of a chord in related keys. Without this, the margin alone dropped such readings and failed the checks.
- **A ceiling for running time.** At most 200 interpretations within the margin are kept; at this margin the ceiling seldom binds, so interpretations that hear the present alike but remember differently seldom take room from others.
- **Results and cost.** Against the fixed 80, more of the music has an acceptable reading offered, fewer alternatives are unexplained, and both experts' keys are offered more often where they differ, for about 38% more search time (commit d610489 gives the figures and the sensitivity to the margin).
- **Merging unchanged.** Interpretations that hear a new chord alike are still merged without comparing their memories, for the reason step 3 gives.

**Step 5: settling judgments later, for any rule.** We'll add unresolved items and cadences heard to the memory, and rewrite the two rules that already settle judgments later, `key.unconfirmed_departure` and `chord.implied_harmony`, to use the general mechanism, again with every figure unchanged. Then, for each new judgment that waits on something, we'll measure how much of it should count before it is settled. The risk is the one round 12 found: holding back penalties until later favours every early change of key, right or wrong.

<a id="what-step-5-built"></a>**What step 5 built.**
- **One mechanism.** A rule that judges something before the music that settles it has been heard counts a share of the judgment as it is made, set by its `provisional_share` parameter, and adds the difference when the matter settles (`crates/harmo/src/engine/provisional.rs`). It reads what the judgment waits on from the memory: the key held for a key area's confirmation and its tonic chord. `key.unconfirmed_departure`, `chord.implied_harmony` and `key.raised_fourth` use it with every figure unchanged; the last two settle within the segment they open, so nothing they wait on outlasts it.
- **Cadences heard.** The memory keeps the last cadence heard, in whatever key (`memory.cadences_heard`), and explanations name it where it is not the cadence that confirmed the key held.
- **A tonicless area counts from its opening.** `key.absent_tonic` charged an area whose tonic chord never sounded only as the music left it. It now counts 0.15 of the cost as the area opens, repays it when the tonic first sounds, and charges the rest on leaving an area whose tonic never did. More of the music has an acceptable reading offered and fewer alternatives are unexplained; the commit gives the figures. Larger shares added unexplained chord alternatives in the Well-Tempered Clavier beyond the checks' limit.
- **Shares measured and left.** Counting more or less of the other judgments before they settle, or crediting part of a dominant's goal as the dominant arrives, failed the checks or improved nothing, so their shares are unchanged.
- **Merging unchanged.** A provisional share counts part of a judgment before interpretations that hear a new chord alike are merged, so it narrows what the merged-away interpretations would have settled differently rather than adding to it. What remains unsettled at a merge, such as whether an area will be confirmed or will hear its tonic, depended on the merged-away memory before this step as well.

**Step 6: where the listener is in the phrase.** First we'll measure how much is at stake by giving the engine the experts' phrase endings, on the collections that mark them, as if it had heard them. If that helps enough, we'll have each interpretation recognise phrase endings from its own cadences. The risk is that phrase endings recognised as the music is heard are unreliable outside the chorales.

*Not pursued.* With the experts' phrase endings, a rule for the tonic at the start of a phrase changed no figure, and the place in the phrase decided only 2 of the 80 places where the engine goes wrong ([working from the places](#working-from-the-places-where-the-engine-goes-wrong)).

**Step 7: measure fading in beats rather than quarter notes,** for pitch memory and the pace of chord changes, as an earlier review of the cognitive literature proposed. This changes the memory only, not any rule.

*Not pursued.* Every use of the pace tried, with the experts' pace or a pace from the notes, traded offering fewer readings for losing one expert's chord where the experts differ, so measuring it in beats is not expected to help.

## Working from the places where the engine goes wrong

The steps above were chosen from the design's examples. A later study asked instead, at 100 places on `tune` where the engine falls short and some at random, what a skilled listener had heard by each moment that makes them hear it as the expert does (`tools/inspection/listener/`: the sample, the judges' brief and answers, and the tally). Of the 80 places where the engine falls short, 35 need nothing heard earlier: the notes of the moment decide them, or nothing heard so far would, or only what has been heard since bears the reading out. The key held and recent chromatic notes decide 20, patterns the piece has set up (the pace, the accompaniment figure, the bass line, a sequence, a return) decide 16, and familiar formulas, items awaiting completion and the place in the phrase decide 9.

**The pace from the notes, tried and not kept.** The first memory built from this was the pace, from the notes alone (`crates/harmo/src/memory/pace.rs`): the metric level at which the notes have been striking new harmonies, a new bass with at least one more new pitch class. It agrees with the pace of the main expert's chord changes in about half of the music, and where they differ it is mostly slower. Three uses were measured with `bench --expert-context`, each with the expert's pace and with the notes':
- **A change judged against the pace** (`pace`), in place of the downbeat alone. Fewer unexplained alternatives and a better order, but fewer readings offered and both experts' chords offered less often (with the notes' pace, 3.0 points less), and no more music with an acceptable reading.
- **Bass changes counted at the pace** (`pace_bass`). No figure moved.
- **A chord charged for going on through a new harmony struck at the pace** (`pace_hold`). The same trade as the first: with the notes' pace at weight 0.5, unexplained alternatives fall by 1.7 points and the order improves by 0.5, but both experts' chords are offered 2.5 points less often, losing most where the experts differ on a seventh, an inversion or how long a chord lasts. Restricting it to beats, to half bars, or to new notes outside the chord kept the trade. At the sample's places it brought the expert's reading into the offer at two places and lost it at two to four others.

So a pace that decides between levels of detail takes away the reading of the expert who hears the other level, even when the pace is the expert's own.

**The bass held, built and read only by the offers.** Where two experts agree and the engine offers their chord only in another inversion, about half the time their bass is a note heard as the lowest a moment before and lower than anything sounding now. The bass held (`crates/harmo/src/memory/bass.rs`) keeps that note while the lowest notes sounding lie more than an octave above it, for two quarter notes after it last sounded. Most of those places, though, are a bass arpeggiated within one harmony or moving across a change of chord in its own register; only about a fifth are a leap of more than an octave. Taken as the segment's bass in the search, the remembered note turned as many readings wrong as right; heard as a rival bass it changed nothing; offered beside any list it was mostly unexplained, above all as a six-four over the root of the chord before. Only a remembered root struck on a strong beat earns its place, offered last (commit 28628f6 gives the figures). The merging faults the judges found are mostly a matter of which note is the bass and which notes belong to the chord at the moment, more than of pace.

## Appendix: rules that use earlier music today

| What they use | Rules | Span | Will use instead |
|---|---|---|---|
| Pitch classes heard | `key.context_profile` | about 64 quarter notes, halving every 16; stops at a fermata | pitch memory |
| The bar's pitch classes | `key.segment_profile` | the current bar | unchanged (the moment itself) |
| Signature and opening | `key.signature`, `key.opening_tonic` | the whole piece | the key held (home key) |
| The current key area | `key.area_duration`, `key.unconfirmed_departure`, `key.absent_tonic`, `key.modulation`, `key.raised_fourth` | back to where the key began, or the segment before | the key held |
| The chord before | `function.applied_resolution`, `function.dominant_resolution`, `key.cadential_confirmation`, `key.six_four_tonicization`, `function.diatonic_preference` | one or two segments | open items; cadences heard |
| The chord layer's past | `chord.harmonic_variance`, `chord.implied_harmony`, `chord.six_four`, `chord.augmented_sixth_bass` | the chord before | the chord layer's own memory |
| Phrase | `key.phrase_close`, `function.picardy_third` | printed fermatas only | cadences heard and place in the phrase |
| Metre | `chord.strong_beat`, `chord.thin_texture_rhythm` | the time signature; no memory of pace | metre and pace |
| Notes around the moment | `chord.ornamental_dissonance`, `chord.compatibility`, `chord.seventh_evidence`, the bass rules | the slice before, and two quarter notes after | unchanged (the moment itself) |

Six more key rules, switched off by default, each have their own reach of 8 or 16 quarter notes or the key area before. The cadence detector and phrase reader, which run after the search, keep their own memory of cadences and phrase endings, but no rule can use it.

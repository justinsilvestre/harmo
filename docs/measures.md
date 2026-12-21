# Measures

This page says which pieces the engine is measured on, what the five verdicts given to its readings mean, and the checklist by which each change to the engine is kept or rejected. `harmo bench` prints the figures, `harmo differences` lists where the engine differs from the experts, and `harmo results` writes the summary in RESULTS.md.

The engine is compared with expert Roman numeral analyses, mostly from When in Rome, a collection of published analyses, and the collections that AugmentedNet, a neural network for Roman numeral analysis, was trained and tested on. Labels are compared at every thirty-second note, called a **frame**, so a chord that lasts longer counts for more.

## Which pieces are measured

- **The pieces used for tuning** (`tune`): every piece outside AugmentedNet's test split, 975 in all. Changes are tried and judged on them. Each collection has its own subset: `tune-<module>` for each of AugmentedNet's collections, such as `tune-mps` (Mozart's piano sonatas), and `tune-<category>` for When in Rome categories that AugmentedNet does not use, such as `tune-early_choral`. A smaller split, `dev`, holds AugmentedNet's 45 validation pieces. `tune-order100` holds 100 pieces of `tune` drawn once with a fixed seed (`crates/harmo-bench/src/sets/tune-order100.txt`), for trying changes to the order of the readings offered cheaply; a change is kept or rejected only on the full sets.
- **The test pieces** (`test`): AugmentedNet's test split, with one subset per collection, such as `abc_dcml` (Beethoven's string quartets) and `bps` (the first movements of Beethoven's piano sonatas). They are used only to report figures, never to choose a change.
- **The pieces with two or more expert analyses** (`agreement`): 150 When in Rome pieces, 100 Bach chorales and the Mozart sonatas. They show how often experts differ, and whether the engine offers both experts' readings where they do. `agreement-tune` leaves out those in the test split. TAVERN's two analyses per piece are reported under `tune-tavern` but are not part of `agreement`.

## Practical verdicts

At each moment the engine holds **hypotheses**, each an interpretation of the music heard so far, one for each listener state ([search.md](search.md)). A **reading** is how one stretch is heard: a chord in a key, with its Roman numeral. The engine offers every reading of each moment that the notes heard bear out, the **readings offered**, listed with the likeliest first by comparisons that the sources state ([design](design/listener-state.md#the-order-of-the-readings-offered)). Every frame an expert labels falls, for each reading, into one of five verdicts, decided by the experts' labels, the notes of the score and cited rules of labelling, never by the engine. A label that is not the expert's is judged by what the sources say of each way in which it differs ([open-and-determined.md](open-and-determined.md)):
- **Right:** the label is exactly an expert's.
- **Written differently:** it differs from the expert's in notation only.
- **Defensible:** it gives another answer to a question the sources leave open, and the notes meet the conditions of that answer. Only one such question may separate it from the expert's label; a label that needs two answers to reach it is unexplained.
- **Against a tendency** (tendency): it differs in a way the sources settle only by a tendency: they say which reading is more usual, not that the other is wrong.
- **Unexplained:** the rest: a difference no source accounts for, or one against what the sources fix. This is a ceiling on what is wrong, not a count of errors.

An **acceptable** reading is right, written differently or defensible; a **poor** one is against a tendency or unexplained.

<a id="written-differently"></a>**What counts as written differently.** Four conventions of notation, each with a cited source:
- the cadential six-four written as I64 or as V64, which "does not represent a tonic triad" (Kostka, Payne and Almén 2023, p. 135; Caplin, *Cadence*, p. 59);
- over a pedal point, the expert's chord above it in another inversion, since "inversions above the pedal point are not indicated" (p. 210);
- a leading-tone triad or diminished seventh applied to the same root in either mode (vii°7/V and vii°7/v), which name the same notes (p. 297); and after a chord leading into a key (V7/V), that key's tonic written relative to it (I/V in C) against the same diatonic chord (V) (pp. 256, 288–289), except its six-four and the key's other chords;
- the expert's chord and numeral in the same key spelled another way, since "no modulation has occurred because the keynote is unchanged" (p. 300).

The relations on the whole label are the `Credit` enum in `crates/harmo-bench/src/equivalence.rs`, and the conditions are in the `equivalence_*` modules beside it.

<a id="defensible"></a>**What counts as defensible.** The open questions of [open-and-determined.md](open-and-determined.md), each where the notes meet its conditions.
- **On the whole label:** a triad against its own seventh chord, where the expert writes both in turn or the seventh sounds for only part of the chord (pp. 219, 247); one chord in two inversions where the expert relabels it as the bass moves, or either of two notes taken as the bass, the lowest or the one struck first (p. 134); a chord in root position against the same chord with its third in the bass, where the bass moves between the two under the expert's label, each the lowest note under another for an eighth note or more, and the bass named is the lowest within a quarter note of the moment (pp. 115, 134); a tonicization against a short modulation, where an applied chord (V/V in C) is read in its key (V in G) only if the music after it goes on with a chord of that key (pp. 298–299, 312; Caplin, *Cadence*, pp. 121–122); the same change of key placed at another chord up to 8 quarter notes away, every chord between common to both keys (pp. 302–304; Burstein and Straus 2016, p. 371); a rootless dominant seventh against the leading-tone triad over the same bass, and V against a leading-tone chord the expert writes in turn (Condit-Schultz et al. 2018, p. 67); a brief passing or neighbour chord labelled or left inside the chord around it, and over a pedal the chord of the pedal note named over the whole pedal, both a level of detail (Burstein and Straus 2016, pp. 330–331).
- **On the key, with the expert's chord:** a change of key placed at another chord within 8 quarter notes; a tonicization against a modulation to the same key nearby; the relative key, where the expert's labels within 8 quarter notes hold an authentic cadence in it and none in the expert's key (p. 11; Burstein and Straus 2016, p. 374; Caplin, *Cadence*, p. 588; p. 298).
- **On the chord, with the expert's key:** the lowest note sounding under another taken as the bass; the chord with or without its seventh, where the seventh sounds or is silent accordingly; the dominant against the leading-tone chord of the same tonic; IV with its added sixth sounding against ii65 (pp. 240, 419); and, where the notes state no chord ([below](#thin-textures)), another chord that fits them at least as well as the expert's, at the moment, over the span the two labels share and over the expert's whole chord (pp. 131, 213; Temperley 2001, p. 160).

The conditions and sources are in `Credit`, `KeyVerdict` (`crates/harmo-bench/src/practical/key.rs`) and `ChordVerdict` (`crates/harmo-bench/src/practical/chord.rs`).

<a id="tendency"></a>**What counts as against a tendency.** The expert's chord in the other mode of the expert's tonic, since borrowed chords come mostly singly in a major key and the minor tonic "more often in longer passages in the parallel minor" (p. 362); and the expert's key under another numeral, such as V/IV against I, which composers mostly avoid since V/IV sounds like I (p. 257).

<a id="unsourced"></a>**Named, without a source.** Three relations have no source; the bench names them and counts them as unexplained: the expert's label up to an eighth note early or late (`Timing`); over a held bass that every chord above contains, the expert's root-position chord named over that bass (`HeldBass`); and, where the notes state a chord, another chord whose root and third sound and which fits the notes as well as the expert's (`ChordVerdict::Fit`, a template fit after Pardo and Birmingham 2002). The relative key is otherwise unexplained.

Where several relations hold, the one of the best nature decides: notation, then an open question, then none. Relative or parallel keys never count as written differently or defensible, nor do an applied chord read from another key or roots a third apart other than V against vii°.

Runs record the scheme they were judged by as the setting `verdict_scheme`. The present scheme, 7, judges each reading offered within the reading of the piece of every hypothesis it is offered from, the best verdict counting ([below](#offered-in-context)). `bench --compare` refuses to mix runs judged by different schemes.

Where a piece has two experts, the better verdict counts. Shares are of frames. They are given for:
- **the reading ranked first at the end,** once the whole piece is heard;
- **the reading ranked first at the time,** the first reading offered two quarter notes after the moment, for information only;
- **the readings offered,** judged as they stand 8 quarter notes after the moment, once the engine has settled them. Two figures come from them: the **best offered**, the best verdict among them at each moment, and the **alternatives**, every reading offered after the first with its own verdict. They are read beside the mean number of readings offered, since offering more makes the best offered easier.

"Ranked first" means first in the engine's order: at the time, the first of the readings offered as the comparisons order them; at the end, the first state held, whose order expresses no preference ([design](design/listener-state.md#what-the-model-leaves-unranked)).

<a id="order-figures"></a>**The order of the readings offered.** Two figures judge how soon a good reading comes in the list offered at each moment, in the order offered at the judging point, 8 quarter notes after the moment. Moments whose notes state no chord ([below](#thin-textures)) are left out, as in figure 1 of the checks.
- **Acceptable among the first k:** the share of the music where a reading among the first k offered is acceptable, for k = 1, 2 and 3, for the whole reading, the key alone and the chord alone. Where fewer than k readings are offered, the whole list counts, so a list shorter than k is not penalized for its length. With k as large as the longest list, it is figure 1.
- **Poor before the first acceptable:** per moment at which an acceptable reading is offered, the number of poor readings listed before the first acceptable one.

Several labels offered as the options of one reading not yet settled, such as a chord whose third has not yet sounded, count as one reading, at the place of its first option and with the verdict of its best option. Both figures are read from the lists that each run saves, so they can be computed for any saved run, and `bench --beside FILE` prints another run's figures beside this run's for reference. Runs saved before the options of a reading were recorded count each label offered as a reading.

<a id="offered-in-context"></a>**A reading offered, judged as a reading of the piece.** Some verdict rules depend on a label's neighbours: a brief chord left inside the chord around it, a cadential six-four and its dominant, a chord written relative to the key it is applied to, a change of key placed at another chord, and a chord whose seventh or bass sounds within the run of frames it holds. Each reading offered is judged within the reading of the piece of each hypothesis that holds it at the judging point: the labels that hypothesis gives the bars before, the run of frames over which it holds the label, and the labels after, up to the judging point. The best verdict counts, so the order of the hypotheses decides nothing. A label that no hypothesis gives, such as an answer to an open question, stands over the chord the moment lies in, in the reading of each hypothesis whose label it answers or replaces. A label is never judged beside labels that other readings give. A key or chord offered by layer is judged as each reading that stands for it (`crates/harmo-bench/src/offered/contexts.rs`).

<a id="thin-textures"></a>**Where the notes state no chord.** At some moments only a single line, octaves or two voices sound, and the notes within a quarter note on either side hold no complete chord: no three pitch classes of one triad, and not the root, third and seventh of a dominant seventh. There the harmony is implied, and the notes leave several readings open (Kostka, Payne and Almén 2023, pp. 131, 153, 213; Temperley 2001, pp. 159–160). These moments, 6.6% of `tune`, are judged by the same verdicts but apart from the rest (`crates/harmo/src/score/thin_texture.rs`).

<a id="key-alone"></a>**A key judged alone** is judged more strictly, since it counts whatever the chord. This holds for the key alone and the keys offered by layer.
- **The other mode** counts as against a tendency only as the parallel minor of the expert's major key, and only where the expert's chord borrows from it: where it holds the minor third or minor sixth above the tonic, as iv, ii°, ♭VI and vii°7 do (Kostka, Payne and Almén 2023, pp. 357, 362, 381). Otherwise it is unexplained.
- **A tonicization heard where a cadence confirms the expert's key** is unexplained. A key that hears the expert's key only as tonicized counts as a tonicization only where the expert's labels within 8 quarter notes hold no authentic cadence (root-position V to root-position I) in the expert's key, since a tonicized region "does not receive cadential confirmation" (Caplin 2024, pp. 588, 591; Burstein and Straus 2016, p. 374).
- **A change of key placed at another chord, and a tonicization,** count only from the labels up to the moment for a key offered with no reading of the moment's chord in it. A key offered with such a reading counts from the labels on either side, as a whole reading does.

<a id="judged-samples"></a>**The judged samples.** Samples of places are judged blind to check that the verdicts mean what they say. The judges are AI models, asked to judge as an experienced musician and theory teacher would. Each is shown the score, the expert's label, the label to judge and the notes on each beat, but not the automatic verdict, and calls each place the same, another hearing, less usual, wrong, or a questionable expert label. Each place is judged by two judges who cannot see each other's verdicts. The places, instructions and verdicts are in `tools/practical/`.

The samples so far found that places verdicted written differently and defensible hold up (judged not wrong at 81% and 92–97%), and that unexplained does not mean wrong (11% to 14% judged wrong). Weighting each group's judged rate by its share of `tune` gives the estimated share wrong of the reading ranked first that RESULTS.md reports (`tools/practical/estimate.py`).

**Limits.** The judges are language models of the same family as the agent that develops the engine, so they may share its blind spots. Their verdicts measure how tenable a label looks, and never decide whether a change is kept. The samples are small: with 16 places in a group, 0 of 16 judged wrong still allows a rate of 19%. The files are plain, so a musician's verdicts can replace theirs.

**Each round.** `harmo practical-sample --set tune --at tools/practical/sample.json` gives today's label and verdict at the 96 places of the main sample. Places whose label has changed, and is not now an expert's own, are judged again, and `tools/practical/score.py` and `estimate.py` give the new rates. A large shift is a reason to look again at the rules of the verdicts, never a reason to keep or reject a change. When the engine has changed much, a new sample should be drawn with a new seed and judged whole.

<a id="samples-of-a-change"></a>**Samples of a change.** A change to what the search holds is judged on the places where it fires: where its condition admits, rules out or keeps a reading that the engine without it treats otherwise. The readings offered there with the change and not without it, and the reverse, are drawn from those places alone, with a fixed seed. Drawing from every frame whose readings differ would judge mostly knock-on effects, since a change to what is held alters which states follow; those effects show in the figures. Where a change has no place of its own, such as a change to how readings are counted, the sample is drawn from the readings whose verdict or count it changes.

## Keeping a change

Before trying a change, write down what it is meant to improve and roughly how much of the music is involved. Then run `harmo bench --set tune --set agreement-tune --compare FILE`, where FILE is a run of the engine without the change.

The checks judge which readings are offered at each moment, not the order in which they are listed; only a change that leaves what is offered the same is judged by its order ([below](#reordering)). Where a verdict rule depends on a reading's neighbours, it uses the reading of the piece the reading is offered from ([above](#offered-in-context)). `crates/harmo-bench/tests/offer_order.rs` benches pieces with the readings offered, and the states they are offered from, in other orders, and finds every figure and verdict unchanged, apart from the order figures, which judge the order itself.

**Targets.**
- The experts' shared reading offered almost everywhere they agree (figure 4).
- Fewer places with nothing acceptable offered (figure 1).
- Both experts' views offered more often where they disagree (figure 3).

Poor readings (figure 2) are a limit, not a target.

**What a change should improve.** At least one of these, for the whole reading, the key alone or the chord alone:
1. **A good reading is offered:** the share of the music where at least one reading offered is acceptable, leaving out the moments whose notes state no chord ([above](#thin-textures)).
2. **Fewer poor readings:** the poor readings offered, per moment.
3. **Both experts' views are offered** where two experts disagree.
4. **The experts' shared reading is offered** where two experts agree ([below](#experts-agree)).

The keys and chords offered one layer at a time are judged too, each as each reading held or offered that holds it, the best verdict counting. Their poor ones per moment must not rise, unless that layer's offers are earned, by the rule below.

**What it must not harm.**
- **A good reading where the notes state no chord:** figure 1 over the moments it leaves out.
- Nothing in the list above may get worse either.

**How every figure is judged.**
- **Against chance.** A figure has improved or worsened only when its 95% interval, from resampling the pieces 1000 times paired by piece, lies wholly on one side of zero. Whether a change is right where it acts is judged on a [blind sample of those places](#samples-of-a-change).
- **Per moment, not as a share,** wherever the number of readings offered can change, since a longer list lowers every share in it.
- **Poor readings are allowed where enough good ones come with them.** A rise in poor readings per moment does not count against a change when, per moment, the acceptable readings it adds outweigh the poor ones it adds, each poor one counted at the weight measured for its layer: 0.9 for whole readings, 0.2 for the key alone and 0.8 for the chord alone (the interval of acceptable added less the weight times poor added is not wholly below zero). The keys and chords offered by layer take the weights of the key alone and the chord alone. <a id="poor-weight"></a>Each weight comes from a blind sample of what is offered after the first on `tune`, 20 places from each verdict, two judges each (`tools/practical/earned/`): a reading judged plausible counts +1, wrong −1, and less usual or doubtful 0, each verdict weighted by its share of what is offered after the first. The weight is the number of acceptable readings that make up for one poor one, taken at the upper end of its 95% interval and rounded up to a tenth, never below zero.
- **The same for every collection.** Each collection, such as the Bach chorales or the Mozart sonatas, is judged by the same rules as the whole set, with its own interval. A collection of fewer than ten pieces is judged only as part of its set, since so few pieces give too few distinct resamples to bound chance; `bench --detail` lists it for information.
- **Judged two bars after each moment,** when the readings offered have settled.

**Two checks that are not figures.**
- **Cause:** the gain comes mostly from the kind of place the change was aimed at, as `harmo differences --compare FILE` shows.
- **Explanations:** `harmo explain` and the viewer's inspector explain each label in a teacher's words. Seven fixed moments are listed in `viewer/src/testing/explanationMoments.json`; `npm run moments` (in `viewer/`) shows how their text changes. When a change alters what they say, the new text is read before the change is kept: it must still be true to the notes, and any reason it gives must be sound.

<a id="reordering"></a>**A change that only reorders.** A change that leaves the readings offered at every moment the same as a set, with the same verdicts, leaves every figure above unchanged, and is judged by the [order figures](#order-figures) instead. It is kept when acceptable among the first k, for k = 1 or 2, is better on `tune` for the whole reading, the key alone or the chord alone, and no order figure is worse in any set or collection, each judged against chance as above. `bench --compare` finds whether the readings offered are the same at every moment, and judges the order figures only then. A change that alters what is offered is judged by the checks above, whatever it does to the order; its order figures are reported for information.

**What does not decide.** The reading ranked first, at the time or at the end, is reported but never used to keep or reject a change, and neither is the first key and chord offered by layer, nor how often a poor reading is listed ahead of an acceptable one, which the order figures measure more fully. The order figures decide only a change that reorders alone. Neither is exact agreement with one expert, which appears only in the comparison with published systems.

<a id="experts-agree"></a>**Where the experts agree.** Beside figure 3, `bench` checks the moments where two experts give the same reading: how often a reading offered there, judged two bars after the moment, is right or written differently. A defensible reading does not count, since where the experts agree there is a reading to keep. It is given for the whole reading, the key alone and the chord alone, over the frames two experts both label. On `tune` these include TAVERN's variations, about half of the frames, whose analyses agree closely and carry errors at many cadences; `agreement-tune` leaves TAVERN out. A gain in this figure can keep a change only on `agreement-tune`; on `tune` it is reported and judged as a harm, like any other figure.

**Rules for the rules.** What counts as written differently or defensible is fixed during a round. Changing it is a separate decision, made with a cited source, explained in its commit message, and followed by a fresh judged sample of the places it affects.

<a id="cadences-and-phrase-endings"></a>**Cadences and phrase endings.** A change to the cadence detector (`crates/harmo/src/readers/cadence/`) or the phrase reader (`crates/harmo/src/readers/phrase/`) that leaves the harmonic search untouched leaves every figure above unchanged. It is judged by `bench --cadences --compare FILE` on `tune`. Each reading offered at a moment, judged two bars after it, comes from a hypothesis with its own cadences and phrase endings ([design](design/listener-state.md#phrase-endings)), and what that hypothesis hears at the moment is offered there. A label counts as offered when some reading offered within a quarter note of it hears a cadence of the label's type or, for a phrase ending, ends a phrase. Every figure is given by corpus, with its 95% interval, paired by piece against the run without the change:
- **Accuracy:** the share of labels offered, of the cadence type or the phrase endings the change targets, rises, with its interval excluding zero.
- **Not padded:** the share of what is offered that no label accounts for does not rise, for any type or for phrase endings, in any corpus.
- **No corpus harmed:** in no labelled corpus does the share of labels offered fall, with its whole interval below zero.
- **Mechanism:** most of the gain comes from the kind of error the change targets, as `harmo probe-cadences` lists them.

These checks judge every reading offered, not only the one ranked first, and the order in which they are listed decides nothing. The precision, recall and F1 of the readings ranked first are printed after these figures, for information.

A change that also touches the harmonic search must pass the checks above as well.

# harmo

harmo is a tool for performing harmonic analysis on MusicXML files.

It is entirely *rules-based*--our working assumption is that harmonic analysis is deterministic *up to a certain point*. Those parts of a given harmonic analysis which are up to interpretation will be *explicitly marked* as such. A catalog of rules collected from reputable academic sources serves as our analysis engine's starting point. But rather than providing a single analysis of a given piece of music, we provide *multiple interpretations* acceptable within the bounds of the hard rules.

The core algorithm aims to model how a listener's understanding of musical structure develops and changes as a piece unfolds, with different readings of chords, keys, and so on shifting and competing from moment to moment. For each reading produced, we provide a trace of the rules on which it was based, complete with citations pointing to our sources. The analysis output will be able to be used in tools for music theory education, e.g. to make rich visualizations for chord analysis of arbitrary MusicXML pieces, including detailed traces of how the engine arrived at a given chord reading, details on how it compares with any competing chord readings in the same place, and even a trace of how a particular reading moved up or down in the analysis's ranking of favored readings.

## What it does

Harmonic analysis names the chords of a piece and the role each plays in its key. The usual notation is the Roman numeral: in C major, a G major chord is `V`, the chord on the fifth degree of the scale, called the dominant. The same G major chord is `I`, the tonic or home chord, in G major. A full label also says which chord note is in the bass (the inversion, as in `V6`) and whether the chord's role belongs to another key: `V/V` in C major is a D major chord acting as the dominant of G.

Experts often disagree. A passage can be heard as a brief excursion toward another key or as a real change of key, and a chord can be heard as a chord in its own right or as part of the one around it. For this reason, harmo doesn't give only one reading. It offers the readings that fit the music about equally well and marks the places where it offers more than one. For every reading it shows the rules that support it, with the music theory textbook or study that each rule is taken from.


## Terms

- **Reading:** how one stretch of music is heard: a chord, the key it is heard in, and its role there, such as V⁷ in G. At each moment the engine offers several readings.
- **Interpretation so far:** a sequence of readings covering all the music heard up to a moment, with the changes of key and the cadences that follow from them. The engine holds several at once. After the first mention, we sometimes write only "interpretation".
- **Whole-piece interpretation:** an interpretation so far once the whole piece has been heard. The readings offered once the piece is over are taken from these.
- **Main line:** the reading ranked first at each moment, two bars after it. The printed analysis and the viewer show it as one line, with the other readings offered beside it. It isn't the one correct analysis. It also needn't be a single interpretation of the piece, because the readings ranked first at two moments can come from two interpretations.
- **Verdict:** how a reading compares with the experts' labels, going by what the sources say about the way it differs. It is **right** where it is an expert's label, **written differently** where it differs from one only in notation, **defensible** where the sources allow either label, **against a tendency** where the sources say that it is less usual but not that it is wrong, and **unexplained** otherwise. The first three are **acceptable**. [measures.md](docs/measures.md#practical-verdicts) gives the rules for each.

## How it works

The engine models a listener hearing the piece once, from beginning to end. At each moment it holds several competing **interpretations so far**, each an interpretation of all it has heard up to that moment, and it drops some of them when later notes don't fit them. Each divides the music heard so far into **segments**, one per chord, and gives each segment a **reading**: a chord, the key it is heard in, and its role there. So a reading always covers one stretch of music, and an interpretation so far is a whole sequence of readings.

The engine steps through the score one **slice** at a time. A slice is a stretch of music in which no note starts or stops. At each slice, in every interpretation so far, either the current chord goes on or a new chord begins. The engine uses **rules** to propose the new readings, such as the chords whose notes sound, and **conditions** taken from music theory textbooks to check which readings the notes allow. For example, a chord is ruled out when a note outside it is left in a way that no kind of nonchord tone is, and a new key comes into play only when there is a sign of it in the notes. Like a listener, the engine can't look far ahead: a condition may use the next two quarter notes at most.

What a listener holds at a moment, the chord, the key and what they expect next, is called a **listener state**. Many interpretations so far lead to the same state. The engine holds one for each state and keeps the others beside it, so that it can still offer the readings that each of them has for earlier moments. Where the notes heard don't yet settle something, such as which chord it is when its third has not sounded, the engine holds one less specific reading, which becomes more specific as the music goes on. Where the sources leave a question to the analyst, such as whether a short turn to another key is a modulation, it holds one reading and offers both answers.

For each moment the engine looks at the states held two quarter notes later and takes every reading of the moment in them that fits the notes heard. It gives these readings once it has heard all the music that the rules used in forming those states. They are listed with the likeliest first, by preferences taken from the sources, such as hearing notes as chord tones rather than as decorations and the key that best fits the bars heard so far. Each reading has a cost, which is higher where its chord leaves notes unexplained or its key fits the music badly. A reading whose cost is too far above the lowest is then [left off the list](docs/design/listener-state.md#the-readings-too-costly-to-offer). Of those that stay, the first is marked as [preferred](docs/design/preferred-readings.md), and so is any other that has a good reason of its own, such as that the chord of the strong beat goes on. The rest are possible, which doesn't mean wrong. Because the engine keeps several interpretations so far at once, it can still use later music to choose between readings that seemed equally good at first, just as a listener may hear a chord differently once they know where it led. So the bench also judges the readings offered from the states two bars after the moment. The reading ranked first then, moment by moment, is the **main line** that `harmo analyze` prints, with the other readings beside it.

All musical judgments are written as rules or conditions, not in the rest of the engine, so that `harmo explain` can show each one with its citation. Rules belong to two **layers**, following Temperley's model (2001, pp. 188–189). Those of the **chord layer** are used to find where chords change and what each chord is, without using the key. Those of the **key layer** are used to find which key each chord is heard in and its role there.

[docs/search.md](docs/search.md) describes this search in detail, and [docs/design/listener-state.md](docs/design/listener-state.md) gives the model of the listener, with its sources.

## Quick start

```sh
uv run tools/prepare_corpus.py            # once: fetch the scores and expert analyses into data/ (about 5 minutes)
cargo build --release

./target/release/harmo analyze score.mxl          # readings, with "?" marking spans for which other readings are offered
./target/release/harmo analyze score.mxl --json   # full document: offered readings, cadences, key changes, what the rules found
./target/release/harmo view score.mxl --out page.html   # a page showing the score with its analysis, for a browser
./target/release/harmo bench --set tune --label my-change   # judge the readings offered against expert analyses
./target/release/harmo rules                      # the rule catalog, with parameters and citations
```

## Documentation

**Start here.** These parts, about 3,500 words, are enough to begin improving the engine:
- [AGENTS.md](AGENTS.md): *writing style* and *code comments*, which apply to everything written here, docs and commit messages included.
- [Terms](#terms), above.
- [docs/workflow.md](docs/workflow.md): how the engine is improved.
- [docs/measures.md](docs/measures.md): the opening, *Which pieces are measured*, and *Keeping a change* up to *Cadences and phrase endings*: the checks we use to decide whether to keep a change.
- [docs/commands.md](docs/commands.md#bench): the opening of *bench* and its *Reading the summary*: how to run the bench and read what it prints.

**Reference.** Read the rest when you need it:
- [AGENTS.md](AGENTS.md), *coding guidelines*: before writing or reviewing code.
- [docs/measures.md](docs/measures.md): *Practical verdicts* when a verdict on a reading is in doubt, or before changing what counts as written differently or defensible; *Cadences and phrase endings* when a change affects the cadence detector or the phrase reader.
  - A few expert analyses are corrected where their labels contradict the score; the corrections are listed in `tools/prepare_corpus.py` (`KEY_CORRECTIONS`, `MEASURE_SHIFTS` and `EXCLUDED_SPANS`), each with its reason. The labels that When in Rome's conversion of TAVERN's variations lost or moved are put back from the original files, by the table `tools/tavern_labels.tsv`, which names the file and lines of each ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), as TAVERN and When in Rome are).
- [docs/search.md](docs/search.md): when a change affects the search or what is offered; its *Settings*, with the reason for each value, when you change a setting.
- [docs/engine.md](docs/engine.md): when a change adds or alters a rule, a condition, or what the listener remembers; its *Layout* says where the code is.
- [docs/design/listener-state.md](docs/design/listener-state.md): the model of the listener that the search follows, with its sources and the decisions the sources leave open; before changing what the search holds or offers.
- [docs/commands.md](docs/commands.md): when using a command beyond the bench's summary. *table* for the step that stopped each reading at a place, and *explain* for the engine's reasoning there; *compare-runs* and *differences* for the places that a change affected; *Probes* when a figure changes and the places don't show why; *analyze* and *view* for the analysis document and the page, and before changing `viewer/`; the rest of *bench* for its full report, how the readings offered are chosen, and its options; *Options and settings* for every setting.
- [docs/open-and-determined.md](docs/open-and-determined.md): which questions the sources say the notes settle and which are open to interpretation, with pages; before you write a rule, an offer rule or a verdict that treats a question as open or settled. Its last section lists where the code does so without a source or against one.
- **[RESULTS.md](RESULTS.md)**: how good the analysis is and where it is weak, generated by `harmo results`. Regenerate it rather than editing it by hand; `harmo bench` and `harmo differences` give the detailed figures.

## Not yet checked by people

Some figures rest on judgements made by AI models, not by musicians. RESULTS.md's estimate of how much of the music is wrong comes from a sample of places judged by AI models acting as theory teachers, and so do the checks of whether the alternatives the engine offers are any good ([measures.md](docs/measures.md#judged-samples)). Two such judges usually agree with each other, but nobody has yet compared their verdicts with a musician's. If a musician or theory teacher can judge some of the same places, about 15 to 20 is enough for a first comparison: the places, the instructions the models followed ([tools/practical/judging.txt](tools/practical/judging.txt)) and their verdicts are all in `tools/practical/`.

## Development

- The code is a Cargo workspace of four crates: the engine (`crates/harmo`), the benchmark (`crates/harmo-bench`), the research probes (`crates/harmo-probes`) and the command line (`crates/harmo-cli`); [docs/engine.md](docs/engine.md#layout) describes each.
- `cargo test` runs the tests of every crate, including the end-to-end tests on the scores in `tests/fixtures/`. Each crate's tests are in its `tests/` folder, laid out as its `src/`.
- To check formatting, lints and tests on every commit, run `git config core.hooksPath .githooks`. The hook runs the tests with `python3 tools/run_tests.py`: optimized, and each in its own process, many at once, so that they take minutes rather than most of an hour.
- CI (`.github/workflows/ci.yml`) runs the same checks, plus ruff on `tools/`.
- The page that `harmo view` writes is built from `viewer/` (TypeScript). `npm run check` there runs its lint, type check and unit tests and rebuilds the bundle in `viewer/dist/`, which is committed; see [docs/commands.md](docs/commands.md#view).

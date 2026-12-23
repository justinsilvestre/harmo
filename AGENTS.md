# process

- when writing commit messages, follow git best practices.

when starting a new project, do things right:
  - use automatic linting and formatting, on save (set in VS Code settings) and on commit if possible.
  - set up unit tests, and integration/end-to-end tests for each target platform.
  - use continuous integration, particularly repositories that can be public (and use GitHub Actions for free)
  - consider if the app will need features down the line that have architectural implications (for example, like localization, internationalization, accessibility, cross-platform support, etc.), and if so, design for them now.
  - as soon as you can, set up a solid release process, error reporting, monitoring, analytics, and anything else necessary for a production-ready product.

# subagents

send this AGENTS.md document and any rules files to any subagents who may do coding work.

whenever you come across a relatively straightforward or discrete subtask of implementation or investigation, consider using a subagent. when I ask for you or another agent to act as **"coordinator"**, that means I want you to use subagents in this way, you should handle mostly just systematic/design questions yourself.

# music theory

I'm a beginner at music theory. Don't ask me to settle theory questions: decide them from scholarly literature, including sources we have not collected yet, test the decision, and explain the result in plain words.

# writing style

- favor a refined, economical writing style--but above all, **please talk like an actual person**.
- when speaking to me, or writing markdown, take full advantage of the markdown format, using bold text to highlight especially new information and bullet points in lieu of a paragraph when listing a series of group members, recounting a succession of events, or enumerating a list of properties. be careful to use headers that summarize rather than foreshadow, so that the reader may used them to quickly review text after reading.
- documentation and comments should be clear and easy to understand. use full sentences and steer clear of metaphor and figurative speech.
- follow the guidelines for comments outlined in [comments rules](#code-comments).

# coding guidelines

- classic wisdom
  - keep things small and manageable.
    - default to these baseline rules (adapted from Sandi Metz):
      - modules no longer than 100 lines of code
      - functions/methods no longer than five lines of code
      - no more than four parameters per function (and no working around this limit by using one big object/hash).
    - discard these rules when the indirection from extracting functions/variables actually hurts readability, e.g.:
      - within complex mathematical or algorithmic logic
      - within large but simple declarative branching code, e.g. declarative UIs (React) or declarative data transformation (Redux reducers)
    - also discard these rules when the _verified_ performance cost of function calls/object instantiation is too high
  - keep things readable.
    - descriptive naming
      - for functions, prefer verb phrases telling _what the function does_. For functions returning boolean values, write them in question form, e.g. `isDueToday`, `hasNeighbor`, etc.
      - whenever a noun enters a name, be specific and consistent about singular vs. plural usage, e.g. `dogCollars` if there is only one dog in question vs . `dogsCollars` if there may be more than one.
      - for files, match the name of the primary export, be it a function, constant, type, etc., or else choose a name that tells clearly _what the contents do_ or what _specific purpose_ the contents serve. If the best name for a file seems to be something like _helpers.ts_, that's likely a sign the contents should distributed to different files, i.e. nearer to where they are used. If you are tempted to name the file _type.ts_, the _outermost type_ in nested structures can be a good candidate for determining the filename.
      - avoid single-letter names, except when they help readability (e.g. inside a lambda, where the body is only a few characters long minus the parameter name)
    - comments where descriptive naming does not suffice, e.g.:
      - when the performance hit from variable assignment is undesirable
      - doc comments especially for functions and values at "library-like" interfaces
      - to clarify complex mathematical or algorithmic logic within a function
    - follow a logical order
      - within a file, put the important stuff first.
        - you shouldn't have to scroll down to see the "main" function or class in a file.
        - small bits of "configuration" (e.g. constant declarations) may go at the top of the file before the "main" function.
      - put parameters, declarations, import statements etc. from "generic" to "specific".
    - keep files organized.
      - use a logical folder structure, developed gradually as files are added and sensible groupings become clear.
      - group related files in a module folder, not by a shared prefix in their names: `rules/chord/bass.rs`, not `rules/chord_bass.rs`. don't repeat the folder's name in the names of the files inside it.
      - declare a folder's modules in the file of the same name beside it (`chord.rs` beside `chord/`), not in a `mod.rs` inside it.
  - don't prematurely optimize
    - the most performant code can be hard to read/maintain, so make sure to verify bottlenecks first.
    - don't abstract too early: DRY up code only when the repetition is large or more than twice.
    - in general, get it working first. only after tests are passing should you start splitting things up into smaller functions/modules.
  - keep things organized
    - separation of concerns
    - DRY
    - composition over inheritance
- prefer pure functions to isolate side effects
  - use immutable data whenever possible (except when performance concerns disallow it). the codebase should be mostly *pure functions*, which are easier to test, debug, and scale, with code triggering *side effects* isolated to the edges of the system.
  - by saying that this purity serves _to isolate side effects_, we are giving ourselves permission to use mutability sparingly when it helps readability. don't fight the language--things like `for` loops in JavaScript/TypeScript are fine. even classes can be OK
- test as you code
  - include tests for all important functionality.
  - the priority should be a few full end-to-end/integration/feature tests for the most important paths, but most tests should be small unit tests.
  - tests are code, so follow the same guidelines as you would for other parts of your codebase.
  - specifics:
    - use one expectation per test case.
    - don't use shared state between tests unless this addresses a proven performance bottleneck. prefer repeated calls to setup functions.
    - put tests in the `tests` folder, laid out as the source they test: the tests of `src/cadence/detector.rs` go in `tests/cadence/detector.rs`. don't put a test file beside the file it tests. in Rust, a test that must reach private code may instead sit in a `#[cfg(test)] mod tests` block at the end of the file it tests.

# code comments

Firstly, freely delete any redundant comments you come across. when well thought-out names, type signatures, and structure would make a comment redundant, _let the code speak for itself_.

when to comment:

- comment very sparingly.
  - favor doc comments for declarations.
  - add inline comments only when needed to clarify complex logic or the reasoning behind a particular implementation choice.

writing style:

- keep comments concise, but clear. use complete sentences or at least verb phrases (for comments explaining what a function does).
- avoid metaphor, aphorism, and any other literary flourishes. favor a plain, direct style that is easy to read and understand.
- assume the reader is not a domain expert, and make references to domain-specific concepts explicit.

content of comments:

- in doc comments, always ask, "does _the consumer of this code_ absolutely need to know this?"
- write comments that won't soon go out of date.
  - limit any mentions of implementation details of a function or method being commented on.
  - avoid references to specific code or documentation, except when the reference is _the essential basis for the commented code_.

line breaks:

- in a comment that spans several lines, break lines only at the end of a sentence or clause. never break in the middle of a phrase to fill a column width; a shorter line is preferable.


---

# project initial prompt

    Let's build a tool for performing harmonic analysis on MusicXML files. It will be entirely *rules-based*--our working assumption is that harmonic analysis is deterministic *up to a certain point*. Those parts of a given harmonic analysis which are up to interpretation will be *explicitly marked* as such. A catalog of rules collected from reputable academic sources will serve as our analysis engine's starting point. But rather than providing a single analytical reading of a given piece of music, we will provide *multiple interpretations* acceptable within the bounds of the hard rules. The core algorithm will model how a listener's understanding of musical structure develops and changes as a piece unfolds, with different readings of chords, keys, and so on shifting and competing from moment to moment. For each reading produced, we will provide a trace of the rules on which it was based, complete with citations pointing to our sources. The analysis output will be able to be used in tools for music theory education, e.g. to make rich visualizations for chord analysis of arbitrary MusicXML pieces, including detailed traces of how the engine arrived at a given chord reading, details on how it compares with any competing chord readings in the same place, and even a trace of how a particular reading moved up or down in the analysis's ranking of favored readings.

    We will work by iteratively testing our engine on a number of freely available pieces. For a point of comparison, we will test/benchmark using the same pieces as AugmentedNet where possible, and we should include the same kind of data in our analysis (key, degree, quality, inversion, root, Roman numeral). In addition, we will use targets derived from the When in Rome corpus for *expert agreement*. (For instance, where two experts agree, a third will probably agree at a rate equal to the square root of their pairwise agreement, so ideally our analysis should offer the same reading at those places as top-ranked at the same rate; where two experts disagree, our analysis should ideally offer each expert's reading.)  As we add/edit rules and run our tests, we will inspect not only our benchmarks, but also the details of our analysis output. After improving benchmarks to a certain extent, a round of classifying the various failures of the algorithm as it currently stands will provide guidance for further rules to incorporate.

    The final result should consist of a tiny engine core that iterates over musical events, and a neatly organized set of rules which the engine hooks into. Use a clean, modular architecture, separating code concerning the different layers when possible (e.g. key, chord, phrase...). The result should be easily portable to TypeScript (to leave open the option for an eventual web port without wasm). Favor a declarative, functional style where it is practical to do so.

    Let's start by building the engine core and our testing/benchmarking setup. It's important that this testing/benchmarking be reasonably performant so we can iterate quickly; I suspect the bulk of our work will be testing various rules in various combinations with different weights, so we need to be able to execute many runs quickly in order to get results for evaluating which rules/weights to accept in a reasonable amount of time.
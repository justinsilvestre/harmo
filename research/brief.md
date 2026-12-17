# Research requests for harmo

harmo is a rules-based engine for harmonic analysis of tonal music. It models how a listener's understanding develops as a piece unfolds, and cites a published source for each rule. Its sources are in `references/` (PDFs, kept out of git). Your job is to find and fetch further sources that the design needs.

## Where to put things
- Put each source you fetch, as a PDF or the publisher's text, in `research/inbox/`. That folder is kept out of git. Name each file "Author Year - Title".
- Add an entry for each one to `research/sources.md`: the full citation, where you got it, whether it is the complete text, and which of the requests below it answers, with the pages that matter. Quote the key passages exactly, with page numbers.
- If you can't get a source, list it in `research/sources.md` with the reason, for example a paywall.

## Requests
1. The outside works cited in the texture design. Our engineers are quoting them from copies whose completeness we haven't checked:
   - Davis, S. (2011), on implied polyphony;
   - McAdams et al. (2022), on auditory streaming and grouping in music;
   - Couturier et al. (2022), on annotating textures in piano music;
   - Finkensiep and Rohrmeier (2021), on modelling nonchord tones and figuration.
2. Implied polyphony, compound melody and arpeggiated textures: when a single line is heard as two or more voices, and when notes spread over time are heard as one chord. Aldwell and Schachter's harmony text and Huron's work on voice leading and perception are likely places.
3. Pedal points: when a held or repeated bass is a pedal under changing chords, and when it is the root of a new chord.
4. Key confirmation and modulation in continuous music: how a new key is established without a strong cadence, and how long a key is held without one.
5. Modulating sequences: how listeners hear the keys in a sequence, and when the sequence's local keys count as keys.
6. Lerdahl and Jackendoff's *A Generative Theory of Tonal Music*, on grouping and prolongation, and Lerdahl's *Tonal Pitch Space*, on key regions, for the sections that bear on requests 2–5.

Prefer textbooks and peer-reviewed work. Get the original text, not a summary. Where a request has many candidates, choose the most cited ones, and note the others in `research/sources.md`.

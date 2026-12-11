# Missed chords where the experts agree

This note records a study of the moments where two experts give the same reading and no reading the engine offers two bars later is acceptable. It covers what those moments are and two changes tried against them, neither kept. All runs were benched against `runs/1796953152-merged.json` on `tune` and `agreement-tune`.

## What the misses are

On `agreement-tune`, nothing acceptable is offered for 4.2% of the music. About two thirds of that is a wrong root in the right key: a third away, a fifth away or a step away.

**The longest examples overstate one pattern.** The longest spans of a root a third away were mostly ii⁶ or ii⁶₅ heard as IV, which suggested a rule for the added sixth. A draw of 24 spans per kind, each with a chance in proportion to its length (`harmo differences --places 24`), shows instead:

- **A root a third away:** ii⁶ or ii⁶₅ against IV in 3 of 24. The rest are spread out: an applied vii° against vi or iv (4), ♭II⁶ against iv (2), I⁶ against vi⁶₄ (2), iii⁶ against V or I⁶₄ (2), and single cases.
- **A root a fifth away:** the expert's I heard as V or V⁴₂ in about 7 of 24, and ii heard as V⁶₅ in 3.
- **A root a step away:** augmented sixths heard as iv or VI (4), and V⁷ heard as IV (2).

**The expert's I heard as V falls into two groups.** `harmo explain` at seven of those places shows:

- **Thin textures, where the notes barely decide.** A single repeated note (K. 279/iii m. 57), a scale over a bass without the third (K. 331/ii m. 16), or a figure in which neither chord's root sounds (K. 457/i m. 72). The expert hears the tonic go on from its context.
- **A brief tonic inside a longer dominant.** A tonic one beat long in broken figuration (K. 332/iii mm. 68 and 204, the same passage twice) or a passing I⁶ (K. 280/i m. 129), which the engine hears as part of the dominant around it.

At each of those places the expert's reading falls 2.6 to 40 points below the first reading. Most of that gap comes from `chord.ornamental_dissonance`, which favours the engine's reading by 3.5 to 28 points, against at most a few points from any other rule.

## Changes tried

**`chord.added_sixth_rival` at weight 1.** The rule keeps a triad and the seventh chord a third below it, such as IV and ii⁶₅, as rival chords. Round 33 rejected it, and it is rejected again: the experts' shared reading changes by −0.01 [−0.04, +0.02] on `agreement-tune`, and no other check moves beyond its tolerance. Keeping ii⁶₅ alive does not bring it within the offer margin.

**`chord.ornamental_dissonance` made weaker or stronger.** If that rule outweighed the rest of the model in busy textures, lowering it or limiting the cost of one slice should offer the experts' reading more often. Both were tried: the weight at 1.5, 1.875, 2.25 and 3.0 against 2.625, and a limit on the mean cost per note of a slice's nonchord tones at 0.5, 0.75 and 1.0, with no limit otherwise.

| Change | Experts' shared reading, `agreement-tune` | Acceptable reading offered, `agreement-tune` | Unexplained alternatives per moment, `agreement-tune` |
|---|---|---|---|
| weight 1.5 | −0.68 [−1.06, −0.31] | −0.62 [−0.88, −0.39] | +0.0474 [+0.0381, +0.0565] |
| weight 1.875 | −0.53 [−0.81, −0.28] | −0.44 [−0.64, −0.25] | +0.0284 [+0.0218, +0.0346] |
| weight 2.25 | −0.24 [−0.45, −0.03] | −0.24 [−0.40, −0.10] | +0.0086 [+0.0047, +0.0123] |
| weight 3.0 | −0.14 [−0.30, +0.02] | +0.10 [−0.05, +0.27] | −0.0096 [−0.0135, −0.0060] |
| limit 0.5 | −0.26 [−0.46, −0.06] | −0.13 [−0.28, +0.03] | +0.0272 [+0.0183, +0.0365] |
| limit 0.75 | −0.20 [−0.34, −0.06] | −0.13 [−0.23, −0.03] | +0.0051 [+0.0012, +0.0090] |
| limit 1.0 | −0.13 [−0.25, −0.03] | −0.05 [−0.12, 0.00] | +0.0013 [−0.0005, +0.0032] |

All were rejected. A weaker rule makes every figure worse, in proportion to the change, in every collection. A stronger rule offers fewer unexplained alternatives but offers both experts' chords less often where they differ (−0.49 [−0.77, −0.19] on `tune`). The weight of 2.625 stays, and the limit was not added.

## What this means

The large gaps at these places are not an overweighted rule. The notes there do sound many tones outside the expert's chord, and the rule weighs them as it should elsewhere. Hearing the expert's chord here takes knowledge the rule does not have: that the tonic is being prolonged, where the phrase stands, and how fast the harmony has been changing. A change aimed at these places would need a rule about that context, not a different weight for the notes.

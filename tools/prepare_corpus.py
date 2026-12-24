# /// script
# requires-python = ">=3.12"
# dependencies = ["music21==10.5.2"]
# ///
"""Downloads the benchmark corpora and converts their RomanText analyses to JSON ground truth.

This script is the only part of the project that uses Python. It runs once, offline, and writes:
- data/sources/: pinned clones of When in Rome, the Chorale Corpus and AugmentedNet (for its splits),
  plus the AugmentedNet submodules that hold the HaydnSun, TAVERN and BPS scores.
- data/scores/: scores converted to MusicXML, with the octave errors of prepare_corpus_scores.py corrected.
- data/groundtruth/<piece>/<analyst>.json: one harmony list per analysis file.
- data/manifest.json: every piece with its score, its analyses and the benchmark sets it belongs to,
  and the analysis files that carry cadence labels or phrase endings (see prepare_corpus_cadences.py).

Usage: uv run tools/prepare_corpus.py [--jobs N] [--data DIR] [--manifest PATH] [--no-corrections]

--data writes into another data directory, such as a copy of data/ whose sources are already downloaded.
--no-corrections writes the analyses as published, without KEY_CORRECTIONS, MEASURE_SHIFTS, EXCLUDED_SPANS
or CADENCE_CORRECTIONS, for comparison with figures scored on the published labels. Use it only with --data.
"""

import argparse
import json
import multiprocessing
import os
import re
import subprocess
import unicodedata
from pathlib import Path

import prepare_corpus_anet
import prepare_corpus_cadences
from prepare_corpus_anet import discover_anet_pieces, load_anet_module
from prepare_corpus_cadences import (
    attach_dcml_cadences,
    dcml_table,
    fetch_dcml_sources,
    has_labels,
    mark_phrase_ends,
    move_cadence_labels,
    phrase_end_rule,
    phrase_marks,
)
from prepare_corpus_scores import corrected_score

SOURCES = {
    "When-in-Rome": (
        "https://github.com/MarkGotham/When-in-Rome.git",
        "1c61fe41b8c2910296d7d2bcbf6476c7c1f2fe35",
    ),
    "AugmentedNet": (
        "https://github.com/napulen/AugmentedNet.git",
        "46d3475651346fd9053db29bc2bfb7943a869b74",
    ),
    "Chorale-Corpus": ("https://github.com/MarkGotham/Chorale-Corpus.git", None),
}
# Machine-generated analyses are not ground truth.
EXCLUDED_ANALYSES = {"analysis_automatic.rntxt"}
# Spans of ground truth that are known to be wrong or missing, by piece and analyst: the first and last excluded
# measures (None for the end of the piece) and why, or a list of such spans. A measure given as text with a suffix,
# such as "116b", excludes only the bars of that ending. The bench skips their frames.
EXCLUDED_SPANS = {
    ("quartets-beethoven-ludwig-van-op059-no3-1", "main"): (
        175,
        None,
        "The DCML source keeps the local key in C minor through the C-major recapitulation and coda.",
    ),
    ("quartets-beethoven-ludwig-van-op059-no3-4", "main"): (
        326,
        None,
        "The local key stays C minor over the closing C-major cadences (I, ii, IV in the score).",
    ),
    ("quartets-beethoven-ludwig-van-op132-1", "main"): (
        231,
        None,
        "The local key stays A major for the A-minor close, so VI is read as F# major over F major.",
    ),
    ("quartets-beethoven-ludwig-van-op135-4", "main"): (
        13,
        44,
        "The local key stays F minor through the F-major Allegro.",
    ),
    ("textbooks-reger-max-modulation-41", "main"): (
        1,
        None,
        "The score is a placeholder with one empty bar, so no label can be checked or offered.",
    ),
    # The second ending (mm. 114b-121b) labels only V65, I6 and viio6, leaving out the chords the first ending
    # labels on the upbeat of m116 and in mm. 120-121, which also sound here. Without them the held labels name
    # chords that do not sound: V65 over the ii6 of m116b and the downbeat of m117b, whose I6 enters on the
    # upbeat, and viio6 over the viio6/IV and ii6 of mm. 120b-121b.
    ("quartets-beethoven-ludwig-van-op018-no3-4", "main"): [
        ("116b", "117b", "The second ending leaves out the ii6 that sounds from the upbeat of m116b."),
        ("120b", "121b", "The second ending leaves out the chords of mm. 120b-121b."),
    ],
}
# Analyses whose measure numbers disagree with their score from some measure on, by piece and analyst:
# the first measure to move and how many bars to add, applied in order.
MEASURE_SHIFTS = {
    # The analysis folds the repeat that the score writes out.
    ("early-choral-bach-johann-sebastian-chorales-253", "main"): [(6, 2)],
    ("early-choral-bach-johann-sebastian-chorales-272", "main"): [(7, 2)],
    ("early-choral-bach-johann-sebastian-chorales-333", "main"): [(7, 1)],
    # The analysis marks m208a-m209a but no second ending, and its numbering skips the score's
    # four-bar first ending (mm. 211-214).
    ("quartets-beethoven-ludwig-van-op059-no2-1", "main"): [(210, 4)],
    # The main analysis has m174a and m174b; this one writes the repeat as "m175-194 = m1-20" without them.
    ("piano-sonatas-mozart-wolfgang-amadeus-k310-3", "DT"): [(175, 1)],
    # The score numbers its first full bar 0; the analysis calls it m1.
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-10-hor-ich-das-liedchen-klingen", "main"): [
        (1, -1)
    ],
    # The analysis leaves out the first ending (score mm. 52-55) and a bar that its DCML source omits, so from
    # m50 on its labels sit five bars early: the E-major Maggiore is labeled from score m54, but starts after m58.
    # Chord-tone fit over mm. 50-133: 0.46 as placed, 0.83 five bars later.
    ("quartets-beethoven-ludwig-van-op059-no2-3", "main"): [(50, 5)],
}
# Cadence labels that DCML's tables place on the wrong harmony, by piece and analyst: the label's position
# (measure, offset in quarter notes), its type, and the position of the arrival it belongs on, or None to remove it.
# In K. 310/ii and K. 570/iii these labels sit on a chord of the cadential progression, mostly one bar before
# the arrival, where the same annotators mark the phrase ending ("}"). A half cadence goes on the dominant after
# its cadential six-four, as the annotators place it elsewhere in these movements (K. 310/ii mm. 4 and 14).
# Each arrival follows Caplin (2024): an authentic cadence arrives on its root-position tonic (pp. 13, 56, 60), a half
# cadence on the root-position dominant, which a cadential six-four may embellish (pp. 23, 56), a deceptive cadence on
# the harmony that replaces the tonic (p. 23), and an evaded cadence on the harmony, most often I6, that stands in
# place of the tonic (pp. 169-170).
# Left as published, because each sits on a chord that can carry its type: K. 310/ii m52 HC, m76 and m79 EC, and
# K. 570/iii m42 PAC; Op. 2 No. 2/i mm. 75 and 294 HC on viio65, where the annotators end the phrase on a dominant
# arrival; and cadences in a tonicized key, such as a PAC on I/V.
CADENCE_CORRECTIONS = {
    ("piano-sonatas-mozart-wolfgang-amadeus-k310-2", "main"): [
        ((34, 0.0), "EC", (35, 0.0), "V7 resolves to I6 at m35; the label is on the cadential six-four."),
        ((36, 0.0), "PAC", (37, 0.0), "ii6-V(64)-V7 arrives on i at m37; the label is on ii6."),
        ((42, 0.0), "HC", (43, 0.0), "The German sixth resolves to V at m43; the label is on the sixth."),
        ((50, 0.5), "HC", (51, 0.5), "V arrives at m51 after its six-four; the label is on I."),
        ((56, 1.0), "HC", (57, 1.0), "V arrives at m57 after its six-four; the label is on ii7."),
        ((60, 0.0), "PAC", (61, 0.0), "I6-IV-V(64)-V arrives on I at m61; the label is on I6."),
        ((66, 0.0), "HC", (67, 1.0), "V arrives at m67 after its six-four; the label is on ii6."),
        ((83, 0.0), "PAC", (84, 0.0), "viio7/V-V7 arrives on I at m84; the label is on viio7/V."),
    ],
    ("piano-sonatas-mozart-wolfgang-amadeus-k570-3", "main"): [
        ((47, 2.0), "PAC", (48, 2.0), "V(4-3) arrives on I at beat 3 of m48; the label is on II."),
        ((51, 0.0), "HC", (52, 0.0), "The bass descends to V at m52; the label is on the I it leaves."),
        ((55, 2.0), "PAC", (56, 2.0), "V(4-3) arrives on I at beat 3 of m56; the label is on II."),
        ((65, 2.0), "HC", (66, 3.0), "V arrives at m66 after its six-four; the label is on V6."),
        ((69, 2.0), "PAC", (70, 2.0), "V(64)-V7 arrives on I at beat 3 of m70; the label is on ii6."),
        ((77, 3.0), "DC", (78, 3.0), "V moves to vi at beat 4 of m78; the label is on I64, a bar before."),
        ((84, 0.0), "PAC", (85, 0.0), "V7 arrives on I at m85; the label is on V7."),
    ],
    # The PAC of the first ending (m113, volta 1) has no bar in this analysis, which merges the ending into m113,
    # nor in the BPS score, which leaves the first ending out; it fell on m113's I6. The second ending keeps its PAC.
    ("piano-sonatas-beethoven-ludwig-van-op002-no2-1", "DCML"): [
        ((113, 0.0), "PAC", None, "The first ending, which the score does not have."),
    ],
}
# Corrections to the RomanText of analyses, by piece and analyst: each replaces text that occurs once.
KEY_CORRECTIONS = {
    # The Humdrum source moves to G, but the figures and the music stay in C (m137 is E-G-B, "iii").
    ("quartets-haydn-franz-joseph-op20-no2-4", "main"): [("m137 G: iii", "m137 C: iii")],
    # Titled "C Major to A- minor"; the chords are those of A-flat minor a fifth above the labels.
    ("textbooks-reger-max-modulation-38", "main"): [("db: IV6", "ab: IV6")],
    # Titled "C# Major to G- minor"; the target key is written as G-flat major yet ends on i.
    ("textbooks-reger-max-modulation-45b", "main"): [("Gb: V7", "gb: V7")],
    # The figures are those of G minor (V43/V is A-C#-E-G over E), and the repeat at m283 is labeled "g: i".
    ("quartets-beethoven-ludwig-van-op074-3", "main"): [("m114 c: i", "m114 g: i")],
    # "m32-34 = m16-18" copies E-major labels; the score repeats mm. 16-18 a major third higher, in G-sharp.
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-16-die-alten-bosen-lieder", "main"): [
        ("m32-34 = m16-18", "m32 G#: I\nm34 V")
    ],
    # The conversion folds the second ending (score m67) into "m66a I I", so later labels sit a bar early.
    # Test piece: the second correction (round 18) relabels m69, whose cello plays D3 under the held F-A-C: vi7, as in
    # m3, not ii7; no G or B-flat sounds.
    ("quartets-beethoven-ludwig-van-op135-2", "main"): [
        ("m66a I I b2 V2/IV", "m66a I b2 V2/IV\nm66b I"),
        ("m69 ii7 b3 I", "m69 vi7 b3 I"),
    ],
    # In the analyses below, the figures fit another key than the one named. In parentheses: the chord-tone fit
    # of the measures concerned as labeled and as corrected, from `harmo labelfit`.
    # mm. 126-129 sound F#-A#-C#-E then D-F#-B: V43 and i6 of B minor, not of B-flat (0.00 -> 1.00).
    # m200 b3 sounds E3-G3-B3 under E4-G4-B4 with G natural (the left hand has E3 lowest): iii, not III6
    # (round 18 inversion check of the piano sonatas).
    ("piano-sonatas-beethoven-ludwig-van-op053-1", "main"): [
        ("m126 Bb: V43", "m126 b: V43"),
        ("m200 C: vi b3 III6 b4 IV", "m200 C: vi b3 iii b4 IV"),
    ],
    # mm. 116-121 alternate B-D#-F#-A and E-G-B, V7 and i64 of E minor; read in A they would be E7 and A minor
    # (0.46 -> 0.99). m121's viio/V/ii (B#-D#-F#) leads to the F-sharp minor of m122.
    ("quartets-haydn-franz-joseph-op20-no4-1", "main"): [("m116 V7", "m116 e: V7")],
    # viio, viiø2 and V7 over the closing C pedal are F#-A-C, E-F#-A-C and D-F#-A-C: G major, not D (0.20 -> 0.93).
    ("quartets-beethoven-ludwig-van-op018-no2-3", "main"): [("m84 D: viio", "m84 G: viio")],
    # Ger6, Cad64, V7 and I in mm. 350-354 are B-flat-D-F-G#, A-D-F#, A-C#-E-G and D-F#-A, so they lead to D
    # (0.27 -> 0.95); G returns at m355, whose viio7/vi is D#-F#-A-C.
    # mm. 299-321 bring back G major (I is G-B-D, IV C-E-G, vi7 E-G-B-D) after the G-minor passage, but the
    # labels stay in G minor; m332's Cad64 is D-G-B too. See the mode check of `harmo labelfit`.
    ("quartets-beethoven-ludwig-van-op018-no2-4", "main"): [
        ("m299 I6", "m299 G: I6"),
        ("m350 G: Ger6", "m350 D: Ger6"),
        ("m355 #viio7/vi", "m355 G: #viio7/vi"),
    ],
    # The Allegretto quasi Allegro at m45 is in B-flat major (I is B-flat-D-F, IV E-flat-G-B-flat), while the
    # labels keep the B-flat minor of La Malinconia until F major at m62.
    ("quartets-beethoven-ludwig-van-op018-no6-4", "main"): [("m45 I b1.33 I64", "m45 Bb: I b1.33 I64")],
    # Round 24, the lowest-fitting analysis of tune-abc_dcml. In both endings of mm. 116-121 each chord of the
    # descending sixths enters on the upbeat (b2.33) and is held over the next downbeat: G3-B3-E4 sounds on the
    # downbeats of m117 and F#3-A3-D4 on that of m118, so I6 and viio6 belong on the upbeats, as the analysis
    # places ii6 in m116 (mm. 117-118 0.17 and 0.25 -> 0.67). The second ending leaves out m116's ii6 and the
    # labels of mm. 120-121; those bars are excluded (EXCLUDED_SPANS) rather than labelled from the first ending.
    # m149 b2 and m150 sound C-E-G over E, VI6 of E minor, not bIII6 (G-flat-B-flat-D-flat; 0.00 -> 0.88).
    ("quartets-beethoven-ludwig-van-op018-no3-4", "main"): [
        ("m117a I6", "m117a b2.33 I6"),
        ("m118a viio6", "m118a b2.33 viio6"),
        ("m117b I6", "m117b b2.33 I6"),
        ("m118b viio6", "m118b b2.33 viio6"),
        ("m149 i b2 bIII6", "m149 i b2 VI6"),
    ],
    # The pivot at m10 writes "d:" for D major: the chorale is in D, and mm. 11-16 use I, IV and vi of D
    # (D-F#-A, G-B-D, B-D-F#).
    ("early-choral-bach-johann-sebastian-chorales-135", "main"): [("b4 IV6 d: V6", "b4 IV6 D: V6")],
    # The A-major episode over the A pedal, mm. 143-154 (I is A-C#-E, IV D-F#-A), stays labeled in A minor;
    # the main analysis moves to A major there.
    ("piano-sonatas-mozart-wolfgang-amadeus-k310-3", "DT"): [("m143 I", "m143 A: I")],
    # "m41-60 = m1-20" repeats the opening without its key, which the pickup m0 states, so the F-major repeat
    # (I is F-A-C) is read in the F minor of m35-40; the main analysis moves to F major at m40.
    ("piano-sonatas-mozart-wolfgang-amadeus-k330-2", "DT"): [
        ("m41-60 = m1-20", "m41 F: I b3 V7\nm42-60 = m2-20")
    ],
    # The passages that follow V2/iii are in G-sharp minor (i64 is D#-G#-B, V is D#-F##-A#), not E minor
    # (mm. 34-35 0.32 -> 0.89, mm. 41-43 0.44 -> 0.90).
    ("quartets-beethoven-ludwig-van-op131-1", "main"): [
        ("m34 e: i64", "m34 g#: i64"),
        ("m41 e: V", "m41 g#: V"),
        # m90 beat 2 sounds D#-F##-A#-C# over the cello's F##3, V65/V; "Ger6" reads A-C#-E-F##.
        ("m90 iv6 b1.5 Ger6", "m90 iv6 b1.5 V65/V"),
    ],
    # The analysis counts four dotted-quarter beats to the bar, in 12/8 and then 9/8, while the score writes
    # the chorale in 4/4 and 3/4 with the same bars, so 15 of its 43 labels fell past the end of their bar.
    # Reading its beats as quarter notes raises the chord-tone fit from 0.53 to 0.90.
    ("early-choral-bach-johann-sebastian-chorales-344", "main"): [
        ("Time Signature: 12/8", "Time Signature: 4/4"),
        ("Time Signature: 9/8", "Time Signature: 3/4"),
    ],
    # The analysis notes an "unusual quarter-note-based rhythm": it counts the score's eighth notes as its beats,
    # so each of its bars is half a bar of the score, and its 36 bars run past the score's 17. Matched against
    # the notes chord by chord, its m(n) begins at score beat 2n - 1 for n up to 16 (I at m16 ends the repeated
    # Stollen in score m8), and the pickup it writes at m17 b3 is score m8 b4, so from m17 on its m(n) begins at
    # score beat 2n - 3. Its labels are rewritten in the score's bars, with the same figures and keys.
    # The labelfit candidate, mm. 8-17 seven bars earlier, only shadows this. Chord-tone fit 0.53 -> 0.93.
    ("early-choral-bach-johann-sebastian-chorales-179", "main"): [
        (
            (
                "m1 Eb: I \n"
                "m2 b2 I6 b3 V b4 V2\n"
                "m3 I6 b3 V6 Bb: I6 \n"
                "m4 ii6/5 b2 ii7 b3 V\n"
                "m5 I || \n"
                "m6 b3 Eb: V b4 V2\n"
                "m7 I6 \n"
                "m8 I\n"
                "m9 V6 Bb: I6 b3 V6/5 \n"
                "m10 I b3 V\n"
                "m11 I ||\n"
                "m12 b3 Eb: I b4 V2/IV\n"
                "m13 IV6 b3 I b4 V7/IV \n"
                "m14 IV b3 vi\n"
                "m15 ii7 b3 V7 \n"
                "m16 I :||\n"
                "m17 b3 V6\n"
                "m18 I b3 ii b4 viio6 \n"
                "m19 I6 b3 V b4 V7\n"
                "m20 vi || \n"
                "m21 b3 iii\n"
                "m22 V6 b3 V b4 V7 \n"
                "m23 I b2 vi b3 ii6/5 b4 V\n"
                "m24 I ||\n"
                "m25 b3 V b4 V2\n"
                "m26 I6 b3 ii7 b4 viio6 \n"
                "m27 I ||\n"
                "m28 b3 I\n"
                "m29 IV6/5/vi b3 viio/vi\n"
                "m30 vi || b3 vi\n"
                "m31 I6 b3 V b4 V7 \n"
                "m32 vi || b3 I\n"
                "m33 I6 b4 I\n"
                "m34 IV b3 vi\n"
                "m35 ii7 b3 V7 \n"
                "m36 I ||"
            ),
            (
                "m1 Eb: I b3.5 I6 b4 V b4.5 V2\n"
                "m2 I6 b2 V6 Bb: I6 b3 ii6/5 b3.5 ii7 b4 V\n"
                "m3 I || b4 Eb: V b4.5 V2\n"
                "m4 I6 b3 I\n"
                "m5 V6 Bb: I6 b2 V6/5 b3 I b4 V\n"
                "m6 I || b4 Eb: I b4.5 V2/IV\n"
                "m7 IV6 b2 I b2.5 V7/IV b3 IV b4 vi\n"
                "m8 ii7 b2 V7 b3 I b4 V6\n"
                "m9 I b2 ii b2.5 viio6 b3 I6 b4 V b4.5 V7\n"
                "m10 vi || b4 iii\n"
                "m11 V6 b2 V b2.5 V7 b3 I b3.5 vi b4 ii6/5 b4.5 V\n"
                "m12 I || b4 V b4.5 V2\n"
                "m13 I6 b2 ii7 b2.5 viio6 b3 I || b4 I\n"
                "m14 IV6/5/vi b2 viio/vi b3 vi || b4 vi\n"
                "m15 I6 b2 V b2.5 V7 b3 vi || b4 I\n"
                "m16 I6 b2.5 I b3 IV b4 vi\n"
                "m17 ii7 b2 V7 b3 I ||"
            ),
        )
    ],
    # The BCMH analyses below leave out a change of key, or name the wrong one, where the main analysis and the
    # notes agree on the key that the figures are written in.
    # m4 moves to C minor, as in the main analysis: VI is A-flat-C-E-flat (0.34 -> 0.97).
    ("early-choral-bach-johann-sebastian-chorales-087", "BCMH"): [("m4 b2 VI b4 i6", "m4 b2 c: VI b4 i6")],
    # mm. 7-10 are in A minor (VI is F-A-C, V is E-G#-B), as in the main analysis (0.24 -> 0.90).
    ("early-choral-bach-johann-sebastian-chorales-003", "BCMH"): [
        ("m7 VI b2 i6 b3 V b4 i", "m7 a: VI b2 i6 b3 V b4 i")
    ],
    # m1 b3 to m3 b1 is in C major (I is C-E-G), as in the main analysis, before "a: iv" (0.48 -> 0.88).
    ("early-choral-bach-johann-sebastian-chorales-041", "BCMH"): [
        ("m1 v b2 VI b3 I b4 I6", "m1 v b2 VI b3 C: I b4 I6")
    ],
    # m7 b2.5 moves to D, not E (ii6 is G-B-E, V2 G-A-C#-E), as in the main analysis (0.29 -> 0.95).
    ("early-choral-bach-johann-sebastian-chorales-046", "BCMH"): [("b2.5 E: ii6", "b2.5 D: ii6")],
    # m11 b2 moves to D minor, not A minor (V65 is C#-E-G-A), as in the main analysis (0.41 -> 0.92).
    ("early-choral-bach-johann-sebastian-chorales-047", "BCMH"): [("m11 i b2 a: V65", "m11 i b2 d: V65")],
    # m3 b3 moves to A minor (IV65 is F#-A-C-D, viio G#-B-D), as in the main analysis (0.47 -> 0.91).
    ("early-choral-bach-johann-sebastian-chorales-048", "BCMH"): [
        ("b3 IV65 b3.5 viio b4 i", "b3 a: IV65 b3.5 viio b4 i")
    ],
    # m8 b4 moves to G, not D again (V2 is C-D-F#-A), as in the main analysis (0.48 -> 0.92).
    ("early-choral-bach-johann-sebastian-chorales-069", "BCMH"): [("m8 I b4 D: V2", "m8 I b4 G: V2")],
    # m9 b3 to m10 b2 is in A major (V65 is G#-B-D-E, IV D-F#-A), as in the main analysis (0.50 -> 0.84).
    ("early-choral-bach-johann-sebastian-chorales-045", "BCMH"): [
        ("m9 V b2 i b3 V65 b4 I b4.5 V2/IV", "m9 V b2 i b3 A: V65 b4 I b4.5 V2/IV")
    ],
    # m2 is in F major (IV is B-flat-D-F), as in the main analysis (0.44 -> 0.94).
    ("early-choral-bach-johann-sebastian-chorales-011", "BCMH"): [
        ("m2 I6 b2 I b3 IV b4 C: V6/V", "m2 F: I6 b2 I b3 IV b4 C: V6/V")
    ],
    # The chorale opens in F-sharp minor (i is F#-A-C#), as in the main analysis, not A (0.50 -> 0.94).
    ("early-choral-bach-johann-sebastian-chorales-083", "BCMH"): [
        ("m1 A: i b2 V6 b3 i b4 A: V6", "m1 f#: i b2 V6 b3 i b4 A: V6")
    ],
    # The analyses below name the wrong chord rather than the wrong key.
    # mm. 79-80 and 259-260 sound F#-A-C-E-flat and B-D-F-A-flat, the vii°7/V of C and of F that lead to the
    # cadential I64 after them; vii°7/vi would be G#-B-D-F and C#-E-G-B-flat (0.05 -> 1.00).
    ("piano-sonatas-beethoven-ludwig-van-op007-1", "main"): [
        ("m79 C: viio7/vi", "m79 C: viio7/V"),
        ("m259 F: viio7/vi", "m259 F: viio7/V"),
    ],
    # In minor, music21 reads "ii" and "ii7" with the raised sixth degree (D-F-A-C in C minor), but these
    # supertonics sound the lowered one (A-flat in C minor, D-flat in F minor): ii°, iiø65 and iiø7.
    ("openscore-liedercorpus-schumann-robert-frauenliebe-und-leben-op-42-3-ich-kanns-nicht-fassen", "main"): [
        ("m13 ii65", "m13 iiø65"),
        ("m71 ii7", "m71 iiø7"),
        ("m75 ii7", "m75 iiø7"),
        ("m79 ii7", "m79 iiø7"),
    ],
    # The same holds for the vi of m132 (D-flat-F-A-flat, VI) and for the iii after it, whose C-E-flat sounds
    # with A-flat (III). mm. 145-146 sound E-G#-B-D and E-A-C#, the V7/bIII and bIII of G-flat (F-flat major
    # is the lowered third degree); "III" would be B-flat major (0.00 -> 1.00).
    ("quartets-haydn-franz-joseph-op20-no5-1", "main"): [
        ("m89 ii6", "m89 iio6"),
        ("m107 i b3 ii7", "m107 i b3 iiø7"),
        ("m110 ii b2 V7 b3 i", "m110 iio b2 V7 b3 i"),
        ("m111 ii7", "m111 iiø7"),
        ("m130 ii", "m130 iio"),
        ("m132 vi b3 iii", "m132 VI b3 III"),
        ("m133 ii b3 i6", "m133 iio b3 i6"),
        ("m134 V43 b2 i b3 ii", "m134 V43 b2 i b3 iio"),
        ("m145 V7/III b3 III", "m145 V7/bIII b3 bIII"),
        ("m156 V7 b2 i b3 ii", "m156 V7 b2 i b3 iio"),
        ("m159 V7 b2 i b3 ii", "m159 V7 b2 i b3 iio"),
        # m47 beat 4 sounds G-B-flat-D-flat-F-flat, the vii°7 of m46 beat 4, not V (no E-flat sounds).
        # m52 sounds D-flat-F-A-flat-C-flat over the cello's C-flat: V42/IV, not I7 (whose seventh is C).
        ("m47 I b3 iv b4 V", "m47 I b3 iv b4 viio7"),
        ("m52 I7", "m52 V42/IV"),
    ],
    ("quartets-beethoven-ludwig-van-op095-4", "main"): [("m92 ii65", "m92 iiø65")],
    ("quartets-beethoven-ludwig-van-op130-2", "main"): [
        ("m100 VI b2 ii6", "m100 VI b2 iio6"),
        ("m102 VI b2 ii6", "m102 VI b2 iio6"),
        ("m104 VI b2 ii6", "m104 VI b2 iio6"),
        ("m106 VI b2 ii6", "m106 VI b2 iio6"),
    ],
    ("quartets-beethoven-ludwig-van-op132-5", "main"): [("m230 b3 ii7", "m230 b3 iiø7")],
    ("quartets-beethoven-ludwig-van-op018-no3-1", "main"): [("m44 iv b1.5 ii65", "m44 iv b1.5 iiø65")],
    ("quartets-beethoven-ludwig-van-op018-no4-1", "main"): [
        ("m7 ii6[no1][add2] b1.5 ii6", "m7 iio6[no1][add2] b1.5 iio6"),
        ("m142 ii6[no1][add2] b1.5 ii6", "m142 iio6[no1][add2] b1.5 iio6"),
    ],
    ("quartets-haydn-franz-joseph-op20-no2-1", "main"): [
        ("b4.5 ii6", "b4.5 iio6"),
        # m28 transposes m87 up a fifth: beats 3-4 sound D-F#-A-C over D, then E-G-B over E (V7/V and vi/V,
        # as m30 writes them), not G-B-D-F and A-C-E.
        ("m28 viio7/V/V b2 V6/V b3 V7 b4 vi", "m28 viio7/V/V b2 V6/V b3 V7/V b4 vi/V"),
    ],
    ("quartets-haydn-franz-joseph-op20-no3-1", "main"): [
        ("m6 ii65", "m6 iiø65"),
        # m189 sounds F#-A-C-E-flat over the cello's A (A natural, not A-flat): vii°65/V, not a German sixth.
        ("m189 Ger7 b2 V", "m189 viio65/V b2 V"),
    ],
    ("quartets-haydn-franz-joseph-op20-no6-1", "main"): [
        ("m88 ii", "m88 iio"),
        # m32 beat 1 sounds D-F#-A-C (C natural in the second violin), V7/IV rather than I7, and beat 2 has F#
        # in the cello. mm. 35-36 sound E-G#-B-D and then A-C#-E: V7/V and V in D, not V7/IV and IV.
        ("m32 D: I7 b2 I", "m32 D: V7/IV b2 I6"),
        ("m35 I b2 V7/IV", "m35 I b2 V7/V"),
        ("m36 IV", "m36 V"),
    ],
    ("openscore-liedercorpus-schumann-clara-6-lieder-op-13-6-die-stille-lotosblume", "main"): [
        ("m41 f: ii7", "m41 f: iiø7")
    ],
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-06-im-rhein-im-heiligen-strome", "main"): [
        ("m37 VI6 b2 ii", "m37 VI6 b2 iio"),
        ("m38 b2.75 ii7", "m38 b2.75 iiø7"),
    ],
    ("openscore-liedercorpus-schubert-franz-winterreise-d-911-21-das-wirthshaus", "main"): [
        ("m25 c: i b2 VI b2.5 ii6", "m25 c: i b2 VI b2.5 iio6"),
        ("m27 i b2 VI b2.5 ii6", "m27 i b2 VI b2.5 iio6"),
    ],
    ("textbooks-reger-max-modulation-35", "main"): [("b3 ii6 b4 V", "b3 iio6 b4 V")],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k613", "B"): [
        ("m321 ii6", "m321 iio6"),
        # Round 18 variations check; the same corrections for the main analysis, with the reasons, are in the
        # block for variations, keyboard, orchestral and textbook pieces at the end of this table.
        ("m134 ii65 b1.5 V65/V b2 V", "m134 I64 b2 ii65 b2.5 V65/V b3 V"),
        ("m344 V b3 viiø7", "m344 V b3 viiø7/V"),
        ("m370 IV b1.5 viio43 b2.5 viio7/V", "m370 IV b1.5 V7 b2.5 vi"),
    ],
    # The same reading of "vi" in minor gives B-D-F# in D minor, where the passage sounds B-flat-D (VI).
    ("textbooks-kostka-stefan-tonal-harmony-ex18-6", "main"): [("m5 vi b3", "m5 VI b3")],
    # Lowercase numerals that contradict the notes: the opening tonic of this B-flat-major example is
    # B-flat-D-F (I, not i); in A-flat major the supertonic sounds B-flat-D-flat-F (ii6, not ii°6 with F-flat).
    ("textbooks-kostka-stefan-tonal-harmony-ex18-2", "main"): [("m1 Bb: i b3", "m1 Bb: I b3")],
    ("textbooks-aldwell-edward-harmony-and-voice-leading-4a", "main"): [("Ab: iio6", "Ab: ii6")],
    # "vii" without a diminished sign is read as a minor triad on the natural seventh degree, but the Chaconne
    # sounds C#-E-G-B-flat over B-flat (m18) and E (m115): vii°2 and vii°65 of D minor.
    ("variations-and-grounds-bach-johann-sebastian-partita-no2-bwv1004-5-chaconne", "main"): [
        ("m18 IV65 b2 vii2", "m18 IV65 b2 viio2"),
        ("m115 vii65", "m115 viio65"),
    ],
    # In WoO 73, mm. 215-218 arpeggiate D-F#-A over F# in the bass, the dominant of the G minor (vi) that frames
    # them, as in m212; the figures V6/V (C-E-G) and V65/V/vi (A-C#-E-G) contradict the notes (0.05 and
    # 0.32 -> 0.95). In the B analysis, "vii43" reads as A-C-E-G over E, but m139 sounds E-flat-G-A over
    # E-flat, the viiø43.
    ("variations-and-grounds-beethoven-ludwig-van-woo-73", "B"): [
        ("m139 vii43", "m139 viiø43"),
        ("m215 V6/V", "m215 V6/vi"),
        ("m216 V6/V", "m216 V6/vi"),
        ("m217 V6/V", "m217 V6/vi"),
        ("m218 V65/V", "m218 V65/vi"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-73", "main"): [
        ("m215 V65/V/vi", "m215 V65/vi"),
        ("m216 V65/V/vi", "m216 V65/vi"),
        ("m217 V65/V/vi", "m217 V65/vi"),
        ("m218 V65/V/vi", "m218 V65/vi"),
        # Round 18 variations check: in m363 the left hand plays F#3-C4 under A4-E-flat5 in the right, the
        # vii°7/vi (F#-A-C-E-flat) that the B analysis writes; D, the root of V/vi, never sounds.
        ("m363 V b4 V/vi", "m363 V b4 viio7/vi"),
    ],
    # mm. 48-49 tonicize C, as in the main analysis (vi/V, ii6/V, V7/V); written in F, the figures sound
    # D-F-A, B-flat-D-G and C-E-G-B-flat over C-E-G, A-C-F and D-G-B-F (0.34 -> 0.90).
    ("variations-and-grounds-beethoven-ludwig-van-woo-64", "B"): [
        ("m48 vi\nm49 ii6 b3 V7 ||", "m48 vi/V\nm49 ii6/V b3 V7/V ||")
    ],
    # The analysis leaves out score mm. 81-92, which repeat mm. 69-80 note for note, so from m81 on its labels sit
    # twelve bars early: its m89 "I" with the note "final six measures ... echo the preceding music a fifth lower"
    # is the A-major chord of score m101 (chord-tone fit of mm. 81-108 0.39 as placed, 0.95 with the repeat).
    ("early-choral-monteverdi-claudio-madrigals-book-4-01", "main"): [
        (
            "m81 V b3 VI\nm82 V6/iv b3 iv\nm82var1 I6 b3 iv",
            "m81-92 = m69-80\nm93 V b3 VI\nm94 V6/iv b3 iv\nm94var1 I6 b3 iv",
        ),
        (
            "m83 v \nm84 i64 b3 V\nm85 = m84\nm86 = m84\nm87 b3 i64\nm88 V",
            "m95 v \nm96 i64 b3 V\nm97 = m96\nm98 = m96\nm99 b3 i64\nm100 V",
        ),
        ("m89 I\nm90 b3 iv64\nm91 I b3 iv64\nm92 = m91", "m101 I\nm102 b3 iv64\nm103 I b3 iv64\nm104 = m103"),
        ("m93 = m91\nm94 I\nm95 iv\nm96 I", "m105 = m103\nm106 I\nm107 iv\nm108 I"),
    ],
    # The same slip in No. 2 (round 24, the lowest-fitting analysis of tune-early_choral): score mm. 39-49
    # repeat mm. 28-38 note for note, the analysis leaves them out, and from m39 on its labels sit eleven bars
    # early (its m39-49 are the chords of score mm. 50-60, ending on the held D-major chord of m60).
    # The cadence of m28 is written out with its key, which a copied bar does not carry.
    ("early-choral-monteverdi-claudio-madrigals-book-4-02", "main"): [
        (
            (
                "m39 A: IV b2 I6 b3 V\nm40 I ||\nm41 d: V b3 i b4 V b4.5 i\nm42 VII b2.5 i b3 VII b3.5 III b4 ii\n"
                "m43 b1.5 III b2 ii b2.5 v b3 IV\nm44 VII b3 viio6/IV b4 IV6\nm45 a: i6 b2 ii6 b3 V b4 i64\n"
                "m46 V b3 i b4 d: III\nm47 I b2 VII6 b3 I6 b4 ii6\nm48 v b3 V\nm49 I"
            ),
            (
                "m39 C: V b3 I ||\nm40-49 = m29-38\nm50 A: IV b2 I6 b3 V\nm51 I ||\n"
                "m52 d: V b3 i b4 V b4.5 i\nm53 VII b2.5 i b3 VII b3.5 III b4 ii\n"
                "m54 b1.5 III b2 ii b2.5 v b3 IV\nm55 VII b3 viio6/IV b4 IV6\nm56 a: i6 b2 ii6 b3 V b4 i64\n"
                "m57 V b3 i b4 d: III\nm58 I b2 VII6 b3 I6 b4 ii6\nm59 v b3 V\nm60 I"
            ),
        ),
    ],
    # "m35-59=m6-30" copies m23 onto m52, but the second verse compresses that bar: A#-C#-F# sounds on beat 1,
    # F#-A# on beat 1.5 and G#-B-E on beat 2, half a beat to a beat before m23's (chord-tone fit of m52 0.35 as
    # copied). Round 24, the lowest-fitting analysis of tune-wir.
    ("openscore-liedercorpus-wolf-hugo-eichendorff-lieder-08-nachtzauber", "main"): [
        ("m35-59=m6-30", "m35-51=m6-22\nm52 B: V6 b1.5 V b2 iv\nm53-59=m24-30")
    ],
    # TAVERN analyses converted to RomanText lose some labels, leaving a blank line or no line for the measure,
    # so the previous chord runs on over a chord that contradicts it; the lost labels are often cadential
    # six-fours, augmented sixths and Neapolitans. Those added here are read from the notes. In WoO 68, m260
    # sounds G-C-E over G, the I64 that the other analysis writes. In K. 455, mm. 298-299 sound A-flat-C-E-flat
    # over C and then A-flat, the Neapolitan of G, and mm. 315 (both) and 270 (B, as in the main analysis) sound
    # D-G-B over D, the I64 before V7.
    ("variations-and-grounds-beethoven-ludwig-van-woo-68", "main"): [
        ("m258 ii65\n", "m258 ii65\nm260 I64\n"),
        # Round 18 variations check: in m121 the bass climbs D3-E-flat3-F3 under B3, F4 and A-flat4, with G
        # only as a melody note, so the chord is vii°65 (B-D-F-A-flat over D), not V9 (G-B-D-F-A-flat over G).
        ("m121 V9", "m121 viio65"),
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k455", "main"): [
        # Round 18 variations check: m284 sounds D4-G4 over B3 in the left hand, B natural, so I6 of G major.
        ("m284 i6", "m284 I6"),
        ("m297 iv6\n", "m297 iv6\nm298 bII6\nm299 bII\n"),
        ("m314 IV b1.67 V65/V\n", "m314 IV b1.67 V65/V\nm315 I64\n"),
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k455", "B"): [
        # Round 18 variations check: m284 sounds D4-G4 over B3 in the left hand, B natural, so I6 of G major.
        ("m284 i6", "m284 I6"),
        ("m269 V7\n", "m269 V7\nm270 I64\n"),
        ("m297 iv6\n", "m297 iv6\nm298 bII6\nm299 bII\n"),
        ("m314 IV b1.67 V65/V\n", "m314 IV b1.67 V65/V\nm315 I64\n"),
    ],
    # Test pieces (round 18). AugmentedNet was scored on these labels as published.
    # WoO 75's coda returns to F major at m487 (I is F-A-C, ii6 B-flat-D-G, vi D-F-A; no A-flat sounds through
    # m519), but both analyses keep the F minor of m461.
    ("variations-and-grounds-beethoven-ludwig-van-woo-75", "main"): [("m487 I\n", "m487 F: I\n")],
    ("variations-and-grounds-beethoven-ludwig-van-woo-75", "B"): [("m487 I\n", "m487 F: I\n")],
    # Both analyses of WoO 78 m102 place V42, I6 and V7/ii a beat and a half early. The bar sounds C-E-G over G3
    # for a beat and a half, then B-D over F3, C-G over E3 and C#-G over A3, so the labels fit when moved; the
    # first label, I64, is read from the notes.
    ("variations-and-grounds-beethoven-ludwig-van-woo-78", "main"): [
        ("m102 V42 b1.5 I6 b3 V7/ii", "m102 I64 b2.5 V42 b3 I6 b4.5 V7/ii")
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-78", "B"): [
        ("m102 V42 b1.5 I6 b3 V7/ii", "m102 I64 b2.5 V42 b3 I6 b4.5 V7/ii")
    ],
    # Op. 28/i mm. 177-178 sound F and E, then B-D-F, over the G pedal: G-B-D-F, which leads to the C minor of
    # m179, not V7 of G (D-F#-A-C).
    ("piano-sonatas-beethoven-ludwig-van-op028-pastorale-1", "main"): [("m177 V7", "m177 V7/IV")],
    # Op. 20/5/iii m6: beat 2 sounds F3, F4, A4 and F5 after V7, a cadence on I; D, the root of vi, never sounds.
    ("quartets-haydn-franz-joseph-op20-no5-3", "main"): [("m6 V7 b2 vi", "m6 V7 b2 I")],
    # Op. 59/2/iii, source m76 (five bars later in the score): on beat 3.5 the cello trills C#3-D#3 under D#4, F#5
    # and A5; no C natural sounds, so the chord is viiø2, not viio2.
    ("quartets-beethoven-ludwig-van-op059-no2-3", "main"): [
        (
            "m76 IV6[add#7] b2 viio b3 viio[no5][add6] b3.5 viio2",
            "m76 IV6[add#7] b2 viio b3 viio[no5][add6] b3.5 viiø2",
        )
    ],
    # Haydn Op. 20, chords read from the score (round 18).
    # m99 sounds B-flat-D-G over the cello's B-flat: ii6 of F before V7, not V6/V (no B natural sounds).
    ("quartets-haydn-franz-joseph-op20-no5-2", "main"): [("m99 V6/V b3 V7", "m99 ii6 b3 V7")],
    # mm. 24-27 descend by fifths: F7, B-flat7 and E-flat7 over the cello's F, B-flat and E-flat, then
    # A-flat-C-E-flat over A-flat. In F minor mm. 26-27 are V7/III and III, not V7/VI and VI (D-flat major).
    ("quartets-haydn-franz-joseph-op20-no5-4", "main"): [("m26 V7/VI", "m26 V7/III"), ("m27 VI", "m27 III")],
    # Beat 4 of mm. 28-29 sounds F-A-B-D# over the cello's F, with B resolving to A: a French sixth, not German
    # (no C sounds; m26 beat 4, F-A-C-D#, is the German sixth).
    ("quartets-haydn-franz-joseph-op20-no4-4", "main"): [
        ("m28 V b4 Ger7", "m28 V b4 Fr43"),
        ("m29 V b4 Ger7", "m29 V b4 Fr43"),
    ],
    # Piano sonatas, round 18 inversion check: chords and timing that the notes contradict.
    # m119 sounds B-D-F over A, then E-G#-B-D over G#2 in the left hand; A-C#-E-G never sounds.
    ("piano-sonatas-beethoven-ludwig-van-op090-1", "main"): [("m119 V65/vi", "m119 V65/iii")],
    # b2.5 sounds E-flat-A-C over E-flat (V7/IV, as in mm. 54, 152 and 156), not A-C#-E-G.
    ("piano-sonatas-mozart-wolfgang-amadeus-k333-1", "main"): [
        (
            "m50 I b2 viio b2.5 V7/V b3 IV6 b3.5 I b4 viio b4.5 V7/IV",
            "m50 I b2 viio b2.5 V7/IV b3 IV6 b3.5 I b4 viio b4.5 V7/IV",
        )
    ],
    # mm. 106-107 repeat mm. 1-2: F1-F2-A2 (I), G1-F2-B-flat2 with D natural (ii7), then A2 and B-flat2 under
    # F-A-C (I6, IV) and C-F-A over C (I64). The analysis copies the variant of mm. 110-111.
    ("piano-sonatas-beethoven-ludwig-van-op054-1", "main"): [
        ("m106 I6 b2 IV b3 V", "m106 I b2 ii7 b3 V"),
        ("m107 I64 b2 iv6", "m107 I6 b2 IV b3 I64"),
    ],
    # The left hand plays an Alberti figure on C#3 (C#-G-E) with no C natural: viio/ii, as in the main analysis.
    ("piano-sonatas-mozart-wolfgang-amadeus-k309-3", "DT"): [
        ("m108 I b2 V6/5/ii", "m108 viio/ii b2 V6/5/ii")
    ],
    # m14 has two endings and DT writes one bar for both: its b4 "d: iio2" (E-G-B-flat over D4, the second
    # ending) lands on the first ending, where B-D-F-A sounds. music21 also reads "iio2" as D-flat-E-G-B-flat.
    ("piano-sonatas-mozart-wolfgang-amadeus-k283-2", "DT"): [
        (
            "m14 G: I b1.5 V7 b2 I b2.5 V7 b3 I b4 d: iio2",
            "m14a G: I b1.5 V7 b2 I b2.5 V7 b3 I\nm14b G: I b1.5 V7 b2 I b2.5 V7 b3 I b4 d: iiø42",
        )
    ],
    # The left hand's Alberti figure is E-flat4-G4 under B-flat4-E-flat5-D5-C5; A-flat never sounds. DT has I.
    ("piano-sonatas-mozart-wolfgang-amadeus-k281-3", "main"): [("\nm92 IV\n", "\nm92 I\n")],
    # The left hand plays E-flat3-C#4-G3-C#4 under A4-A5: E-flat-G-A-C#, a French sixth over E-flat.
    ("piano-sonatas-beethoven-ludwig-van-op049-no1-1", "main"): [("m53 i b2 viio6/V", "m53 i b2 Fr43")],
    # b2 sounds B-flat3-D4-F4-G4 in the left hand under A5-G5, with no E or C: ii65, not V65.
    ("piano-sonatas-beethoven-ludwig-van-op010-no2-1", "main"): [("\nm6 I6 b2 V65", "\nm6 I6 b2 ii65")],
    # The bass descends chromatically C3-B2-B-flat2-A-flat2-G2-F2. Over B2 the chord is B-D-A-flat (viio7/iii;
    # viio7/ii would need A natural), over B-flat2 it is B-flat-E-G (viio64/vi), over G2 it is G-B-flat-C-E
    # (V43/vi). m187 b3 sounds A3-C4-F4 with E-flat6 and A natural, V65/ii; vi65 would need A-flat.
    ("piano-sonatas-beethoven-ludwig-van-op026-1", "main"): [
        ("m89 I6 b2 viio7/ii b3 viio64", "m89 I6 b2 viio7/iii b3 viio64/vi"),
        ("m90 vi6 b2 V6/vi b3 vi", "m90 vi6 b2 V43/vi b3 vi"),
        ("m187 V6/ii b2 viio65/vi b3 vi65", "m187 V6/ii b2 viio65/vi b3 V65/ii"),
    ],
    # Beethoven quartets (round 18)
    # Op. 95/i mm. 62-63 sound A-C-E-flat-G-flat over the cello's E-flat3, vii°43 of B-flat minor (iv);
    # "#viio43/vi" reads as G-B-flat-C#-E.
    ("quartets-beethoven-ludwig-van-op095-1", "main"): [("m62 #viio43/vi", "m62 viio43/iv")],
    # Variations, keyboard, orchestral and textbook pieces (round 18 check of the inversion candidates of
    # `harmo labelfit`): chords, modes and timing that the notes contradict.
    # WoO 68 m122 (B): the left hand holds E-flat3 under C4 and G, the i6 of C minor; E natural never sounds.
    ("variations-and-grounds-beethoven-ludwig-van-woo-68", "B"): [("m122 I", "m122 i6")],
    # WoO 72 m171: the left hand plays F#3-A3 under a C#6-D6 trill, V6/V (D-F#-A over F#); no C sounds, so
    # the chord is not vii°6/V (F#-A-C).
    ("variations-and-grounds-beethoven-ludwig-van-woo-72", "main"): [
        ("m171 viio6/V b3 i/V", "m171 V6/V b3 i/V")
    ],
    # WoO 71 mm. 73, 74 and 82: the left hand plays B2-D3-F3 under G#, F natural and not F#, so the chord is
    # vii°65 (G#-B-D-F over B), not ii6 (B-D-F#); in m74 it then moves to D3 under F-G#-B, vii°43.
    ("variations-and-grounds-beethoven-ludwig-van-woo-71", "main"): [
        ("m73 iv b2 ii6", "m73 iv b2 viio65"),
        ("m74 ii6 b2 viio65 b2.5 viio7/V", "m74 viio65 b2 viio43 b2.5 viio7/V"),
        ("m82 iv b2 ii6", "m82 iv b2 viio65"),
    ],
    # WoO 66 m164 (main): the left hand moves from G#3 to E3 on beat 2, not on beat 2.5, so the root-position
    # V starts there.
    ("variations-and-grounds-beethoven-ludwig-van-woo-66", "main"): [("m164 V6 b2.5 V", "m164 V6 b2 V")],
    # K. 613 (main; the B analysis has the same corrections): in m134 the labels sit a beat early, as the bass
    # plays B-flat2 (I64) on beat 2, B2 (V65/V) on beat 2.5 and C3 (V) on beat 3. In m344 the left hand plays
    # B2-D3-F3 under A4, vii°7/V with B natural (vii°7 of F would be E-G-B-flat-D). In m370 the labels are
    # those of the minore's m423, but the left hand plays B-flat2-C3-D3 under G-B-flat-E and F-A-F: V7 and vi.
    # m424 lost its label in the conversion: C4-C5 under F5-A-flat5, the i64 that the B analysis writes.
    ("variations-and-grounds-mozart-wolfgang-amadeus-k613", "main"): [
        ("m134 ii65 b1.5 V65/V b2 V", "m134 I64 b2 ii65 b2.5 V65/V b3 V"),
        ("m344 V b3 viiø7", "m344 V b3 viiø7/V"),
        ("m370 IV b1.5 viio43 b2.5 viio7/V", "m370 IV b1.5 V7 b2.5 vi"),
        ("m423 IV b1.5 viio43 b2.5 viio7/V\n", "m423 IV b1.5 viio43 b2.5 viio7/V\nm424 i64 ||\n"),
    ],
    # K. 353 m115: the left hand plays C-flat2-C-flat3 under E-flat, G-flat and A, the German sixth of E-flat
    # minor; vii°65/V names C natural, which never sounds.
    ("variations-and-grounds-mozart-wolfgang-amadeus-k353", "main"): [
        ("m115 b1 viio65/V ||", "m115 b1 Ger65 ||")
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k353", "B"): [
        ("m115 b1 viio65/V ||", "m115 b1 Ger65 ||")
    ],
    # K. 398 m165 (main): the left hand plays A2-F3 under A4 and F5, I6 as in the B analysis; D never sounds.
    ("variations-and-grounds-mozart-wolfgang-amadeus-k398", "main"): [
        ("m165 b1 vi b2 ii6 b3 V7", "m165 b1 I6 b2 ii6 b3 V7")
    ],
    # K. 179 m136: the left hand arpeggiates G3-B3-D4 through the bar and F is gone by beat 3, so V7 runs on;
    # no V42 sounds. In m156 (main) "V43M9" is unreadable; the left hand plays D3-C4-A3 under F5-A5, the ii7
    # that the B analysis writes. In m41 (B) the right hand arpeggiates F5-B4-D5 over D3 with no A: vii°6.
    ("variations-and-grounds-mozart-wolfgang-amadeus-k179", "main"): [
        ("m136 V7 b3 V42", "m136 V7"),
        ("m156 V43M9 b3 V7", "m156 ii7 b3 V7"),
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k179", "B"): [
        ("m136 V7 b3 V42", "m136 V7"),
        ("m41 I6 b2 viiø7 b3 I ||", "m41 I6 b2 viio6 b3 I ||"),
    ],
    # Chacony m72: on beat 3.5 the cello plays C3 under E-flat4, C5 and A5, the ii°6 of G minor; "iiø64" names
    # a seventh (G) that is gone and puts E-flat in the bass.
    ("variations-and-grounds-purcell-henry-chacony-z730", "main"): [
        ("m72 i b2 VI b3.5 iiø64", "m72 i b2 VI b3.5 iio6")
    ],
    # Bach chorales, Monteverdi madrigals and lieder: chords that the notes contradict, found while checking
    # the inversion list of `harmo labelfit`.
    # m8 b4 sounds B-D#-F#: the major tonic I6 that the main analysis writes.
    ("early-choral-bach-johann-sebastian-chorales-043", "BCMH"): [
        ("m8 b2 i6 b3 B: V2 b4 i6", "m8 b2 i6 b3 B: V2 b4 I6")
    ],
    # m1 b3 sounds A2 (bass), C4, E-flat4 and F4: the IV65 of the main analysis. No F# sounds.
    ("early-choral-bach-johann-sebastian-chorales-100", "BCMH"): [
        ("m1 i b2 i6 b3 V65/V b4 V6", "m1 i b2 i6 b3 IV65 b4 V6")
    ],
    # m61 b2: the basso enters on F3 under A3 and C4. b4 sounds E3 (basso), G3 and C4: V6 of F, not I6.
    ("early-choral-monteverdi-claudio-madrigals-book-3-12", "main"): [
        ("m61 iii b2 I6 b4 I6", "m61 iii b2 I b4 V6")
    ],
    # "m32-33 = m30-31" copies m31, whose b3 has B3 in the basso; m33 has the basso on E3, C3 and G3 under C-E-G.
    ("early-choral-monteverdi-claudio-madrigals-book-4-11", "main"): [
        ("m32-33 = m30-31", "m32 = m30\nm33 I b3 V")
    ],
    # m15 b3 sounds E3 in the left hand under C4 and G4 with C natural: the Neapolitan sixth before I64, not
    # iio64. "m91-102 = m5-16" carries the correction to m101.
    ("openscore-liedercorpus-wolf-hugo-eichendorff-lieder-20-waldmadchen", "main"): [
        ("m15 I b3 iio64", "m15 I b3 bII6")
    ],
}
# Labels lost in the conversion of both TAVERN analyses of a piece (see above), read from the notes:
# - six-fours over the dominant (I64) after vii°7/V, V7 and V65/V, and a tonic D-F#-A (WoO 65 m374);
# - augmented sixths: A-flat-C-E-flat-F# over A-flat (Ger65) and A-flat-C-F# (It6) in the bar before each
#   variation's six-four of C minor (WoO 80), G-flat-B-flat-D-flat-E (Ger65) before I64 of B-flat (WoO 73 m326);
# - six-fours over F in WoO 73 (mm. 205 and 209: B-flat-D-F over F3 or F4 in the left hand, between I and V7);
# - Neapolitans: E-flat-G-B-flat over G in D minor (bII6, K. 573), A-flat-C-E-flat in G (K. 455 mm. 298-299);
# - vii°7/iii in C (D#-F#-A-C over D#, WoO 80 m101).
TAVERN_LOST_LABELS = {
    "variations-and-grounds-beethoven-ludwig-van-woo-65": [
        ("\nm13 V7\n", "\nm13 V7\nm14 I64\n"),
        ("\nm29 V7\n", "\nm29 V7\nm30 I64\n"),
        ("\nm197 V7\n", "\nm197 V7\nm198 I64\n"),
        ("\nm373 V7\n", "\nm373 V7\nm374 I\n"),
    ],
    "variations-and-grounds-beethoven-ludwig-van-woo-71": [
        ("m304 Ab: viio7/V\n", "m304 Ab: viio7/V\nm305 I64\n"),
        ("m320 viio65/V\n", "m320 viio65/V\nm321 I64\n"),
    ],
    "variations-and-grounds-beethoven-ludwig-van-woo-72": [
        ("Form: Variation 5 d\n", "Form: Variation 5 d\nm183 I64\n"),
    ],
    "variations-and-grounds-beethoven-ludwig-van-woo-73": [
        ("\nm325 i\n", "\nm325 i\nm326 Ger65\nm327 I64\n"),
        ("m365 V65/V\n", "m365 V65/V\nm366 I64\n"),
        ("m204 I\n\nm206 V7", "m204 I\nm205 I64\nm206 V7"),
        ("m208 I\n\nm210 V7", "m208 I\nm209 I64\nm210 V7"),
    ],
    "variations-and-grounds-beethoven-ludwig-van-woo-76": [("m312 ii6\n", "m312 ii6\nm313 I64\n")],
    "variations-and-grounds-beethoven-ludwig-van-woo-80": [
        ("m4 IV6\nm6 iv", "m4 IV6\nm5 Ger65\nm6 iv"),
        ("m12 IV6\nm14 iv", "m12 IV6\nm13 Ger65\nm14 iv"),
        ("m20 IV6\nm22 V", "m20 IV6\nm21 Ger65\nm22 V"),
        ("m36 IV6\nm38 iiø65", "m36 IV6\nm37 Ger65\nm38 iiø65"),
        ("m52 IV6\nm54 V", "m52 IV6\nm53 Ger65\nm54 V"),
        ("m102 I6 b2 ii65", "m101 viio7/iii\nm102 I6 b2 ii65"),
        ("m190 V b2 V42", "m189 It6\nm190 V b2 V42"),
        ("m238 iiø65", "m237 Ger65\nm238 iiø65"),
        ("m246 V b2 viio43", "m245 Ger65\nm246 V b2 viio43"),
        ("m280 iiø65", "m279 Ger65\nm280 iiø65"),
    ],
    "variations-and-grounds-mozart-wolfgang-amadeus-k354": [("m306 viio7/V\n", "m306 viio7/V\nm307 I64\n")],
    "variations-and-grounds-mozart-wolfgang-amadeus-k573": [("\nm165 i\n", "\nm165 i\nm166 bII6\n")],
}
for _piece, _corrections in TAVERN_LOST_LABELS.items():
    for _analyst in ("main", "B"):
        KEY_CORRECTIONS.setdefault((_piece, _analyst), []).extend(_corrections)
# WoO 71 writes ii6 in A minor (B-D-F# by music21's reading) where the notes sound B-D-F: m146 in both
# analyses. In m69 of the main analysis the left hand alternates B3 and C4 under D-F-G# and E-A, so the
# chord is vii°65 (G#-B-D-F over B), as the B analysis writes.
KEY_CORRECTIONS[("variations-and-grounds-beethoven-ludwig-van-woo-71", "main")].append(
    ("m69 ii6", "m69 viio65")
)
for _analyst in ("main", "B"):
    KEY_CORRECTIONS[("variations-and-grounds-beethoven-ludwig-van-woo-71", _analyst)].append(
        ("m146 V65 b1.5 i b2 ii6", "m146 V65 b1.5 i b2 iio6")
    )
# Round 58 labelfit check of K. 455. At the cadences of the theme and its variations the bar sounds the
# cadential six-four over D on beat 1, the dominant (D-F#-A-C over D) on beat 2 and G on beat 3: m16 sounds
# D-G-B, D-F#-A and then G octaves. Both analyses write "V7 b1.5 I" in 2/2, which puts I on beat 2, where
# the dominant sounds. I moves to b2 (beat 3), and V keeps the six-four as the analyses write it. In
# mm. 170, 178 and 194 the left hand plays G3 and then D3 under C-D-F#-A, and in m210 C-D-F#-A is held over
# G1, before G-B-D on beat 3; the analyses write I from the downbeat. m328 (4/4) writes "V7 b2 I" over
# D-B-D and then D-A-C-F#. In m191 the left hand plays G3-B-flat3 under C#4 on beat 2, the vii°7/V that
# the bar prolongs, where the analyses write V6 (F#-A-D). Bar fit 0.50-0.75 -> 0.75-0.92 (piece 0.850 ->
# 0.869).
K455_CADENCE_CORRECTIONS = [
    ("m4 V7 b1.5 I\n", "m4 V7 b2 I\n"),
    ("m12 V7 b1.5 I\n", "m12 V7 b2 I\n"),
    ("m16 V b1.5 I\n", "m16 V b2 I\n"),
    ("m24 V7 b1.5 I\n", "m24 V7 b2 I\n"),
    ("m28 V7 b1.5 I\n", "m28 V7 b2 I\n"),
    ("m36 V7 b1.5 I\n", "m36 V7 b2 I\n"),
    ("m52 V7 b1.5 I\n", "m52 V7 b2 I\n"),
    ("m56 V7 b1.5 I\n", "m56 V7 b2 I\n"),
    ("m64 V7 b1.5 I\n", "m64 V7 b2 I\n"),
    ("m72 V7 b1.5 I\n", "m72 V7 b2 I\n"),
    ("m76 V7 b1.5 i\n", "m76 V7 b2 i\n"),
    ("m84 V7 b1.5 i\n", "m84 V7 b2 i\n"),
    ("m88 V7 b1.5 I\n", "m88 V7 b2 I\n"),
    ("m92 V7 b1.5 I\n", "m92 V7 b2 I\n"),
    ("m100 V7 b1.5 I\n", "m100 V7 b2 I\n"),
    ("m108 V7 b1.5 I\n", "m108 V7 b2 I\n"),
    ("m170 I\n", "m170 V7 b2 I\n"),
    ("m178 I\n", "m178 V7 b2 I\n"),
    ("m191 viio6/V b1.5 V6 b2 viio7/vi", "m191 viio6/V b1.5 viio43/V b2 viio7/vi"),
    ("m194 I\n", "m194 V7 b2 I\n"),
    ("m210 I ||", "m210 V7 b2 I ||"),
    ("m328 V7 b2 I", "m328 V7 b3 I"),
]
for _analyst in ("main", "B"):
    KEY_CORRECTIONS[("variations-and-grounds-mozart-wolfgang-amadeus-k455", _analyst)].extend(
        K455_CADENCE_CORRECTIONS
    )
# Round 58 labelfit check of WoO 71. From m325 the left hand alternates tonic and dominant within each bar,
# where the analyses hold V7: m326 sounds G2-D3-G3-B3-D4 for two beats before D-F#-A-C over C4, m328 the
# same G-major chord before E3-G#3 under D-E-B (V7 of A minor), and mm. 330 and 332 A2-E3-A3-C4-E4 before
# E-G#-B-D over D4 and B-D#-A. m332 lost its label in the conversion. The bars between (mm. 325, 327, 329
# and 331) begin with a six-four over the dominant bass, which the analyses read as V, and are left
# (piece 0.848 -> 0.852 main, 0.863 -> 0.867 B).
for _analyst in ("main", "B"):
    KEY_CORRECTIONS[("variations-and-grounds-beethoven-ludwig-van-woo-71", _analyst)].extend(
        [
            ("m326 V7", "m326 I b2.33 V42"),
            ("m328 a: V7", "m328 I b2 a: V7"),
            ("m330 V7", "m330 i b2.33 V42"),
            ("m331 V7\n\nm333 V", "m331 V7\nm332 i b2.33 V7/V\nm333 V"),
        ]
    )
# Round 58 labelfit check of Les Adieux/i. In mm. 77-78, 81-82 and 85-86 a single line steps down between the
# held chords, D-flat5-C5, C5-C-flat4 and C-flat4-B-flat4, and the second note of each pair is the lowest note
# of the chord that follows (V42/iii over C, the German sixth over C-flat, V7 over B-flat). The analysis
# changes chord a bar later, so C5 sounds alone under i6 (D-flat-F-B-flat), C-flat4 under V42/iii and
# B-flat4 under the German sixth (mm. 78, 82 and 86 0.00 -> 1.00; mm. 78-90 0.747 -> 0.976). The DCML
# analysis also changes chord in these bars.
KEY_CORRECTIONS.setdefault(("piano-sonatas-beethoven-ludwig-van-op081a-les-adieux-1", "main"), []).extend(
    [
        ("m79 Eb: V42/iii", "m78 Eb: V42/iii"),
        ("m83 Ger65", "m82 Ger65"),
        ("m87 V7", "m86 V7"),
    ]
)
# Inversions that every part contradicts, found with the inversion check of `harmo labelfit`.
INVERSION_CORRECTIONS = {
    # The cello holds G2 under E-G-B-flat-D-flat (B-flat is in the second violin): viio65, not viio43.
    ("quartets-beethoven-ludwig-van-op135-4", "main"): [("m6 #viio43", "m6 #viio65")],
    # The cello holds F#2 under D#-F#-A-C (D# is in the second violin): viio65/V, not root position.
    # Round 18: m71, cello F#2 under B-D#-F#-A; m166, cello F#3 under D-F#-A; m174, cello D4 under E-G#-B-D.
    ("quartets-beethoven-ludwig-van-op131-4", "main"): [
        ("m191 viio7/V", "m191 viio65/V"),
        ("m71 V65/V b2", "m71 V43/V b2"),
        ("m166 ii b1.5 IV b2", "m166 ii b1.5 IV6 b2"),
        ("m174 ii64 b2 V7", "m174 ii64 b2 V42"),
    ],
    # The cello descends F-E-flat-D-flat-C under parallel sixth chords, then plays B-flat under E-flat-G-B-flat,
    # D-flat under B-flat-D-flat-F and D under B-flat-D-F-A-flat.
    ("quartets-haydn-franz-joseph-op20-no5-1", "main"): [
        ("m22 IV b3 iii", "m22 IV6 b3 iii6"),
        ("m23 ii b3 I", "m23 ii6 b3 I6"),
        ("m24 V b2 I b3 ii b4 V7/V", "m24 V64 b2 I b3 ii6 b4 V65/V"),
        # Round 18: the cello plays the third under these triads and seventh chords, and the fifth under the
        # B-flat seventh of m78 and the C seventh of m80 (E-flat-G-B-flat-D-flat over B-flat, C-E-G-B-flat over G).
        # m16 rises B-flat-C-D-flat-D under ii, F7, ii and B-flat7; m141 has C-flat under D-flat-F-A-flat-C-flat.
        ("m4 iio b3.75 V7", "m4 iio6 b3.75 V7"),
        ("\nm8 iv\n", "\nm8 iv6\n"),
        ("m10 V b3 i b4 V/V", "m10 V b3 i b4 V6/V"),
        ("m16 ii b2 V7/ii b3 ii b4 V7/V", "m16 ii b2 V43/ii b3 ii6 b4 V65/V"),
        ("m31 ii b2 V7 b3 I", "m31 ii6 b2 V7 b3 I"),
        ("m45 V7 b2 I b3 ii b4 I64", "m45 V7 b2 I b3 ii6 b4 I64"),
        ("m48 I b3 viio7/vi", "m48 I b3 viio65/vi"),
        ("m49 I b2 IV b3", "m49 I b2 IV6 b3"),
        ("m59 I b3 V7", "m59 I b3 V65"),
        ("m60 I b3 V7", "m60 I b3 V65"),
        ("m63 V/IV/iii", "m63 V6/IV/iii"),
        ("m66 V/V/iii", "m66 V6/V/iii"),
        ("m73 c: i b3 V65", "m73 c: i6 b3 V65"),
        ("m78 V7/VI", "m78 V43/VI"),
        ("m80 V7/iv", "m80 V43/iv"),
        ("m110 iio b2 V7", "m110 iio6 b2 V7"),
        ("m130 iio", "m130 iio6"),
        ("m134 V43 b2 i b3 iio b4", "m134 V43 b2 i b3 iio6 b4"),
        ("m138 i b3 V7/VI", "m138 i b3 V43/VI"),
        ("m141 V7/IV", "m141 V42/IV"),
        ("m143 V\n", "m143 V6\n"),
        ("m146 b3 V7", "m146 b3 V65"),
        ("m156 V7 b2 i", "m156 V65 b2 i"),
        ("m159 V7 b2 i", "m159 V65 b2 i"),
    ],
    # Haydn Op. 20, inversions read from every part of the score (round 18). Unless noted, the cello holds the
    # named bass of the corrected figure under the other parts.
    # Op. 20/1/iii: m14 A-flat under C-E-flat; m18 C under A-C-E-flat; m19 E-flat under C-E-flat-G-B-flat;
    # m72 D-flat under B-flat-D-flat-F; m77 B-flat under B-flat-D-flat-F; m84 G under E-flat-G-B-flat.
    ("quartets-haydn-franz-joseph-op20-no1-3", "main"): [
        ("m14 V65 b2 I64 b3 viio6/vi", "m14 V65 b2 I b3 viio6/vi"),
        ("m18 V/V b2 viio/V/V b3 V6/V", "m18 V/V b2 viio6/V/V b3 V6/V"),
        ("m19 iii7 b2 vi b3 vi2", "m19 iii65 b2 vi b3 vi2"),
        ("m72 i b2 V64/III b3 iv7", "m72 i6 b2 V64/III b3 iv7"),
        ("m77 Ab: vi65 b2 ii6 b3 ii2", "m77 Ab: vi65 b2 ii b3 ii2"),
        ("m84 viio b2 i b3 V64", "m84 viio b2 i b3 V6"),
    ],
    # Op. 20/1/iv m145: A under C-E-flat-F, as m146 beat 2 has it.
    ("quartets-haydn-franz-joseph-op20-no1-4", "main"): [("m145 V43/V b2 V", "m145 V65/V b2 V")],
    # Op. 20/2/i: m36 G under E-G-B; m79 F under D-F-A; m84 F# under D-F#-A; m87 A under A-C-E (m87 is m28 a fifth
    # lower); m94 E under C-E-G in a scale rising from the cello's G.
    ("quartets-haydn-franz-joseph-op20-no2-1", "main"): [
        ("m36 vi b4 V6", "m36 vi6 b4 V6"),
        ("m79 iv b1.5 V65/iv", "m79 iv6 b1.5 V65/iv"),
        ("m84 I b2 V65/IV b3 IV b4.5 V/V", "m84 I b2 V65/IV b3 IV b4.5 V6/V"),
        ("m87 viio43/V b2 V6 b3 V7 b4 vi6", "m87 viio43/V b2 V6 b3 V7 b4 vi"),
        ("m94 V b2.5 I64 b4 viio7", "m94 V b2.5 I6 b4 viio7"),
    ],
    # Op. 20/2/iii m40: D under B-D-F.
    ("quartets-haydn-franz-joseph-op20-no2-3", "main"): [("m40 IV b3 viio", "m40 IV b3 viio6")],
    # Op. 20/2/iv: m27 F under F-A-C-E; m41 E under A-C#-E-G; m42 B under G#-B-D; m61 G# under E-G#-D; m64 C#
    # under A#-C#-E; m68 C under A-C-E in a chromatic descent; m79 C under A-C-E with suspended G and B.
    ("quartets-haydn-franz-joseph-op20-no2-4", "main"): [
        ("m27 IV2 b1.67 viio7", "m27 IV7 b1.67 viio7"),
        ("m41 v7 b1.67 ii6 b2 V7/ii b2.67 V7/ii", "m41 v7 b1.67 ii6 b2 V43/ii b2.67 V43/ii"),
        ("m42 d: i b2 V b2.33 viio/V b2.67 V65", "m42 d: i b2 V b2.33 viio6/V b2.67 V65"),
        ("m61 IV6 b1.33 viio b1.67 ii64 b2 V/vi", "m61 IV6 b1.33 viio b1.67 ii64 b2 V65/vi"),
        (
            "m64 viio6/vi b1.67 iii64 b2 V/iii b2.33 viio/vii",
            "m64 viio6/vi b1.67 iii64 b2 V/iii b2.33 viio6/vii",
        ),
        ("m68 i b1.33 viio b1.67 viio64/III b2 iv b2.33", "m68 i b1.33 viio b1.67 viio64/III b2 iv6 b2.33"),
        ("m79 ii b1.67 viio", "m79 ii6 b1.67 viio"),
    ],
    # Op. 20/3/i: m8 G under E-flat-G-B-flat (VI6, as in m1); m87 D under B-flat-D-A-flat; m135 G under
    # E-flat-G-D-flat (no B-flat sounds).
    ("quartets-haydn-franz-joseph-op20-no3-1", "main"): [
        ("m8 b2.5 VI", "m8 b2.5 VI6"),
        ("m87 I b2 V7/IV", "m87 I b2 V65/IV"),
        ("m135 vi b2 V64/IV", "m135 vi b2 V65/IV"),
    ],
    # Op. 20/3/ii: m8 A under D-F-A in a chromatic descent (a passing six-four); m39 G under E-flat-G-B-flat;
    # m79 C under A-flat-C-E-flat-G.
    ("quartets-haydn-franz-joseph-op20-no3-2", "main"): [
        ("m8 III b2 v b3 viio7/ii", "m8 III b2 v64 b3 viio7/ii"),
        ("m39 VII b3 VI", "m39 VII b3 VI6"),
        ("m79 III7", "m79 III65"),
    ],
    # Op. 20/4/i: m195 D# under D#-F#-A-C; mm. 281-282 F# under D-F#-A.
    ("quartets-haydn-franz-joseph-op20-no4-1", "main"): [
        ("m195 viio43/iv b3 iv", "m195 viio7/iv b3 iv"),
        ("m281 I", "m281 I6"),
    ],
    # Op. 20/4/ii: mm. 5 and 77 E under C#-E-G; mm. 12 and 84 F# under D-F#-A; m75 A under A-C#-E with a passing
    # G; m100 E-flat under E-flat-G, the Neapolitan in root position (the analysis writes "N", read as N6).
    ("quartets-haydn-franz-joseph-op20-no4-2", "main"): [
        ("m5 i b1.5 i6 b2 viio b2.5 i", "m5 i b1.5 i6 b2 viio6 b2.5 i"),
        ("m77 i b1.5 i6 b2 viio b2.5 i", "m77 i b1.5 i6 b2 viio6 b2.5 i"),
        ("m12 V b2.5 V/iv", "m12 V b2.5 V6/iv"),
        ("m84 V b2.5 V/iv", "m84 V b2.5 V6/iv"),
        ("m75 i6 b1.5 VI b2 iio65 b2.5 V65", "m75 i6 b1.5 VI b2 iio65 b2.5 V7"),
        ("m100 N b2 V65/III", "m100 -II b2 V65/III"),
    ],
    # Op. 20/4/iii: m19 G under E-G-B; m35 A under D-F#-A between ii and V, a cadential six-four.
    ("quartets-haydn-franz-joseph-op20-no4-3", "main"): [
        ("m19 I b2 ii b3 V7", "m19 I b2 ii6 b3 V7"),
        ("m35 ii b2 I6 b3 V", "m35 ii b2 I64 b3 V"),
    ],
    # Op. 20/4/iv: mm. 2, 13 and 82 G under E-G-B; m65 B under G-B-D, between V7/VI and V2/VI.
    ("quartets-haydn-franz-joseph-op20-no4-4", "main"): [
        ("m2 I6 b2 viio7/ii b3 ii", "m2 I6 b2 viio7/ii b3 ii6"),
        ("m13 I6 b2 viio7/ii b3 ii", "m13 I6 b2 viio7/ii b3 ii6"),
        ("m82 I6 b2 viio7/ii b3 ii", "m82 I6 b2 viio7/ii b3 ii6"),
        ("m65 VI b2 V2/VI", "m65 VI6 b2 V2/VI"),
    ],
    # Op. 20/5/iv m149: E-flat under F-A-flat-C-E-flat.
    ("quartets-haydn-franz-joseph-op20-no5-4", "main"): [("m149 i b4 i7", "m149 i b4 i42")],
    # Op. 20/6/i: the cello plays the third under the dominant sevenths of mm. 8-10, 15, 66-67, 71, 73, 80, 82,
    # 112 and 121, F# under B-D#-F#-A in mm. 43 and 53, the third under i in mm. 45 and 145, B under G#-B-D in
    # mm. 100 and 102 and E# under C#-E#-G# in m104. In mm. 26-28 and 126 it alternates the third of I with the
    # seventh of V7 (I6 and V42). In mm. 127-128 the viola's A and B lie below the cello, so I stands in root
    # position and V7 over B (V43).
    ("quartets-haydn-franz-joseph-op20-no6-1", "main"): [
        ("m8 V7 b2 I", "m8 V65 b2 I"),
        ("m9 V7 b2 I", "m9 V65 b2 I"),
        ("m10 V7 b2 I", "m10 V65 b2 I"),
        ("m15 V7/vi", "m15 V65/vi"),
        ("m26 I b1.67 V7 b2 I b2.67 V7", "m26 I6 b1.67 V42 b2 I6 b2.67 V42"),
        ("m27 I b1.67 V7 b2 I b2.33 V b2.67 I", "m27 I6 b1.67 V42 b2 I6 b2.33 V42 b2.67 I6"),
        (
            "m28 V7 b1.33 I b1.67 V7 b2 I b2.33 V7 b2.67 I",
            "m28 V42 b1.33 I6 b1.67 V42 b2 I6 b2.33 V42 b2.67 I6",
        ),
        ("m43 I b1.33 V7 b1.67 I b2 IV", "m43 I b1.33 V43 b1.67 I6 b2 IV"),
        ("m45 i b2 V7", "m45 i6 b2 V7"),
        ("m53 V b2 I b2.33 V7 b2.67 I", "m53 V b2 I b2.33 V43 b2.67 I6"),
        ("m66 b: V7 b2 i", "m66 b: V65 b2 i"),
        ("m67 V7 b2 i", "m67 V65 b2 i"),
        ("m71 V7/VII", "m71 V65/VII"),
        ("m73 V7", "m73 V65"),
        ("m80 V7/vii", "m80 V65/vii"),
        ("m82 V7", "m82 V65"),
        ("m100 i b2 iio", "m100 i b2 iio6"),
        ("m102 i b2 iio", "m102 i b2 iio6"),
        ("m104 b2 V", "m104 b2 V6"),
        ("m112 V7 b2 I", "m112 V65 b2 I"),
        ("m121 V7", "m121 V65"),
        ("m126 I b1.67 V7 b2 I b2.67 V7", "m126 I6 b1.67 V42 b2 I6 b2.67 V42"),
        ("m127 I b1.67 V7 b2 I b2.33 V7 b2.67 I", "m127 I6 b1.67 V43 b2 I b2.33 V43 b2.67 I"),
        (
            "m128 V7 b1.33 I b1.67 V7 b2 I b2.33 V7 b2.67 I",
            "m128 V43 b1.33 I b1.67 V43 b2 I b2.33 V43 b2.67 I",
        ),
        ("m145 i b2 V", "m145 i6 b2 V"),
    ],
    # Op. 20/6/ii: mm. 28-29 F# under D#-F#-A; mm. 36-37 F# under B-D#-F#-A.
    ("quartets-haydn-franz-joseph-op20-no6-2", "main"): [
        ("m28 I b3 viio b4 V7", "m28 I b3 viio6 b4 V7"),
        ("m29 I b3 viio b4 V7", "m29 I b3 viio6 b4 V7"),
        ("m36 I b2 I6 b3 V65 b4 V7", "m36 I b2 I6 b3 V43 b4 V7"),
        ("m37 I b2 I6 b3 V65 b4 V7", "m37 I b2 I6 b3 V43 b4 V7"),
    ],
    # Test pieces (round 18). AugmentedNet was scored on these labels as published.
    # Op. 20/3/iv, in G minor: at m8 beat 2 the cello plays G3 under E-flat-B-flat-C# (Ger43, not Ger7, which puts
    # C# in the bass); at m16 the cello holds E-flat3 under F-A-C (V42/III); at m35 it holds D4 under
    # A-flat-B-flat-F (V65/IV); at m81 it holds C-flat3 under E-flat-G-flat-A (Ger65/VI); and in mm. 85-87 it
    # strikes C3 on each downbeat under F#-A-E-flat (viio43).
    ("quartets-haydn-franz-joseph-op20-no3-4", "main"): [
        ("m8 b2 Ger7 b3 V65", "m8 b2 Ger43 b3 V65"),
        ("m16 V65/III b3 III6", "m16 V42/III b3 III6"),
        ("m35 V7/IV", "m35 V65/IV"),
        ("m81 Ger7/VI", "m81 Ger65/VI"),
        ("m85 viio7", "m85 viio43"),
    ],
    # Op. 20/6/iv, in A major: at m25 beat 2 the cello holds D3 under F#-A-B# (Ger65/VI); at m36 beat 4.5 it plays
    # A3 under B-D#-F# (V42/V, resolving to V6); at m61 it strikes C#3 on the downbeat under E (I6, before the
    # root-position I on beat 2).
    ("quartets-haydn-franz-joseph-op20-no6-4", "main"): [
        ("m25 Ger7/VI b3 V/VI", "m25 Ger65/VI b3 V/VI"),
        ("m36 V6/ii b2 V7/ii b3 ii b4.5 V7/V", "m36 V6/ii b2 V7/ii b3 ii b4.5 V42/V"),
        ("m61 A: I b2 I", "m61 A: I6 b2 I"),
    ],
    # Op. 20/2/ii: on the downbeats of m7 (C minor) and m28 (G minor) the cello plays G3 and D4 under the
    # E-flat-B-flat-D and B-flat-F-A of III7: III65.
    ("quartets-haydn-franz-joseph-op20-no2-2", "main"): [
        ("m7 III7 b2", "m7 III65 b2"),
        ("m28 III7 b2", "m28 III65 b2"),
    ],
    # Op. 20/5/iii m79: the cello descends F-D-A-B-flat-G-F under I, IV, I6, ii65, V43 and I; IV has D3 in the bass.
    ("quartets-haydn-franz-joseph-op20-no5-3", "main"): [("m79 I b1.33 IV b1.67", "m79 I b1.33 IV6 b1.67")],
    # WoO 75, in F major. In mm. 23, 72 and 121 the left hand moves B-flat3, A3, E3 (G3 in m121), F3 under an inner
    # C4 and the right hand's E-G-B-flat, so the dominant seventh never has C in the bass: V42 on beat 1, then V65
    # (V43 in m121). In m105 the left hand's B3 sits under G5-D5 (V65/V). In mm. 213 and 215 the left hand's
    # D3-F3-B3 sits under G5 between strokes of a C3 pedal (V43/V; over the same pedal beat 1 is labeled V6), and
    # m214's beat 2 repeats m212's G3-C4 under F4-D5, which both analyses label V7/V; B never sounds.
    ("variations-and-grounds-beethoven-ludwig-van-woo-75", "main"): [
        ("m23 V7\n", "m23 V42 b2 V65\n"),
        ("m72 V7\n", "m72 V42 b2 V65\n"),
        ("m121 V7\n", "m121 V42 b2 V43\n"),
        ("m105 ii6 b1.5 V7/V", "m105 ii6 b1.5 V65/V"),
        ("m213 V6 b2 V65/V", "m213 V6 b2 V43/V"),
        ("m214 V6 b2 V65/V", "m214 V6 b2 V7/V"),
        ("m215 V6 b2 V65/V", "m215 V6 b2 V43/V"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-75", "B"): [
        ("m23 V7\n", "m23 V42 b2 V65\n"),
        ("m72 V7\n", "m72 V42 b2 V65\n"),
        ("m121 V7\n", "m121 V42 b2 V43\n"),
        ("m105 ii6 b1.5 V7/V", "m105 ii6 b1.5 V65/V"),
        ("m213 V6 b2 V65/V", "m213 V6 b2 V43/V"),
        ("m214 V6 b2 V65/V", "m214 V6 b2 V7/V"),
        ("m215 V6 b2 V65/V", "m215 V6 b2 V43/V"),
    ],
    # WoO 70, in G major, analysis B: in m136 the left hand strikes D2 under F#4-A4 (V, as in the main analysis);
    # in m141 it holds B2 under G3-B3-D4 (I6, as in the main analysis).
    ("variations-and-grounds-beethoven-ludwig-van-woo-70", "B"): [
        ("m136 V6 b2 V43", "m136 V b2 V43"),
        ("m141 I b2 V43", "m141 I6 b2 V43"),
    ],
    # WoO 77: in the main analysis, m35 beat 2 is G4-C5 over the left hand's E3 (IV6, as in analysis B); in
    # analysis B, the last eighth of m49 is F#4-F#5 over the left hand's B3 and A3, and D never sounds (V43).
    ("variations-and-grounds-beethoven-ludwig-van-woo-77", "main"): [
        ("m35 I b2 IV b2.5", "m35 I b2 IV6 b2.5")
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-77", "B"): [("m49 ii6 b2.5 V7", "m49 ii6 b2.5 V43")],
    # WoO 78 m93: beat 4 is G4-C5-E5 over the left hand's C3-C4 (I, as in analysis B).
    ("variations-and-grounds-beethoven-ludwig-van-woo-78", "main"): [("m93 V43 b4 I6", "m93 V43 b4 I")],
    # Op. 10/3/i: at m289 (D major) the left hand plays E3 and E4 under G5 and B4, the chord labeled ii at m293;
    # at m296 (G major) it plays B1 under B2-D3, a root-position iii in a sequence of root-position chords.
    ("piano-sonatas-beethoven-ludwig-van-op010-no3-1", "main"): [
        ("m289 ii6 b3 V7", "m289 ii b3 V7"),
        ("m296 iii6 b3 vi", "m296 iii b3 vi"),
    ],
    # Op. 28/i: at m30 (D major) the left hand strikes G2 on beat 2 under E4-E5 (ii6; the analysis copies m30 to
    # m298). At m122 (A major) it holds B1-B2 under D4-F#4-D5, and at m396 (D major) E2-E3 under G4-B4-G5: both
    # resolve V6/ii to a root-position ii.
    ("piano-sonatas-beethoven-ludwig-van-op028-pastorale-1", "main"): [
        ("m30 b2 ii b3 I64", "m30 b2 ii6 b3 I64"),
        ("m122 ii6 b3 V42/V", "m122 ii b3 V42/V"),
        ("m396 ii6 b3 V42/V", "m396 ii b3 V42/V"),
    ],
    # K. 457/iii, analysis DT: "m221-229 = m1-9" copies m9's i, but in m229 the left hand holds E-flat3-G3 under
    # C4 (m9 has C3-E-flat3): i6. "m291-292 = m287-288" copies m287's i, but in m291 and m293 the lowest part
    # alternates E-flat3 and G3 while C sounds only as C5 and C6: i6, as the main analysis has it.
    ("piano-sonatas-mozart-wolfgang-amadeus-k457-3", "DT"): [
        ("m221-229 = m1-9", "m221-228 = m1-8\nm229 i6"),
        ("m291-292 = m287-288", "m291 i6\nm292 V7"),
        ("m293 i", "m293 i6"),
    ],
    # Dichterliebe no. 16: at m41 the left hand plays E1-E2 under C#3-G#3-C#4 (i6); at m55 it holds G3 under
    # E-flat-B-flat in the right hand (II6) before the bass falls to G-flat3 for V42.
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-16-die-alten-bosen-lieder", "main"): [
        ("m41 i", "m41 i6"),
        ("m55 II b2 V42", "m55 II6 b2 V42"),
    ],
    # Chorale 010, analysis BCMH: the bass holds C3 under A3, E4 and A4 for the first half of m6 (i6, as in the
    # main analysis).
    ("early-choral-bach-johann-sebastian-chorales-010", "BCMH"): [("m6 i b3 VII6", "m6 i6 b3 VII6")],
    # WTC I/12 m4: beat 4 sounds G-flat2 under E-flat3, D-flat4 and B-flat4 (iv65). The figure "6b5" names
    # D-double-flat in place of D-flat.
    ("keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-12", "main"): [
        ("m4 viio7 b2 V7[no5] b3 bb: V7 b4 iv6b5", "m4 viio7 b2 V7[no5] b3 bb: V7 b4 iv65")
    ],
    # Op. 18/1/iii m66: the cello holds C#4 under E-G-A (A4 in the viola): V65/vi, not V43/vi.
    ("quartets-beethoven-ludwig-van-op018-no1-3", "main"): [
        ("m66 ii b2 ii6 b3 V43/vi", "m66 ii b2 ii6 b3 V65/vi")
    ],
    # Op. 59/1/i: at m115 beat 4 the cello rests and the first violin's A3 lies under C4-E-flat4 and E-flat5
    # (viio65/vi, as at m116); at m147 the first violin's G#3 and the cello's G#2 lie under B-D-F (root position, as
    # at m145); at m247 the cello plays D#4, then F#4, under A4, C5 and D#5 (viio7, then viio65).
    ("quartets-beethoven-ludwig-van-op059-no1-1", "main"): [
        ("m115 b4 #viio2/vi", "m115 b4 #viio65/vi"),
        ("m147 #viio2/iii", "m147 #viio7/iii"),
        ("m247 #viio2/vii b2 #viio7/vii", "m247 #viio7/vii b2 #viio65/vii"),
    ],
    # Op. 74/iii: at m100 the viola's C4 lies under E4 and A5 while the cello is silent (vi6); in mm. 240-241 the
    # cello plays E-flat2, then D2, under A-C-G and G-B-D, the bass that mm. 71-72 label iiø43/v and V64.
    ("quartets-beethoven-ludwig-van-op074-3", "main"): [
        ("m100 vi", "m100 vi6"),
        ("m240 iiø65/v", "m240 iiø43/v"),
        ("m241 V", "m241 V64"),
    ],
    # Op. 95/iii: at m46 the cello holds B-flat2 under G, D-flat and F-flat (viio65/ii); at m106 beat 3 it plays F4
    # under A-flat-B-D (viio43); at m162 it holds F#3 under E-flat-C-A (root position, as m163's viio43 has F in the
    # cello).
    ("quartets-beethoven-ludwig-van-op095-3", "main"): [
        ("m46 viio/ii", "m46 viio65/ii"),
        ("m106 #viio65 b2 i6 b3 #viio2", "m106 #viio65 b2 i6 b3 #viio43"),
        ("m162 viio65/IV", "m162 viio7/IV"),
    ],
    # Piano sonatas, round 18 inversion check. Each note names the lowest notes, in the left hand unless said.
    # After V43/iv over B3, the left hand plays C4 under A-C-E.
    ("piano-sonatas-beethoven-ludwig-van-op090-1", "main"): [("m192 V43/iv b2 iv", "m192 V43/iv b2 iv6")],
    # m165: A-flat2 is held under F3-C-A-flat. m185: B-flat3/B-flat4 and B-flat2-D3 under B-flat-D-F; D is never
    # lowest. m247: B-flat3/B-flat4 on b1 of the descending bass D-flat-C-flat-B-flat-A-flat. m257: G-flat3-
    # C-flat4-E-double-flat4 under the iv chord (m254-255 write iv6 over E-double-flat3).
    ("piano-sonatas-beethoven-ludwig-van-op106-hammerklavier-1", "main"): [
        ("m165 IV b2 ii", "m165 IV b2 ii6"),
        ("m185 Eb: V6", "m185 Eb: V"),
        ("m247 I64 b1.5", "m247 I6 b1.5"),
        (
            "m257 viio7/ii b1.5 viio42/ii b2 viio7/ii b2.5 iv6",
            "m257 viio7/ii b1.5 viio42/ii b2 viio7/ii b2.5 iv64",
        ),
    ],
    # m30: C#4 is lowest on b1. m71 and m290: D#4-F#4-A4 and G#3-B3-D4 throughout. m196: D4 on b1, then C4-B3.
    ("piano-sonatas-beethoven-ludwig-van-op002-no2-1", "main"): [
        ("m30 I b1.5 V6 b2 I b2.5 IV6", "m30 I6 b1.5 V6 b2 I b2.5 IV6"),
        ("m71 V7", "m71 V65"),
        ("m290 V7", "m290 V65"),
        ("m196 a: viio42", "m196 a: viio43"),
    ],
    # E3-G3 under the right hand's C#5 figure; DT has V43/V.
    ("piano-sonatas-mozart-wolfgang-amadeus-k330-3", "main"): [
        ("m50 V b2 V65/V b2.5 V65", "m50 V b2 V43/V b2.5 V65")
    ],
    # D3 under G-B-F, in the bass line G-E-F-D-C.
    ("piano-sonatas-beethoven-ludwig-van-op022-1", "main"): [
        ("m15 i b2 F: V6 b3 I b4 C: V42", "m15 i b2 F: V6 b3 I b4 C: V43")
    ],
    # F#4-A4-F#4 under D5 and C#6: IV65, as DT has.
    ("piano-sonatas-mozart-wolfgang-amadeus-k576-3", "main"): [
        ("m47 V65 b1.5 I b2 IVM7 b2.5 viio", "m47 V65 b1.5 I b2 IV65 b2.5 viio")
    ],
    # B-flat4 after D5 and A4 (I6, V65, I); DT has I.
    ("piano-sonatas-mozart-wolfgang-amadeus-k570-1", "main"): [
        ("m166 I6 b2 V65 b3 I6", "m166 I6 b2 V65 b3 I")
    ],
    # B3 at b2 as at b1, which DT writes I6.
    ("piano-sonatas-mozart-wolfgang-amadeus-k330-1", "DT"): [
        ("m63 I6 b1.5 viio4/3 b2 I b2.5 viio4/3", "m63 I6 b1.5 viio4/3 b2 I6 b2.5 viio4/3")
    ],
    # C3-E3-A3 throughout, after viio43 over D3.
    ("piano-sonatas-mozart-wolfgang-amadeus-k283-3", "DT"): [("m111 i e: iv", "m111 i6 e: iv6")],
    # D-flat4 under F4 in both bars, in the bass line D-flat-A-B-flat-C.
    ("piano-sonatas-mozart-wolfgang-amadeus-k333-3", "main"): [
        ("m97 i b1.5 V6 b2 i b2.5 V64", "m97 i6 b1.5 V6 b2 i b2.5 V64"),
        ("m98 i b1.5 V6 b2 i", "m98 i6 b1.5 V6 b2 i"),
    ],
    # m8: C4-E-flat4-G-flat4 under A4-E-flat5-G-flat5. m39: D2-D3 on b3. m59: G-flat1-G-flat2 on b1, resolving
    # to IV6 over F1. m65: G1 on b3, as in m64, which the analysis writes V65.
    # Op. 14/1, round 24 labelfit check. "m91-103 = m1-13" copies one bar too many: the recapitulation turns
    # to C major at m103, where a C2-B2 scale runs under E3-G3 and then C-E-G. m104 sounds B-D#-F and then
    # G-B-D-F over the same scale and C pedal, and m105 C-G under a C-major scale, before the German sixth over
    # C at m106. The analysis reads E: I and V43 (F#-A-B-D#) there; C is bVI of E, prolonged by its
    # own dominant over its root (mm. 103-105 0.09-0.37 -> 0.73-0.93).
    ("piano-sonatas-beethoven-ludwig-van-op014-no1-1", "main"): [
        ("m91-103 = m1-13\nm104 V43", "m91-102 = m1-12\nm103 bVI\nm104 V7/bVI\nm105 bVI"),
    ],
    ("piano-sonatas-beethoven-ludwig-van-op111-1", "main"): [
        ("m8 Db: viio7/vi", "m8 Db: viio65/vi"),
        ("m39 I b3 V7", "m39 I b3 V65"),
        ("m59 V65/IV b3 IV6", "m59 V42/IV b3 IV6"),
        ("m65 I6 b3 V7", "m65 I6 b3 V65"),
        # Round 24, the lowest-fitting analysis of tune-bps. m85 b1.5 sounds F#1-F#2 under A4-C5-E-flat5, the
        # viio7/V of the DCML table, not B-D-F-A-flat (0.00 -> 1.00). m133 arpeggiates B-D-F-A-flat after m132's
        # F#-A-C-E-flat, but the analysis goes from m132 to m134, so viio7/V ran on over it (0.00 -> 1.00).
        ("m85 b1.5 viio7", "m85 b1.5 viio7/V"),
        ("m134 V", "m133 viio7\nm134 V"),
    ],
    # m49: A3-C#4-F#4, then G#3-D#4 (B# only in the right hand). m59: A2-E3-A3. mm. 99-100: the bass descends
    # D#3, D3, C#3, B2 under viiø7/V, V7, I6 and V7.
    ("piano-sonatas-beethoven-ludwig-van-op101-1", "main"): [
        ("m49 c#: iv b2 V65", "m49 c#: iv6 b2 V7"),
        ("m59 b2.67 I6", "m59 b2.67 I"),
        ("m99 viiø7/V b2 V7", "m99 viiø7/V b2 V42"),
        ("m100 I6 b2 V65", "m100 I6 b2 V43"),
    ],
    # m126: G2-B-flat2 after V42 over A-flat2. m163: C4-E-flat4 under A-flat5 and C5, after iv6 over D-flat4.
    ("piano-sonatas-beethoven-ludwig-van-op081a-les-adieux-1", "main"): [
        ("m126 V42 b2 I", "m126 V42 b2 I6"),
        ("m163 iv6 b2 III", "m163 iv6 b2 III6"),
    ],
    # D4-F4 under G4; the main analysis has V43.
    ("piano-sonatas-mozart-wolfgang-amadeus-k309-3", "DT"): [("m142 b2.5 V7", "m142 b2.5 V43")],
    # C#4, with A4 held above, between I over D4 and viio6/V over B3; DT has V6.
    ("piano-sonatas-mozart-wolfgang-amadeus-k284-3", "main"): [
        ("m11 V65 b1.5 I b2 V b2.5 viio6/V", "m11 V65 b1.5 I b2 V6 b2.5 viio6/V")
    ],
    # m62: D4-A4 after V6 over C#4. m185: F#2-F#3 in the descending bass B-A-G-F#. m247: G3-G4. The main
    # analysis writes the same three.
    ("piano-sonatas-mozart-wolfgang-amadeus-k284-3", "DT"): [
        ("m62 ii b1.5 V6 b2 I6 b2.5 IV6", "m62 ii b1.5 V6 b2 I b2.5 IV6"),
        ("m185 vi b1.5 viio6/IV b2 IV b2.5 V+/IV", "m185 vi b1.5 viio6/IV b2 IV b2.5 V+6/IV"),
        (
            "m247 viio/ii b1.5 ii b2 viio4/3/ii b2.5 ii b3 viio b3.5 I",
            "m247 viio/ii b1.5 ii b2 viio4/3/ii b2.5 ii6 b3 viio b3.5 I",
        ),
    ],
    # B2, then B3-D4, as IV over C3 in m261 and ii over A2 in m263.
    ("piano-sonatas-beethoven-ludwig-van-op031-no1-1", "main"): [
        ("m262 V65/iii b2 iii6", "m262 V65/iii b2 iii")
    ],
    # D4-F4 under F5; the main analysis reads V65/ii from b2.
    ("piano-sonatas-mozart-wolfgang-amadeus-k281-3", "DT"): [
        ("m114 b2 I b2.5 V6/5/ii", "m114 b2 I6 b2.5 V6/5/ii")
    ],
    # m172: B-flat2-B-flat3 under D4-G4-B-flat4. m191: triplets B-flat3-D4-F4-G4 under D5-D6; D is never lowest.
    ("piano-sonatas-beethoven-ludwig-van-op010-no2-1", "main"): [
        ("m172 ii b2 V", "m172 ii6 b2 V"),
        ("m191 IV6 b2 V65/V", "m191 IV b2 V65/V"),
    ],
    # G2-G3 at the top of the rising bass E-flat-F-G.
    ("piano-sonatas-beethoven-ludwig-van-op026-1", "main"): [
        ("m196 I b2 Ab: viio6/V b3 V7", "m196 I b2 Ab: viio6/V b3 V65")
    ],
    # Thirds D4-F4, C4-E-flat4, B-flat3-D4 under I, V43, I; DT has I6.
    ("piano-sonatas-mozart-wolfgang-amadeus-k333-2", "main"): [
        ("m17 I b1.5 V43 b2 I", "m17 I6 b1.5 V43 b2 I")
    ],
    # The Alberti figure starts on C#4 (F#3 in m54) under A4 (D4); DT has I6.
    ("piano-sonatas-mozart-wolfgang-amadeus-k284-2", "main"): [
        ("m18 I b1.5 V6 b2 I b2.5 V43 b3 I b3.5 V6", "m18 I6 b1.5 V6 b2 I b2.5 V43 b3 I b3.5 V6"),
        ("m54 I b1.5 V6 b2 I b2.5 V43 b3 I b3.5 V6", "m54 I6 b1.5 V6 b2 I b2.5 V43 b3 I b3.5 V6"),
    ],
    # B3 at b2 in the descending bass D4-C#4-C4-B3; DT has I6.
    ("piano-sonatas-mozart-wolfgang-amadeus-k311-3", "main"): [
        ("m145 V b1.33 V6/V b1.67 V2 b2 I b2.33 IV", "m145 V b1.33 V6/V b1.67 V2 b2 I6 b2.33 IV")
    ],
    # E-flat2-E-flat3 is held through the bar, in the rising bass D4 (m16), E-flat, F3 (m18).
    ("piano-sonatas-mozart-wolfgang-amadeus-k533-2", "main"): [
        ("m17 ii[no1][add11][add#7][add2] b2 ii", "m17 ii[no1][add11][add#7][add2] b2 ii6")
    ],
    # The octave A#2-A#3 is held for two beats; the main analysis has viio/vi.
    ("piano-sonatas-mozart-wolfgang-amadeus-k311-1", "DT"): [
        ("m49 V6/5/V b3 viio6/vi b: viio6", "m49 V6/5/V b3 viio/vi b: viio")
    ],
    # m20: the lower voice C#4-B#3-C#4 puts B#3 under F#5-D#6 (m19 writes V43 over D#4 in the same figure).
    # m64: C#3-E3-A3 between G#2-B2-E3 and B2-E3-G#3.
    ("piano-sonatas-beethoven-ludwig-van-op109-1", "main"): [
        ("m20 i b2 V42", "m20 i b2 V65"),
        ("m64 b1.75 IV b2.25 I64", "m64 b1.75 IV6 b2.25 I64"),
    ],
    # F#3-A3-D#4; DT has viiø65/V.
    ("piano-sonatas-mozart-wolfgang-amadeus-k331-1", "main"): [
        ("m30 I6 b1.67 viiø7/V b2 Cad64 b2.67 V", "m30 I6 b1.67 viiø65/V b2 Cad64 b2.67 V")
    ],
    # A3-C#4-E4; the main analysis has I.
    ("piano-sonatas-mozart-wolfgang-amadeus-k331-1", "DT"): [("m102 I6 b1.33", "m102 I b1.33")],
    # Beethoven quartets (round 18)
    # Op. 18/3/i m106: cello B2 under G-B-D.
    ("quartets-beethoven-ludwig-van-op018-no3-1", "main"): [("m106 V/IV", "m106 V6/IV")],
    # Op. 18/3/ii m89: cello G2 under G-B-flat-D-flat-E; m115: cello F3 under B-D-F-G#.
    ("quartets-beethoven-ludwig-van-op018-no3-2", "main"): [
        ("b2 viio43/V b2.5 Ger6", "b2 viio65/V b2.5 Ger6"),
        ("b2 #io2 b2.5 V2", "b2 #io43 b2.5 V2"),
    ],
    # Op. 18/2/iv m390: cello D4 under G-B-D-F, then B3 under G-B-D.
    ("quartets-beethoven-ludwig-van-op018-no2-4", "main"): [
        ("m390 V7/IV b1.5 IV b2 V/IV", "m390 V43/IV b1.5 IV b2 V6/IV")
    ],
    # Op. 18/5/iv (analysis bars two before the score's) m190: cello B3 under B-D-F#; m219: cello A2 under D-F-A.
    ("quartets-beethoven-ludwig-van-op018-no5-4", "main"): [
        ("m190 viio/IV b1.5 IV b2 ii6", "m190 viio/IV b1.5 IV b2 ii"),
        ("m219 vi b1.5 IV b2 ii b2.5 iv\n", "m219 vi b1.5 IV b2 ii b2.5 iv64\n"),
    ],
    # Op. 18/6/i m185: cello B-flat2 under B-flat-D-F; m191: cello C3 under C-E-G.
    ("quartets-beethoven-ludwig-van-op018-no6-1", "main"): [
        ("m185 I6 b2 vi7", "m185 I b2 vi7"),
        ("m191 V b1.5 V/V b2 V b2.5 V6/V", "m191 V b1.5 V/V b2 V b2.5 V/V"),
    ],
    # Op. 18/6/iv m27: cello B-flat2 under B-flat-D-flat-F.
    ("quartets-beethoven-ludwig-van-op018-no6-4", "main"): [("m27 i6 b2 II6", "m27 i b2 II6")],
    # Op. 59/1/ii m154: cello E-flat2 under E-flat-G-flat-B-flat-D-flat; m248: cello G-flat2 under E-flat-G-flat-B-flat.
    ("quartets-beethoven-ludwig-van-op059-no1-2", "main"): [
        ("b1.33 ii65 b1.67 V7", "b1.33 ii7 b1.67 V7"),
        ("m248 ii b1.67", "m248 ii6 b1.67"),
    ],
    # Op. 59/2/i m43: cello G4 under G-B-D, then C4 under A-C-E; m51: cello A2 under F#-A-C (no E-flat sounds).
    ("quartets-beethoven-ludwig-van-op059-no2-1", "main"): [
        ("m43 I6 b2 ii64[no1][add2] b2.33 ii64", "m43 I b2 ii6[no1][add2] b2.33 ii6"),
        ("b2.33 viio43 b2.67 I6", "b2.33 viio6 b2.67 I6"),
    ],
    # Op. 59/2/iv m185: cello A3 under D-F#-A-C; m381: cello F#3 under D#-F#-A.
    ("quartets-beethoven-ludwig-van-op059-no2-4", "main"): [
        ("m185 V7 b1.5", "m185 V43 b1.5"),
        ("m381 #viio64", "m381 #viio6"),
    ],
    # Op. 59/3/ii m105: cello C#2 under A-C#-E; m167: cello F3 under D-F-A; m184: cello A2 under A-C-E.
    ("quartets-beethoven-ludwig-van-op059-no3-2", "main"): [
        ("m105 A: I b2", "m105 A: I6 b2"),
        ("b2.33 ii b2.67 V65/ii", "b2.33 ii6 b2.67 V65/ii"),
        ("m184 i64", "m184 i"),
    ],
    # Op. 74/i m155: cello B-flat2 and then D3 under B-flat-D-F-A-flat; m169: cello A-flat4 under D-F-A-flat-C-flat;
    # m170: cello A4 under A-C-E-flat-G-flat.
    ("quartets-beethoven-ludwig-van-op074-1", "main"): [
        ("m155 V65 b2 V43", "m155 V7 b2 V65"),
        ("m169 I b3 Eb: viio2", "m169 I b3 Eb: viio43"),
        ("m170 b3 viio65/V", "m170 b3 viio7/V"),
    ],
    # Op. 74/ii m48: cello F2 under D-F-A-flat.
    ("quartets-beethoven-ludwig-van-op074-2", "main"): [
        ("b1.33 viio/V b1.67 Ger6", "b1.33 viio6/V b1.67 Ger6")
    ],
    # Op. 95/i m73: cello G2 and D3 under G-B-D-F.
    ("quartets-beethoven-ludwig-van-op095-1", "main"): [("m73 V43/V", "m73 V7/V")],
    # Op. 95/ii m101: cello B2 under B-D-F-A-flat; m129: cello D4 under D-F#-A.
    ("quartets-beethoven-ludwig-van-op095-2", "main"): [
        ("b2.5 vio65", "b2.5 vio7"),
        ("m129 I6 b2", "m129 I b2"),
    ],
    # Op. 95/iv m2: cello A3 under F-A-C; m81: cello F2 under D-F-A-flat; m145: cello D3 through the bar under B-D-F.
    ("quartets-beethoven-ludwig-van-op095-4", "main"): [
        ("b2.5 V/iv", "b2.5 V6/iv"),
        ("b1.67 iio/V", "b1.67 iio6/V"),
        ("m145 viio/V", "m145 viio6/V"),
    ],
    # Op. 127/i, round 24 labelfit check. From m147 b2 to m149 the parts arpeggiate D-flat-E-G-B-flat over
    # D-flat3, the diminished seventh that the analysis calls viio7/ii at m154 and that leads to ii6 at m150;
    # its "viio6" names F-A-flat-D, none of which sounds but a passing D (0.05-0.19 -> 0.81-0.96). Over the E-flat2
    # of mm. 155-157 the parts sound E-flat-G-B-flat-D-flat with F-flat, the dominant of A-flat that resolves
    # to IV at m158; "V7" names B-flat-D-F-A-flat, of which only B-flat sounds throughout (0.06-0.29 -> 0.72-0.96).
    ("quartets-beethoven-ludwig-van-op127-1", "main"): [
        ("m147 I b2 Eb: viio6", "m147 I b2 Eb: viio42/ii"),
        ("m155 V7", "m155 V7/IV"),
    ],
    # Op. 127/iv m170: cello and viola D-flat under E-flat-G-B-flat-D-flat; m273: cello B-flat2 under E-flat-G-B-flat.
    ("quartets-beethoven-ludwig-van-op127-4", "main"): [
        ("b1.5 V43 b2 I64", "b1.5 V42 b2 I64"),
        ("m273 I6 b1.33", "m273 I64 b1.33"),
    ],
    # Op. 130/iv m120: cello C#3 under C#-E-G.
    ("quartets-beethoven-ludwig-van-op130-4", "main"): [("b1.33 viio6/V b1.67 V2", "b1.33 viio/V b1.67 V2")],
    # Op. 131/i m15: cello C#3 under A-C#-E; m33: cello C#4 under A#-C#-E-G; m39: cello C#3 under F#-A#-C#-E.
    ("quartets-beethoven-ludwig-van-op131-1", "main"): [
        ("m15 vii b1.5 viio43/VI b2 VI b2.5", "m15 vii b1.5 viio43/VI b2 VI6 b2.5"),
        ("m33 viio7/V", "m33 viio65/V"),
        ("m39 V43 b2 I6 b2.5 V7", "m39 V43 b2 I6 b2.5 V43"),
    ],
    # Op. 131/v m101 and m267: cello E3 under E-G#-B; m131: cello D2 under G#-B-D-F; m306: cello G#2 under E-G#-B-D.
    ("quartets-beethoven-ludwig-van-op131-5", "main"): [
        ("m101 I64 b2 I", "m101 I b2 I"),
        ("m267 I64 b2 I", "m267 I b2 I"),
        ("m131 viio65", "m131 viio43"),
        ("m306 Cad64 b2 V7", "m306 Cad64 b2 V65"),
    ],
    # Op. 131/vii m212: cello F#2 under B-D#-F#-A; m276: viola and cello D#3 under B#-D#-F#-G#;
    # m283: cello F#4 under G#-B#-D#-F#.
    ("quartets-beethoven-ludwig-van-op131-7", "main"): [
        ("b1.75 V7/ii", "b1.75 V43/ii"),
        ("m276 V65", "m276 V43"),
        ("m283 Cad64 b1.5 V7 b2 Cad64 b2.5 V7", "m283 Cad64 b1.5 V7 b2 Cad64 b2.5 V42"),
    ],
    # Op. 132/i m8: cello C3 under C-D#-F-A.
    ("quartets-beethoven-ludwig-van-op132-1", "main"): [("m8 Ger43", "m8 Ger42")],
    # Op. 132/v m86: cello C#3 under A#-C#-E-G; m151: cello D4 under G#-B-D-F; m230: viola D3 under B-D-F-A
    # (the cello plays above it).
    ("quartets-beethoven-ludwig-van-op132-5", "main"): [
        ("m86 #viio7/ii", "m86 #viio65/ii"),
        ("b3 #viio65 b3.5", "b3 #viio43 b3.5"),
        ("m230 b3 iiø7", "m230 b3 iiø65"),
    ],
    # Variations, keyboard, orchestral and textbook pieces (round 18). Unless a comment says otherwise, the
    # bass named is the left hand's lowest note (the cello's in the Chacony), the right hand stays above it,
    # and where the other analysis of a TAVERN piece writes the corrected figure the comment says so.
    # WoO 68: m122 sounds C4-E-flat-G over E-flat3 (i6) after the vii°65 of m121; in the B analysis m121 has
    # B3-F-A-flat over D3 (V65), m150 climbs F2-G2-A2 under D-F-A (ii6), and m248 sounds A3-C-E over C3 (vi6).
    ("variations-and-grounds-beethoven-ludwig-van-woo-68", "main"): [("m122 i64", "m122 i6")],
    ("variations-and-grounds-beethoven-ludwig-van-woo-68", "B"): [
        ("m121 V7", "m121 V65"),
        ("m150 ii b4 V65/V", "m150 ii6 b4 V65/V"),
        ("m248 vi", "m248 vi6"),
    ],
    # WoO 72 (main; B puts the same note in the bass): the bass is F#4-A4 in m43 (V6/V), A-flat3 in m148 (iv6),
    # B3-D4 in mm. 176-177 (V6), and C#4-A4 in mm. 306-307 (V6/V/V). In m254 the right hand's G3-D4-F4 lie below the
    # left hand's G pedal, so V7 is in root position. In m248 (both) the bass descends G2-F#2-F2-E2 from
    # beat 3, under C-G (I6).
    ("variations-and-grounds-beethoven-ludwig-van-woo-72", "main"): [
        ("m43 V/V", "m43 V6/V"),
        ("m148 iv", "m148 iv6"),
        ("m176 I/V b3 V\nm177 V", "m176 I/V b3 V6\nm177 V6"),
        ("m248 V b3 I", "m248 V b3 I6"),
        ("m254 V65", "m254 V7"),
        ("m306 V/V/V\nm307 V/V/V", "m306 V6/V/V\nm307 V6/V/V"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-72", "B"): [("m248 V b3 I", "m248 V b3 I6")],
    # WoO 65: m276 (main) breaks F#2-A2 under D in the right hand (I6, as B). In the B analysis (main agrees):
    # C#2-E2-A2 in m43 (V6); B2 under A-D#-F# with no E in m71 (V43/V); B1 then G#1 resolving to A in m87
    # (V6/V); F#3-A3 in both hands in m100 (I6); D2 struck on beat 2 of m130 (I); C#2 then D2 in m132 (V65, I);
    # G2 then F#2 in m133 (V42, I6); A#3-C#4 in m245 (V65/vi).
    ("variations-and-grounds-beethoven-ludwig-van-woo-65", "main"): [("m276 I", "m276 I6")],
    ("variations-and-grounds-beethoven-ludwig-van-woo-65", "B"): [
        ("m43 V b2 V42", "m43 V6 b2 V42"),
        ("m71 I b2.5 V7/V ||", "m71 I b2.5 V43/V ||"),
        ("m87 I b2 V/V ||", "m87 I b2 V6/V ||"),
        ("m100 IV b2.5 I", "m100 IV b2.5 I6"),
        ("m130 V7 b2 I64", "m130 V7 b2 I"),
        ("m132 V7 b2 I6", "m132 V65 b2 I"),
        ("m133 V43 b2 I", "m133 V42 b2 I6"),
        ("m245 I b1.67 V7/vi", "m245 I b1.67 V65/vi"),
    ],
    # WoO 71: m18 has D3 under B-F# (ii6); m108 F#1-F#2 under D#-A-B (V43/V); mm. 150 and 159 arpeggiate the
    # dominant from G#3 or G#4 (V65); m194 has the right hand's E4 lowest, under F#-F-E in the melody, with the
    # left hand above (I64); m210 B3-D4-G#4 (V43); m292 holds B1-B2 through the bar (ii° in root position).
    # In the B analysis (the main analysis writes these figures): D4-A4 in m28 (ii65), D3-F3-G#3 on beat 2 of
    # m74 (vii°43), A3-C4-F4 in mm. 143 and 148 (VI6), B2-D3-G#3 in m212 (V43), G#4 in m216 (V6), F#2 in
    # m255 (ii64).
    ("variations-and-grounds-beethoven-ludwig-van-woo-71", "main"): [
        ("m18 ii b2 V ||", "m18 ii6 b2 V ||"),
        ("m108 I b2 V65/V ||", "m108 I b2 V43/V ||"),
        ("m150 viio65/V b1.5 V7 b2.5 i", "m150 viio65/V b1.5 V65 b2.5 i"),
        ("m159 viio65/V b1.5 V7 b2.5 i", "m159 viio65/V b1.5 V65 b2.5 i"),
        ("m194 I6 b2 I64", "m194 I64 b2 I64"),
        ("m210 V6 b2 I", "m210 V43 b2 I"),
        ("m292 iio6", "m292 iio"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-71", "B"): [
        ("m18 ii b2 V ||", "m18 ii6 b2 V ||"),
        ("m28 IV6 b1.5 I64 b2 ii7 b2.5 V ||", "m28 IV6 b1.5 I64 b2 ii65 b2.5 V ||"),
        ("m74 viio65 b1.5 i6 b2 viio65 b2.5 viio7/V", "m74 viio65 b1.5 i6 b2 viio43 b2.5 viio7/V"),
        ("m108 I b2 V65/V ||", "m108 I b2 V43/V ||"),
        ("m143 VI b2 i", "m143 VI6 b2 i"),
        ("m148 i b1.5 VI b2.5 i", "m148 i b1.5 VI6 b2.5 i"),
        ("m150 viio65/V b1.5 V7 b2.5 i", "m150 viio65/V b1.5 V65 b2.5 i"),
        ("m159 viio65/V b1.5 V7 b2.5 i", "m159 viio65/V b1.5 V65 b2.5 i"),
        ("m194 I6 b2 V", "m194 I64 b2 V"),
        ("m210 V6 b2 I", "m210 V43 b2 I"),
        ("m212 V65 b2 I ||", "m212 V43 b2 I ||"),
        ("m216 I b1.5 V b2 I b2.5 V", "m216 I b1.5 V b2 I b2.5 V6"),
        ("m255 ii6 b1.67", "m255 ii64 b1.67"),
        ("m292 iio6", "m292 iio"),
    ],
    # WoO 66 (the B analysis mostly agrees): G#3-B3 in m20 (V6); D#4 on beat 2.5 of m94 with A only in the right
    # hand (vii°/V); F#4-A4 in m95 (V64/V); A3-F#3 in m109 with D only above (IV6); G#3 on beat 2 of m137 and of
    # mm. 114 and 118 in B (vii°); E3 on the downbeat of m125 (V); G#3 held under B3-D4 in m142 (V65); G#3 then
    # E3 in m168 (V6, then V); A3 under D5 in m176 (IV64); G#3 or G#2 on the downbeats of mm. 187 and 191 (V6);
    # G#3 in m324 (V65); E3, B2 and D3 with G# only above in mm. 438 and 440 (V43); C#4 under E5 in m523 (I6);
    # A#2 under G3 and E4 in m242, the raised fourth degree in the bass (Ger7/v). In mm. 369 and 371 the left
    # hand starts on E and descends through D and C# to B, and A never sounds in the bass: the tonic before
    # V is a six-four.
    ("variations-and-grounds-beethoven-ludwig-van-woo-66", "main"): [
        ("m20 V b2 V65/V", "m20 V6 b2 V65/V"),
        ("m94 V6 b2 viio64/V", "m94 V6 b2 viio/V"),
        ("m95 V b2 V/V", "m95 V b2 V64/V"),
        ("m109 I b1.5 IV b2 I6 b2.5 IV", "m109 I b1.5 IV b2 I6 b2.5 IV6"),
        ("m125 V6 b2.5 V6", "m125 V b2.5 V6"),
        ("m137 I b2 viio6 b2.5 I ||", "m137 I b2 viio b2.5 I ||"),
        ("m142 V7", "m142 V65"),
        ("m168 V b1.5 V6 b2 V65/V", "m168 V6 b1.5 V b2 V65/V"),
        ("m176 I b1.5 V b2 I6 b2.5 IV", "m176 I b1.5 V b2 I6 b2.5 IV64"),
        ("m187 V b2.5 V7", "m187 V6 b2.5 V7"),
        ("m191 V b2.5 V7", "m191 V6 b2.5 V7"),
        ("m242 Ger/v b2 V7/v", "m242 Ger7/v b2 V7/v"),
        ("m324 I b2 V43 b2.5 I ||", "m324 I b2 V65 b2.5 I ||"),
        ("m369 I b2.5 V", "m369 I64 b2.5 V"),
        ("m371 I b2.5 V ||", "m371 I64 b2.5 V ||"),
        ("m438 V65", "m438 V43"),
        ("m440 V65", "m440 V43"),
        ("m523 V b4 I", "m523 V b4 I6"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-66", "B"): [
        ("m114 I b2 viio6 b2.5 I ||", "m114 I b2 viio b2.5 I ||"),
        ("m118 I b2 viio6 b2.5 I ||", "m118 I b2 viio b2.5 I ||"),
    ],
    # WoO 69 (the other analysis writes these figures unless noted): main B3-C#4 in m149 (vii°6), E4 or E3
    # under C# on the downbeats of mm. 177 and 185 (I64), A2 under B#-C#-D on beat 2.5 of m248 (i6 of F#
    # minor, an inversion neither analysis writes). In B: G#3-E4 through m60 (V65), C#3 in m63 (I6), F3-A-flat3
    # in m110 (vii°43), A3 on beat 2 of m149 (I), E4 under C#5 in m163 (I64), A#3-E4 in m223 (V6/V/V).
    ("variations-and-grounds-beethoven-ludwig-van-woo-69", "main"): [
        ("m149 viio64 b2 I", "m149 viio6 b2 I"),
        ("m177 I b2.5 viio/ii", "m177 I64 b2.5 viio/ii"),
        ("m185 I b2.5 viio/ii", "m185 I64 b2.5 viio/ii"),
        ("m248 I b2.5 f#: i", "m248 I b2.5 f#: i6"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-69", "B"): [
        ("m60 V43", "m60 V65"),
        ("m63 I64 b2 V7 ||", "m63 I6 b2 V7 ||"),
        ("m110 viio7 b2 viio7/V", "m110 viio43 b2 viio7/V"),
        ("m149 V43 b2 I6 b2.25 IV6", "m149 V43 b2 I b2.25 IV6"),
        ("m163 I", "m163 I64"),
        ("m223 Cad64/V b2 V/V/V b3 V/V ||", "m223 Cad64/V b2 V6/V/V b3 V/V ||"),
    ],
    # K. 613 m462: on beat 3 the left hand plays F4-C5 under B-flat5 and A5, root-position I.
    ("variations-and-grounds-mozart-wolfgang-amadeus-k613", "main"): [("m462 V6 b3 I6", "m462 V6 b3 I")],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k613", "B"): [("m462 V6 b3 I6", "m462 V6 b3 I")],
    # WoO 73: m104 (both) holds D4-F4 under B-flat (I6). In the main analysis (B writes these figures) the left
    # hand's chromatic climb settles on F4 with its lower neighbour E4 under A4-E-flat5 in m26 (V7 of B-flat in
    # root position); D3-E-flat3-E3 under B-flat4 in m60 (V65/V); D3 under F3 in m100 (I6); A3-F4 on the
    # downbeat of m105 (V6). In m232 of B the right hand's A3 and the left hand's A1 are the bass (V7/iii in
    # root position, as the main analysis writes).
    ("variations-and-grounds-beethoven-ludwig-van-woo-73", "main"): [
        ("m26 V65", "m26 V7"),
        ("m60 V/V b3 V ||", "m60 V65/V b3 V ||"),
        ("m100 I b3 ii", "m100 I6 b3 ii"),
        ("m104 I", "m104 I6"),
        ("m105 V b2 I b3 V b4 I ||", "m105 V6 b2 I b3 V b4 I ||"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-73", "B"): [
        ("m104 I", "m104 I6"),
        ("m232 V43/iii", "m232 V7/iii"),
    ],
    # Op. 34: on beat 2.5 of m44 (both) the left hand plays D3-F3 and no B-flat sounds (I6 of B-flat); in m80
    # (main) C4 sounds below D on the offbeat (V42, as B).
    ("variations-and-grounds-beethoven-ludwig-van-op34", "main"): [
        ("m44 I b2.5 Bb: I ||", "m44 I b2.5 Bb: I6 ||"),
        ("m80 I/V b2 V b3 V7", "m80 I/V b2 V b3 V42"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-op34", "B"): [
        ("m44 I b2 I b2.5 Bb: I ||", "m44 I b2 I b2.5 Bb: I6 ||")
    ],
    # WoO 76 (main; B writes these figures): B-flat4-F5 then A4-F5 in mm. 106 and 108 (IV, then I6); G3-E3 in
    # m133 (V42); G-B-flat and E-G figures with C only in the right hand's C6 in mm. 187-188 (V43). In m267
    # (both) F#3-A3-D4 is the lowest line, as the right hand leaves the bass for C5-A4 (V6/ii).
    ("variations-and-grounds-beethoven-ludwig-van-woo-76", "main"): [
        ("m106 IV6 b1.67 I64", "m106 IV b1.67 I6"),
        ("m108 IV6 b1.67 I64", "m108 IV b1.67 I6"),
        ("m133 V7", "m133 V42"),
        ("m187 V7", "m187 V43"),
        ("m188 V7", "m188 V43"),
        ("m267 V/ii", "m267 V6/ii"),
    ],
    ("variations-and-grounds-beethoven-ludwig-van-woo-76", "B"): [("m267 V/ii", "m267 V6/ii")],
    # K. 573 m226 (main): C#2-C#3 in the left hand (V65, as B).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k573", "main"): [("m226 V7", "m226 V65")],
    # K. 501: C3 under E-A in m7 (ii6, as B); in m93 of B the bass E2-G2-F#2 under G-A-C# (V43/V, as main).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k501", "main"): [
        ("m7 ii64 b2 V b2.5 V7 ||", "m7 ii6 b2 V b2.5 V7 ||")
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k501", "B"): [("m93 V b2 V7/V ||", "m93 V b2 V43/V ||")],
    # K. 455 m131: the left hand descends D4-C#4-C4 under A-C-E (ii6) and C4-B3 under G-B-D (I6).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k455", "main"): [
        ("m131 ii b1.75 V b2 I b2.5 vi ||", "m131 ii6 b1.75 V b2 I6 b2.5 vi ||")
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k455", "B"): [
        ("m131 ii b1.75 V b2 I b2.5 vi ||", "m131 ii6 b1.75 V b2 I6 b2.5 vi ||")
    ],
    # K. 398 (main; B writes these figures): B-flat3-A3-G#3-A3 in m60 (I6); A4-C5 under the held F5 in m116
    # (I6) and C4-A4 under it in mm. 118-119 (I64). In m163 (both) F4-F5 under A5 (root-position I).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k398", "main"): [
        ("m60 b1 I", "m60 b1 I6"),
        ("m116 b1 F: I", "m116 b1 F: I6"),
        ("m118 b1 I\nm119 b1 I", "m118 b1 I64\nm119 b1 I64"),
        ("m163 b1 I6 b2 ii6 b3 V7", "m163 b1 I b2 ii6 b3 V7"),
    ],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k398", "B"): [
        ("m163 b1 I6 b2 ii6 b3 V7", "m163 b1 I b2 ii6 b3 V7")
    ],
    # K. 354 mm. 71-72 (B): A-flat4-B-flat4 in the left hand under D (V42, as main).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k354", "B"): [
        ("m71 Eb: I6 b2 V7", "m71 Eb: I6 b2 V42"),
        ("m72 I6 b2 V7", "m72 I6 b2 V42"),
    ],
    # K. 265 m15 (B): C4 under E5 after V7, root-position I (as main).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k265", "B"): [("m15 I64 ||", "m15 I ||")],
    # K. 179: E2-E3 on the downbeat of m97 and E3 under C4 on beat 3 (I6 through the bar); C4 alone under
    # beat 1 of m274 in B (I, as main).
    ("variations-and-grounds-mozart-wolfgang-amadeus-k179", "main"): [("m97 I b3 I6", "m97 I6")],
    ("variations-and-grounds-mozart-wolfgang-amadeus-k179", "B"): [
        ("m97 I b3 I6", "m97 I6"),
        ("m274 I6 b2 V ||", "m274 I b2 V ||"),
    ],
    # Op. 76 m111 (main): octave E3-E4 rising chromatically to A under the right hand's E-D-C#-B; C# is never in
    # the bass, which starts on the fifth (V64; B reads V43).
    ("variations-and-grounds-beethoven-ludwig-van-op76", "main"): [("m111 V6 b3 V ||", "m111 V64 b3 V ||")],
    # WoO 64 m41 (B): G3 under E4-C4 on beat 4 (V64 of F minor, as main).
    ("variations-and-grounds-beethoven-ludwig-van-woo-64", "B"): [
        ("m41 iv6 b2 V43/iv b3 iv b4 V", "m41 iv6 b2 V43/iv b3 iv b4 V64")
    ],
    # WoO 63 m47 (main): F3-A-flat3 on beat 2 (root-position iv, as B).
    ("variations-and-grounds-beethoven-ludwig-van-woo-63", "main"): [
        ("m47 i6 b2 iv6 b3 V ||", "m47 i6 b2 iv b3 V ||")
    ],
    # Modulation examples: the chord after V2 has its third in the bass (C3 in Tchaikovsky 173h, F3 in
    # Rimsky-Korsakov 14c), as do V/V over F3 (Reger 19), V over F (Reger 20, 21) and V over B-flat3 (Reger
    # 46a, 46b). Reger 33 has A2 under D-F#-C (V43); Reger 43a and 43b C3 under C-G-E-flat (iii of A-flat in
    # root position); Rimsky-Korsakov 17b B-flat3 under C-E-G (V42/IV); Aldwell 4b C3 under E-flat-A-flat-C
    # (I6); Tchaikovsky 185a G3 under G-B-D with no E (i65). music21 reads "N" as bII6, but in Reger 08, 74,
    # 75, 76, 77 and Tchaikovsky 189 the first Neapolitan has its root in the bass (A2, E3, E3, B2, B2, A-flat2)
    # before the N6 or V that follows, so it is bII.
    ("textbooks-tchaikovsky-piotr-ilyich-guide-to-the-practical-study-of-harmony-173h", "main"): [
        ("m2 Ab: I", "m2 Ab: I6")
    ],
    ("textbooks-rimsky-korsakov-nicolai-practical-manual-of-harmony-14c", "main"): [("m2 d: i", "m2 d: i6")],
    ("textbooks-reger-max-modulation-19", "main"): [("Cb: V/V", "Cb: V6/V")],
    ("textbooks-reger-max-modulation-20", "main"): [("gb: V", "gb: V6")],
    ("textbooks-reger-max-modulation-21", "main"): [("b2 Gb: V b3", "b2 Gb: V6 b3")],
    ("textbooks-reger-max-modulation-46a", "main"): [("Cb: V", "Cb: V6")],
    ("textbooks-reger-max-modulation-46b", "main"): [("cb: V", "cb: V6")],
    ("textbooks-reger-max-modulation-33", "main"): [("g: V b3", "g: V43 b3")],
    ("textbooks-reger-max-modulation-43a", "main"): [("Ab: iii6", "Ab: iii")],
    ("textbooks-reger-max-modulation-43b", "main"): [("Ab: iii6", "Ab: iii")],
    ("textbooks-rimsky-korsakov-nicolai-practical-manual-of-harmony-17b", "main"): [
        ("m3 V/IV b2 V7/IV", "m3 V/IV b2 V42/IV")
    ],
    ("textbooks-aldwell-edward-harmony-and-voice-leading-4b", "main"): [("b4 I64 b4.5", "b4 I6 b4.5")],
    ("textbooks-tchaikovsky-piotr-ilyich-guide-to-the-practical-study-of-harmony-185a", "main"): [
        ("e: im7", "e: i65")
    ],
    ("textbooks-reger-max-modulation-08", "main"): [("G#: N b4", "G#: bII b4")],
    ("textbooks-reger-max-modulation-74", "main"): [("D#: N b2.5", "D#: bII b2.5")],
    ("textbooks-reger-max-modulation-75", "main"): [("D#: N b2.5", "D#: bII b2.5")],
    ("textbooks-reger-max-modulation-76", "main"): [("A#: N b3.5", "A#: bII b3.5")],
    ("textbooks-reger-max-modulation-77", "main"): [("A#: N b3.5", "A#: bII b3.5")],
    ("textbooks-tchaikovsky-piotr-ilyich-guide-to-the-practical-study-of-harmony-189", "main"): [
        ("G: N b4", "G: bII b4")
    ],
    # Bach chorales, Monteverdi madrigals and lieder. In the chorales the bass part is the bass; where the
    # madrigals' basso rests or crosses above another voice, the lowest sounding voice is.
    # Bach chorales. Most corrections below follow the other analyst, whose figure fits the bass part.
    # The bass part plays C#3 under B-flat3, E4 and G4.
    ("early-choral-bach-johann-sebastian-chorales-021", "BCMH"): [
        ("m1 i6 b2 viio6/iv b3 iv", "m1 i6 b2 viio/iv b3 iv")
    ],
    # The bass part plays G3 under B-flat3, E-flat4 and G4.
    ("early-choral-bach-johann-sebastian-chorales-027", "BCMH"): [("m9 I b2 IV b3 V7", "m9 I b2 IV6 b3 V7")],
    # The bass part plays B2 under A3, D4 and F#4: B-D-F#-A in root position.
    ("early-choral-bach-johann-sebastian-chorales-052", "BCMH"): [("m4 ii65 b2 V7", "m4 ii7 b2 V7")],
    # The bass part holds D4 over the beat and resolves to C#4 under E4 and A4.
    ("early-choral-bach-johann-sebastian-chorales-078", "BCMH"): [
        ("m5 IV6 b2 V65 b3 V b4", "m5 IV6 b2 V65 b3 V6 b4")
    ],
    # The bass part plays A3 under F4: D-F-A over its fifth.
    ("early-choral-bach-johann-sebastian-chorales-079", "BCMH"): [
        ("m14 V b2 V6 b3 a: iv6", "m14 V b2 V6 b3 a: iv64")
    ],
    # The bass part plays G3 (then F#3) under B3 and D4.
    ("early-choral-bach-johann-sebastian-chorales-080", "BCMH"): [
        ("m5 D: viio6 b2 I6 b3 IV6 b4", "m5 D: viio6 b2 I6 b3 IV b4")
    ],
    # The bass part plays G#3 under B3 and D4 or B4 at m3 b3.5 and m9 b4.5.
    ("early-choral-bach-johann-sebastian-chorales-083", "BCMH"): [
        ("m3 IV b2 iii6 b3 IV65 b3.5 viio6", "m3 IV b2 iii6 b3 IV65 b3.5 viio"),
        ("b4 A: IV6 b4.5 viio6", "b4 A: IV6 b4.5 viio"),
    ],
    # The bass part plays G#3 under B3 and B4 at b2.5.
    ("early-choral-bach-johann-sebastian-chorales-084", "BCMH"): [
        ("b2 IV65 b2.5 viio6 b3 I b4 E: ii43", "b2 IV65 b2.5 viio b3 I b4 E: ii43")
    ],
    # The bass part plays A#3 under C#4: F#-A#-C# over its third.
    ("early-choral-bach-johann-sebastian-chorales-085", "BCMH"): [("m2 IV b4 V/V", "m2 IV b4 V6/V")],
    # The bass part plays C#3 under E4 at b3.5.
    ("early-choral-bach-johann-sebastian-chorales-086", "BCMH"): [
        ("b3 D: IV65 b3.5 viio6 b4 I", "b3 D: IV65 b3.5 viio b4 I")
    ],
    # A bare "N" is read as N6; the bass part plays G3 under B3 and D4 (m3 b2, chorale 58; m9 b3, chorale 360).
    ("early-choral-bach-johann-sebastian-chorales-058", "main"): [("m3 i b2 N b3", "m3 i b2 bII b3")],
    ("early-choral-bach-johann-sebastian-chorales-360", "main"): [("b2.5 VI b3 N b4", "b2.5 VI b3 bII b4")],
    # The bass part plays G2 under E4 and F4 (or D4): G-B-D-F in root position.
    ("early-choral-bach-johann-sebastian-chorales-337", "main"): [("b1.5 V6/5/V b2 V", "b1.5 V7/V b2 V")],
    # The bass part plays A2 under E4 and A4 at b4 (score m9, after the folded repeat).
    ("early-choral-bach-johann-sebastian-chorales-333", "main"): [
        ("m8 I6 b2 ii b2.5 viio6 b3 I || b4 V6", "m8 I6 b2 ii b2.5 viio6 b3 I || b4 V")
    ],
    # The bass part plays E3 under G#3 at m8 b4.
    ("early-choral-bach-johann-sebastian-chorales-259", "main"): [
        ("m8 VI b2 iv b3 i || b4 A: V6", "m8 VI b2 iv b3 i || b4 A: V")
    ],
    # The bass part plays A3, G#3, A3 under the dominant at m6 b4.5: its third is lowest.
    ("early-choral-bach-johann-sebastian-chorales-046", "main"): [
        (
            "m6 IV6 b1.5 I64 b2 ii6/5 b2.5 V b3 I || b4 ii b4.5 V7",
            "m6 IV6 b1.5 I64 b2 ii6/5 b2.5 V b3 I || b4 ii b4.5 V65",
        )
    ],
    ("early-choral-bach-johann-sebastian-chorales-046", "BCMH"): [
        (
            "m6 IV6 b1.5 I64 b2 ii65 b2.5 V b3 I b4 ii b4.5 V7",
            "m6 IV6 b1.5 I64 b2 ii65 b2.5 V b3 I b4 ii b4.5 V65",
        )
    ],
    # m6 (score m7): the bass part plays G3, G2, C3, B2, A2, G2; F and E never sound in it. m7: F2, then D2.
    ("early-choral-bach-johann-sebastian-chorales-339", "main"): [
        ("b2.5 V2 b3 I6 b4 I b4.5 V7/IV", "b2.5 V7 b3 I b4 I b4.5 V43/IV"),
        ("m7 ii b1.5 ii6", "m7 ii6 b1.5 ii"),
    ],
    # The bass part plays F3 under C-F-A at m4 b4; A sounds only in the soprano.
    ("early-choral-bach-johann-sebastian-chorales-006", "main"): [
        ("m4 I || b4 I6 C: IV6", "m4 I || b4 I C: IV")
    ],
    ("early-choral-bach-johann-sebastian-chorales-006", "BCMH"): [("m4 I b4 C: IV6", "m4 I b4 C: IV")],
    # The bass part plays F#3 under A3 in the tenor: B-D-F#-A over its fifth.
    ("early-choral-bach-johann-sebastian-chorales-017", "main"): [("m2 ii2", "m2 ii43")],
    ("early-choral-bach-johann-sebastian-chorales-017", "BCMH"): [("m2 A: ii2", "m2 A: ii43")],
    # The bass part plays A2 at m3 b3 and D under B-flat-D-F# at m7 b3, as the main analysis has them.
    ("early-choral-bach-johann-sebastian-chorales-026", "BCMH"): [
        ("b3 iii6 b4 vi7", "b3 iii b4 vi7"),
        ("m7 viio b2 g: iiø43 b3 III+ b4", "m7 viio b2 g: iiø43 b3 III+6 b4"),
    ],
    # The bass part plays B-flat2 for two beats, with B-flat3 in the tenor and G and D above.
    ("early-choral-bach-johann-sebastian-chorales-218", "main"): [("m3 i :||", "m3 i6 :||")],
    # The bass part plays C3 at m8 b2.
    ("early-choral-bach-johann-sebastian-chorales-289", "main"): [("m8 iv b2 viio6/5", "m8 iv b2 viio4/3")],
    # The bass part plays G3 under B3, C#4 and A#3 (score m11).
    ("early-choral-bach-johann-sebastian-chorales-290", "main"): [("m10 viio7/V b2 V", "m10 viio42/V b2 V")],
    # The bass part plays E3, then D3, under the label; no B or F sounds below it.
    ("early-choral-bach-johann-sebastian-chorales-029", "BCMH"): [("m7 I b2 V65/IV", "m7 I b2 V64/IV")],
    # The bass part plays G3 under the tonic at m7 b1.
    ("early-choral-bach-johann-sebastian-chorales-362", "main"): [("m7 I6 b2 iii", "m7 I b2 iii")],
    # Monteverdi madrigals. Where no voice is named, the basso is the lowest voice.
    # The basso plays E3 under the tenor's G3 at m8 b2.
    ("early-choral-monteverdi-claudio-madrigals-book-3-04", "main"): [
        ("m8 V b2 I64 b2.5", "m8 V b2 I6 b2.5")
    ],
    # The basso plays E3 under the tenor's C4 at m93 b1.
    ("early-choral-monteverdi-claudio-madrigals-book-3-05", "main"): [("m93 IV b2 V6", "m93 IV6 b2 V6")],
    # m54: the basso and alto rest and the canto's D4 is lowest. m9 b2: the tenor's C4 is lowest under A4 and C5.
    ("early-choral-monteverdi-claudio-madrigals-book-3-06", "main"): [
        ("m54 V6 b3 I", "m54 V b3 I"),
        ("m9 VI b2 iio64 b3 V", "m9 VI b2 iio6 b3 V"),
    ],
    # The basso rests; the quinto's F3 is lowest under D4 and F4 at m78 b4.
    ("early-choral-monteverdi-claudio-madrigals-book-3-07", "main"): [
        ("m78 i6 b3 v b4 i", "m78 i6 b3 v b4 i6")
    ],
    # The basso rests; the alto's A3 is lowest under F4, A4 and C5 at m51 b3.
    ("early-choral-monteverdi-claudio-madrigals-book-3-11", "main"): [("m51 V b3 I b4", "m51 V b3 I6 b4")],
    # The basso rests; the tenor's B-flat3 is lowest under G4, B-flat4 and D5 at m54 b4.
    ("early-choral-monteverdi-claudio-madrigals-book-3-18", "main"): [("m54 V b4 i", "m54 V b4 i6")],
    # The basso plays F#3 for two beats under the tenor's D4.
    ("early-choral-monteverdi-claudio-madrigals-book-3-19", "main"): [("m16 b3 V", "m16 b3 V6")],
    # m10 b4: the basso rests and the tenor's B-flat3 is lowest under D4, F4 and D5. m35 b4: three voices, with
    # the tenor's C4 and B-flat3 under G4 and B-flat4.
    ("early-choral-monteverdi-claudio-madrigals-book-4-06", "main"): [
        ("m10 V || b4 III6 ", "m10 V || b4 III "),
        ("m35 b4 i64", "m35 b4 i6"),
    ],
    # m5 b3: three voices; the alto's B-flat3 is lowest under G4 and D4. m55: the basso plays F#3 for two beats.
    ("early-choral-monteverdi-claudio-madrigals-book-4-07", "main"): [
        ("m5 b2.5 IV b3 i", "m5 b2.5 IV b3 i6"),
        ("m55 V7 b3 vio6 d: iio6", "m55 V65 b3 vio6 d: iio6"),
    ],
    # The basso plays D3 under F3 and A3 at m55 b1.
    ("early-choral-monteverdi-claudio-madrigals-book-4-09", "main"): [("m55 iv6 b2 i6", "m55 iv b2 i6")],
    # The basso plays B2 for two beats, then A2 under viio6 and G2.
    ("early-choral-monteverdi-claudio-madrigals-book-4-10", "main"): [
        ("m37 b2 IV b3 G: I", "m37 b2 IV b3 G: I6")
    ],
    # Three voices in parallel sixth chords; the alto's B-flat3 is lowest at b3 of m45 and m54.
    ("early-choral-monteverdi-claudio-madrigals-book-4-14", "main"): [
        ("m45 III6 b2.5 ii6 b3 i b4 VII6", "m45 III6 b2.5 ii6 b3 i6 b4 VII6"),
        ("m54 III6 b2.5 ii6 b3 i b4 VII6", "m54 III6 b2.5 ii6 b3 i6 b4 VII6"),
    ],
    # The basso plays C#3 under the tenor's E3 and the alto's A3.
    ("early-choral-monteverdi-claudio-madrigals-book-4-18", "main"): [("m3 b3 V", "m3 b3 V6")],
    # The basso rests; the tenor holds F3 for the whole bar under A3 and C4.
    ("early-choral-monteverdi-claudio-madrigals-book-4-19", "main"): [("m55 I6", "m55 I")],
    # m29: three voices, the tenor's D4 lowest. m41: the tenor and quinto sound G4 under the canto's B-flat4.
    ("early-choral-monteverdi-claudio-madrigals-book-5-06", "main"): [
        ("m29 v b3 VI", "m29 v b3 VI6"),
        ("m41 b2 iv6 b3 III", "m41 b2 iv b3 III"),
    ],
    # Lieder. The piano's left hand holds the bass in each.
    # The analyst's own "#5-6" and "7-6" are figures over C, the left hand's note; "m31-60 = m1-30" carries the
    # correction to mm. 36-37.
    (
        "openscore-liedercorpus-coleridge-taylor-samuel-6-sorrow-songs-op-57-2-when-i-am-dead-my-dearest",
        "main",
    ): [
        ("m6 ii\n", "m6 ii6\n"),
        ("m7 ii\n", "m7 ii6\n"),
    ],
    # The left hand plays A3 and C4 under D#, F# and A.
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-15-aus-alten-marchen-winkt-es", "main"): [
        ("m98 viio7", "m98 viio43")
    ],
    # The left hand plays F2 under C-flat3, A-flat3 and D5: F-A-flat-C-flat-D in root position.
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-11-ein-jungling-liebt-ein-madchen", "main"): [
        ("m31 Eb: iio65", "m31 Eb: iio7")
    ],
    # The left hand plays B3 under D4, G4 and B4 at m11 b1.5.
    ("openscore-liedercorpus-schumann-robert-dichterliebe-op-48-03-die-rose-die-lilie", "main"): [
        ("m11 b1.5 I64 b2 V43", "m11 b1.5 I6 b2 V43")
    ],
    # The left hand rises B-flat2, C3, C#3, D3; it plays D3, F3 and D4 under the tonic.
    ("openscore-liedercorpus-schubert-franz-schwanengesang-d-957-03-fruhlingssehnsucht", "main"): [
        ("m8 viio7/iii b2 I", "m8 viio7/iii b2 I6")
    ],
    # mm. 23 and 27: the left hand plays F3 under the tonic, then C#3. m26: C3, B-flat2, A2 under I, iv6 and V7.
    ("openscore-liedercorpus-schubert-franz-schwanengesang-d-957-01-liebesbotschaft", "main"): [
        ("m23 i b1.5 V65", "m23 i6 b1.5 V65"),
        ("m27 i b1.5 V65", "m27 i6 b1.5 V65"),
        ("m26 I6 b1.5", "m26 I b1.5"),
    ],
    # The left hand plays G1 and G2 under the C pedal at m15 b1.5, between A and F.
    ("openscore-liedercorpus-schubert-franz-die-schone-mullerin-d-795-01-das-wandern", "main"): [
        ("b1.5 V65[no3] b2 I", "b1.5 V43[no3] b2 I")
    ],
    # The left hand plays B2 and F#3 under B3 and F#4 at m41 b3.
    ("openscore-liedercorpus-schubert-franz-winterreise-d-911-05-der-lindenbaum", "main"): [
        ("m41 V b1.67 I b2 ii b3 V65", "m41 V b1.67 I b2 ii b3 V7")
    ],
    # The left hand plays C5 and then C-flat5 under the right hand's E-flat5 and A-flat5.
    ("openscore-liedercorpus-schubert-franz-winterreise-d-911-15-die-kraehe", "main"): [
        ("b2 I6 b2.5 IV b2.75 iv", "b2 I6 b2.5 IV6 b2.75 iv6")
    ],
    # m13: the left hand plays A1 and A2, then C2 and C3, after G1 and A-flat1 in m12. m19: C4 under E-flat4,
    # F#4 and A4.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-5-lieder-op-10-3-abendbild", "main"): [
        ("m13 viio65/V b2 viio43/V", "m13 viio7/V b2 viio65/V"),
        ("m19 i b2 viio7", "m19 i b2 viio43"),
    ],
    # m4: the left hand descends E4, D4, C#4, B3, a step a beat. m9: F#3, E3, D#3.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-5-lieder-op-10-2-vorwurf", "main"): [
        ("m4 i b2 viio43/VI b3 VI b4 viio43/iv", "m4 i6 b2 viio43/VI b3 VI6 b4 viio43/iv"),
        ("m9 c#: viio43 b2 i b3 V9/V", "m9 c#: viio43 b2 i6 b3 V9/V"),
    ],
    # The left hand plays F2 and F3 under C-flat4, E-flat4 and A-flat4.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-5-lieder-op-10-4-im-herbste", "main"): [
        ("m13 i6 b3 iiø6 b4 V", "m13 i6 b3 iiø7 b4 V")
    ],
    # The left hand plays B3 under F#4 and A4; D does not sound. "m3" is copied to mm. 20, 44 and 61.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-5-lieder-op-10-5-bergeslust", "main"): [
        ("m3 I b2 IV b2.67 ii65", "m3 I b2 IV b2.67 ii7")
    ],
    # The left hand plays E-flat2 and E-flat3 for a beat and a half under C4 and G4; "m28-35 = m2-9" carries
    # the correction to m30.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-6-lieder-op-1-1-schwanenlied", "main"): [
        ("m4 iv b2 iiø65", "m4 iv6 b2 iiø65")
    ],
    # The left hand plays B-flat2 and B-flat3 under the tonic, then A2, G2 and F#2.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-3-lieder-2-verlust", "main"): [
        ("m35 i b2 V64", "m35 i6 b2 V64")
    ],
    # The left hand plays D3 and E3 under G#3, B3 and E4 at m28 b3.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-3-lieder-3-die-nonne", "main"): [
        ("m28 V7[no3] b2 Cad64 b3 V7", "m28 V7[no3] b2 Cad64 b3 V42")
    ],
    # The left hand plays C4 under the voice's A-flat4 in the upbeat.
    ("openscore-liedercorpus-hensel-fanny-mendelssohn-6-lieder-op-9-5-der-maiabend", "main"): [
        ("m0 b3.67 Ab: I", "m0 b3.67 Ab: I6")
    ],
    # The left hand plays F3 under D4, G4 and B4.
    ("openscore-liedercorpus-reichardt-louise-zwolf-gesange-op-3-07-die-wiese", "main"): [
        ("b2.67 C: V43", "b2.67 C: V42")
    ],
    # The left hand plays C4 under E-flat4, A-flat4 and C5 at m23 b3.
    ("openscore-liedercorpus-wolf-hugo-eichendorff-lieder-20-waldmadchen", "main"): [
        ("m23 I64 b2 I b3 bII", "m23 I64 b2 I b3 bII6")
    ],
}
# The Op. 20 analyses write German sixths as "Ger7", whose figures put the raised fourth degree in the bass.
# In each label below, the lowered sixth degree is the cello's lowest note throughout and no part sounds the
# raised fourth below it, so the chord is Ger65. Each was checked in every part of the score in round 18: all
# sound the lowered sixth, tonic, lowered third and raised fourth of the key or of the tonicized key. In
# Op. 20/6/i m68 the lower three parts rest for an eighth note under the first violin's figure. Op. 20/4/iv
# mm. 28-29 sound a French sixth and are corrected in KEY_CORRECTIONS.
GER65_CORRECTIONS = {
    ("quartets-haydn-franz-joseph-op20-no1-3", "main"): [
        ("m27 Ger7/V", "m27 Ger65/V"),
        ("m53 IV b2 I6 b3 Ger7/V", "m53 IV b2 I6 b3 Ger65/V"),
        ("m55 V b2 V6/V b3 Ger7/vi", "m55 V b2 V6/V b3 Ger65/vi"),
        ("m85 Ger7", "m85 Ger65"),
    ],
    ("quartets-haydn-franz-joseph-op20-no2-1", "main"): [
        ("m42 Ger7/i", "m42 Ger65/i"),
        ("m101 Ger7/i", "m101 Ger65/i"),
    ],
    ("quartets-haydn-franz-joseph-op20-no2-4", "main"): [("m107 Ger7", "m107 Ger65")],
    ("quartets-haydn-franz-joseph-op20-no3-1", "main"): [("m225 Ger7 b2 viio7/V", "m225 Ger65 b2 viio7/V")],
    ("quartets-haydn-franz-joseph-op20-no3-3", "main"): [("m63 Ger7", "m63 Ger65")],
    ("quartets-haydn-franz-joseph-op20-no4-1", "main"): [
        ("m39 Ger7", "m39 Ger65"),
        ("m172 Ger7", "m172 Ger65"),
    ],
    ("quartets-haydn-franz-joseph-op20-no4-2", "main"): [
        ("m11 b1.5 Ger7", "m11 b1.5 Ger65"),
        ("m16 Ger7", "m16 Ger65"),
        ("m29 VI b2 Ger7", "m29 VI b2 Ger65"),
        ("m70 Ger7", "m70 Ger65"),
        ("m83 b1.5 Ger7", "m83 b1.5 Ger65"),
        ("m88 Ger7", "m88 Ger65"),
    ],
    ("quartets-haydn-franz-joseph-op20-no4-4", "main"): [
        ("m26 b4 Ger7", "m26 b4 Ger65"),
        ("m103 b4 Ger7", "m103 b4 Ger65"),
    ],
    ("quartets-haydn-franz-joseph-op20-no5-1", "main"): [
        ("m9 Ger7", "m9 Ger65"),
        ("m11 V b3 i b4 Ger7", "m11 V b3 i b4 Ger65"),
        ("m81 f: i b3 Ger7", "m81 f: i b3 Ger65"),
        ("m149 f: Ger7", "m149 f: Ger65"),
    ],
    ("quartets-haydn-franz-joseph-op20-no5-2", "main"): [("m32 i6 b2 i b3 Ger7", "m32 i6 b2 i b3 Ger65")],
    ("quartets-haydn-franz-joseph-op20-no6-1", "main"): [("m68 Ger7", "m68 Ger65")],
    ("quartets-haydn-franz-joseph-op20-no6-2", "main"): [("m74 Ger7", "m74 Ger65")],
}
for _table in (INVERSION_CORRECTIONS, GER65_CORRECTIONS):
    for _key, _corrections in _table.items():
        KEY_CORRECTIONS.setdefault(_key, []).extend(_corrections)
ANET_SPLIT_MODULES = ["wir", "abc_dcml", "mps", "wirwtc"]
ANET_SPLITS = ["training", "validation", "test"]
# A minor triad or seventh chord on the seventh degree: "vii" without a diminished sign or an accidental.
MINOR_SEVENTH_DEGREE = re.compile(r"(?<![#b-])vii(?![o%ø+])")
EIGHTH_NOTE_METER = re.compile(r"^(Time Signature:\s*)(3/8)", re.IGNORECASE | re.MULTILINE)
ADDED_TONES = re.compile(r"\[(?:no|add)[^\]]*\]")

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
# Whether to apply KEY_CORRECTIONS, MEASURE_SHIFTS, EXCLUDED_SPANS and CADENCE_CORRECTIONS.
APPLY_CORRECTIONS = True


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--jobs", type=int, default=os.cpu_count())
    parser.add_argument("--data", type=Path, default=DATA)
    parser.add_argument("--manifest", type=Path)
    parser.add_argument("--no-corrections", action="store_true")
    args = parser.parse_args()
    if args.no_corrections and args.data.resolve() == DATA.resolve():
        parser.error("--no-corrections needs --data, so that data/ keeps the corrected labels")
    use_data_directory(args.data.resolve(), not args.no_corrections)
    fetch_sources()
    fetch_dcml_sources()
    wir_pieces = discover_pieces()
    attach_anet_splits(wir_pieces)
    anet_pieces = discover_anet_pieces()
    for piece in anet_pieces:
        piece["id"] = slugify(piece["wir_path"])
    initargs = (DATA, APPLY_CORRECTIONS)
    with multiprocessing.Pool(args.jobs, initializer=use_data_directory, initargs=initargs) as pool:
        wir_results = pool.map(convert_piece, wir_pieces, chunksize=4)
        anet_results = pool.map(convert_piece, anet_pieces, chunksize=4)
    # The agreement set predates the TAVERN pieces and keeps to When in Rome's own scores.
    for piece in wir_results:
        if len(piece["analyses"]) >= 2:
            piece["sets"].append("agreement")
    manifest = [piece for piece in wir_results + anet_results if piece["analyses"]]
    attach_tune_sets(manifest)
    write_manifest(manifest, args.manifest or DATA / "manifest.json")
    print_summary(manifest)


def use_data_directory(path, apply_corrections=True):
    """Reads and writes the corpus in `path` instead of data/, in this process and in the module it uses,
    applying the corrections to the analyses or not."""
    global DATA, APPLY_CORRECTIONS
    DATA = path
    APPLY_CORRECTIONS = apply_corrections
    prepare_corpus_anet.use_data_directory(path)
    prepare_corpus_cadences.use_data_directory(path)


def fetch_sources():
    for name, (url, commit) in SOURCES.items():
        target = DATA / "sources" / name
        if target.exists():
            continue
        if commit is None:
            subprocess.run(["git", "clone", "-q", "--depth", "1", url, str(target)], check=True)
            continue
        subprocess.run(["git", "clone", "-q", "--filter=blob:none", url, str(target)], check=True)
        subprocess.run(["git", "-C", str(target), "checkout", "-q", commit], check=True)


def discover_pieces():
    corpus = DATA / "sources" / "When-in-Rome" / "Corpus"
    pieces = []
    for directory, _, files in sorted(os.walk(corpus)):
        analyses = sorted(
            f
            for f in files
            if f.startswith("analysis") and f.endswith((".txt", ".rntxt")) and f not in EXCLUDED_ANALYSES
        )
        if not analyses:
            continue
        score = find_score(Path(directory), files)
        if score is None:
            continue
        relative = Path(directory).relative_to(corpus)
        directory_in_data = Path(directory).relative_to(DATA)
        pieces.append(
            {
                "id": slugify("/".join(relative.parts)),
                "wir_path": str(relative),
                "score": str(score.relative_to(DATA)),
                "analysis_files": {analyst_name(f): str(directory_in_data / f) for f in analyses},
                "sets": [relative.parts[0].lower()],
            }
        )
    return pieces


def find_score(directory, files):
    if "score.mxl" in files:
        return directory / "score.mxl"
    if "remote.json" not in files:
        return None
    remote = json.loads((directory / "remote.json").read_text())
    url = remote.get("remote_score_mxl", "")
    if "MarkGotham/Chorale-Corpus/" in url:
        return find_chorale_score(url.split("MarkGotham/Chorale-Corpus/", 1)[1])
    if "remote_score_music21" in remote:
        import music21

        path = music21.corpus.getWork(remote["remote_score_music21"])
        return copy_into_data(Path(path), remote["remote_score_music21"])
    return None


def find_chorale_score(url_path):
    """Resolves a Chorale Corpus URL to the local clone, tolerating renamed folders."""
    relative = re.sub(r"^(refs/heads/)?main/", "", url_path)
    for candidate in (relative, relative.replace(",_", "_")):
        path = DATA / "sources" / "Chorale-Corpus" / candidate
        if path.exists():
            return path
    return None


def copy_into_data(source, name):
    target = DATA / "scores" / name
    target.parent.mkdir(parents=True, exist_ok=True)
    data = corrected_score(name, source.read_bytes())
    if not target.exists() or target.read_bytes() != data:
        target.write_bytes(data)
    return target


def slugify(text):
    ascii_text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode()
    return re.sub(r"[^a-z0-9]+", "-", ascii_text.lower()).strip("-")


def attach_anet_splits(pieces):
    """Tags pieces with the AugmentedNet split (training/validation/test) that contains them."""
    by_key = {piece_match_key(p["wir_path"]): p for p in pieces}
    for module in ANET_SPLIT_MODULES:
        duples, splits = load_anet_module(module)
        for split, ids in splits.items():
            for anet_id in ids:
                piece = by_key.get(anet_match_key(module, anet_id, duples))
                if piece is not None:
                    piece["sets"] += [f"anet-{split}", f"anet-{split}-{module}"]
                    piece["anet_id"] = anet_id


def piece_match_key(wir_path):
    """Builds a key from composer, collection and number that survives When in Rome's renames."""
    parts = Path(wir_path).parts[1:]
    return tuple(normalize_component(part) for part in parts)


def normalize_component(text):
    text = slugify(text).replace("-", "")
    return re.sub(r"(?<![0-9])0+(?=[0-9])", "", text)


def anet_match_key(module, anet_id, duples):
    if module == "abc_dcml":
        match = re.fullmatch(r"abc-op(\d+)(?:-no(\d+))?-(\d+)", anet_id)
        opus = f"op{match[1]}" + (f"no{match[2]}" if match[2] else "")
        return ("beethovenludwigvan", opus, match[3])
    if module == "mps":
        match = re.fullmatch(r"mps-k(\d+)-(\d+)", anet_id)
        return ("mozartwolfgangamadeus", f"k{match[1]}", match[2])
    analysis_path = Path(duples[anet_id][0]).parent
    corpus_parts = analysis_path.parts[analysis_path.parts.index("Corpus") + 2 :]
    return tuple(normalize_component(part) for part in corpus_parts)


def convert_piece(piece):
    analyses = {}
    cadences = {}
    for analyst, analysis_file in piece.pop("analysis_files").items():
        corrections, shifts, span = corrections_of((piece["id"], analyst))
        target = convert_analysis(piece, analyst, analysis_file, (corrections, shifts, span))
        if target is None:
            continue
        analyses[analyst] = target
        if has_labels(json.loads((DATA / target).read_text())["harmonies"]):
            cadences[analyst] = target
    piece["analyses"] = analyses
    dcml = dcml_conversion(piece)
    if dcml is not None:
        target = convert_analysis(piece, "DCML", dcml, ([], [], None))
        if target is not None:
            cadences["DCML"] = target
    if cadences:
        piece["cadences"] = cadences
    return piece


def convert_analysis(piece, analyst, analysis_file, corrections):
    """Writes one analysis as JSON, with its cadence labels and phrase endings,
    and returns its path within the data directory, or None if it cannot be read."""
    text_corrections, shifts, span = corrections
    try:
        harmonies = extract_harmonies(DATA / analysis_file, text_corrections, phrase_end_rule(piece))
    except Exception as error:  # noqa: BLE001 - malformed files are reported and skipped.
        print(f"skipping {analysis_file}: {error}")
        return None
    table = dcml_table(DATA / analysis_file)
    if table is not None:
        unplaced = attach_dcml_cadences(harmonies, table)
        if unplaced:
            print(f"{analysis_file}: {unplaced} cadences of {table.name} found no harmony")
        if APPLY_CORRECTIONS:
            move_cadence_labels(harmonies, CADENCE_CORRECTIONS.get((piece["id"], analyst), []))
    shift_measures(harmonies, shifts)
    exclude_span(harmonies, span)
    target = DATA / "groundtruth" / piece["id"] / f"{analyst}.json"
    write_if_changed(target, json.dumps({"source": analysis_file, "harmonies": harmonies}))
    return str(target.relative_to(DATA))


def dcml_conversion(piece):
    """Returns When in Rome's conversion of a DCML table for a BPS piece, whose benchmark analysis is another's."""
    if not any(name.endswith("-bps") for name in piece["sets"]):
        return None
    path = DATA / "sources" / "When-in-Rome" / "Corpus" / piece["wir_path"] / "analysis_DCML.txt"
    return str(path.relative_to(DATA)) if path.exists() else None


def corrections_of(key):
    """Returns the text corrections, measure shifts and excluded span of an analysis, by piece and analyst,
    or none of them when corrections are off."""
    if not APPLY_CORRECTIONS:
        return [], [], None
    return KEY_CORRECTIONS.get(key, []), MEASURE_SHIFTS.get(key, []), EXCLUDED_SPANS.get(key)


def shift_measures(harmonies, shifts):
    for first_measure, bars in shifts:
        for harmony in harmonies:
            if harmony["measure"] >= first_measure:
                harmony["measure"] += bars


def exclude_span(harmonies, spans):
    """Marks the harmonies in the excluded spans, given as one span or a list of them."""
    if spans is None:
        return
    for first_measure, last_measure, reason in spans if isinstance(spans, list) else [spans]:
        (first, suffix), (last, _) = span_measure(first_measure), span_measure(last_measure)
        last = float("inf") if last is None else last
        for harmony in harmonies:
            if first <= harmony["measure"] <= last and suffix in ("", harmony["measure_suffix"]):
                harmony["excluded"] = reason


def span_measure(measure):
    """Returns a span's measure number and ending suffix: 116 and "" for 116, 116 and "b" for "116b"."""
    if not isinstance(measure, str):
        return measure, ""
    number, suffix = re.fullmatch(r"(\d+)([a-z]?)", measure).groups()
    return int(number), suffix


def write_if_changed(path, text):
    """Replaces a file in one step, or not at all when it is unchanged, so that running benchmarks are not disturbed."""
    if path.exists() and path.read_text() == text:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(text)
    os.replace(temporary, path)


def analyst_name(analysis_file):
    stem = Path(analysis_file).stem
    return "main" if stem == "analysis" else stem.removeprefix("analysis_")


def extract_harmonies(path, corrections=(), phrase_rule=None):
    """Reads an analysis's Roman numerals as harmony records, marking phrase endings by `phrase_rule`
    (see `phrase_end_rule`), or none when it is None."""
    import music21

    text = path.read_text(encoding="utf-8-sig")
    for old, new in corrections:
        assert text.count(old) == 1, f"{path}: expected one {old!r}"
        text = text.replace(old, new)
    try:
        score = music21.converter.parse(text, format="romantext", forceSource=True)
    except music21.romanText.translate.RomanTextTranslateException as error:
        if "too many notes" not in str(error):
            raise
        # Some files count the beats of 3/8 in eighth notes, which music21 reads only from "slow 3/8".
        slow_text = EIGHTH_NOTE_METER.sub(r"\1slow \2", text)
        score = music21.converter.parse(slow_text, format="romantext", forceSource=True)
    harmonies = []
    marked, repeat_ends = [], []
    for measure in score.parts[0].getElementsByClass("Measure"):
        rns = list(measure.getElementsByClass("RomanNumeral"))
        phrases, repeats = phrase_marks(measure, rns)
        marked += [len(harmonies) + index for index in phrases]
        repeat_ends += [len(harmonies) + index for index in repeats]
        harmonies += [harmony_record(measure, rn, underlying_chord(rn)) for rn in rns]
    if phrase_rule is not None:
        mark_phrase_ends(harmonies, marked, repeat_ends, phrase_rule)
    return harmonies


def underlying_chord(rn):
    """Returns the chord a Roman numeral stands for, correcting two readings of music21's.

    - Suspended and added tones, such as [no3][add4], are dropped, so that the chord keeps its quality.
    - In minor, a minor triad on the seventh degree (vii, or a tonicized /vii) is built on the natural
      seventh. music21 builds it on the leading tone, which gives chords such as B# D# F## in C# minor.
    """
    from music21 import roman

    figure = natural_minor_sevenths(ADDED_TONES.sub("", rn.figure), rn.key.mode)
    if figure == rn.figure:
        return rn
    # CAUTIONARY is the convention music21 applies when it reads RomanText.
    convention = roman.Minor67Default.CAUTIONARY
    return roman.RomanNumeral(figure, rn.key, sixthMinor=convention, seventhMinor=convention)


def natural_minor_sevenths(figure, mode):
    """Marks minor triads on the seventh degree of a minor key as flat, part by part of a figure such as V/vii."""
    parts = figure.split("/")
    for index in reversed(range(len(parts))):
        if mode == "minor":
            parts[index] = MINOR_SEVENTH_DEGREE.sub("bvii", parts[index])
        mode = "minor" if re.search(r"[iv]", parts[index]) else "major"
    return "/".join(parts)


def harmony_record(measure, rn, chord):
    """Describes a Roman numeral, taking the root, bass and pitches from the chord it stands for."""
    key = rn.key
    tonicized = chord.secondaryRomanNumeralKey
    return {
        "measure": measure.number,
        "measure_suffix": measure.numberSuffix or "",
        "offset": float(rn.offset),
        "figure": rn.figure,
        "key": {"tonic": key.tonic.name, "mode": key.mode},
        "tonicized_key": {"tonic": tonicized.tonic.name, "mode": tonicized.mode} if tonicized else None,
        "root": chord.root().name,
        "bass": chord.bass().name,
        "pitches": [p.name for p in chord.pitches],
    }


def attach_tune_sets(manifest):
    """Adds the tuning sets, which hold every piece outside AugmentedNet's test split.

    - tune: all such pieces.
    - tune-<module>: the training and validation pieces of an AugmentedNet module.
    - tune-<category>: the pieces of a When in Rome category that belong to no AugmentedNet module.
    - agreement-tune: the agreement pieces outside the test split.
    """
    for piece in manifest:
        sets = piece["sets"]
        if "anet-test" in sets:
            continue
        modules = [
            name.split("-", 2)[2]
            for name in sets
            if name.startswith(tuple(f"anet-{s}-" for s in ANET_SPLITS))
        ]
        category = Path(piece["wir_path"]).parts[0].lower()
        extra = ["tune"] + [f"tune-{name}" for name in modules or [category]]
        if "agreement" in sets:
            extra.append("agreement-tune")
        sets += extra


def write_manifest(manifest, path):
    """Replaces the manifest in one step, so that readers never see a partly written file."""
    ids = [piece["id"] for piece in manifest]
    assert len(ids) == len(set(ids)), "duplicate piece ids"
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(json.dumps(manifest, indent=1, ensure_ascii=False))
    os.replace(temporary, path)


def print_summary(manifest):
    counts = {}
    for piece in manifest:
        for name in piece["sets"]:
            counts[name] = counts.get(name, 0) + 1
    for name, count in sorted(counts.items()):
        print(f"{name:40} {count}")


if __name__ == "__main__":
    main()

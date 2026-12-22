"""Census of the wrong-chord labels offered, by the step where a musician would have ruled the chord out.

Reads the offer-sources traces of a bench run (HARMO_OFFER_SOURCES=DIR with HARMO_OFFER_CLASSES set) and classes each
label whose chord-alone verdict is against a tendency or unexplained at its moment: an answer the offering adds; a
change in play (the chord held through another chord the notes state); another whole triad sounding; notes outside
the chord, by the weakest excuse; or only its members sounding. Prints the shares by labels and by distinct chord
over a bass, apart for moments whose notes state no chord, and how often each allowance admits a wrong chord.

Usage: python3 -I tools/inspection/wrong_chords.py DIR [--sample N SEED OUT.tsv]
"""
import collections
import json
import os
import random
import sys

PCS = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}


def pc(name):
    return (PCS[name[0]] + name.count('#') - name.count('b')) % 12


# Priority of a note's excuse: the weakest excuse decides the label's class.
NOTE_ORDER = [
    'restruck', 'line-stops', 'free-anticipation', 'bass-by-step', 'upper-pedal', 'pedal', 'not-shown',
    'held-into', 'nokind', 'anticipation', 'appoggiatura-after-rest', 'appoggiatura', 'escape_tone',
    'incomplete_neighbor', 'neighbor_group', 'retardation', 'embellished_suspension', 'suspension', 'ninth',
    'neighboring_tone', 'passing_tone', 'pedal_point',
]


def note_class(tok):
    name, _, move = tok.rpartition(':')
    parts = name.split('.')
    why, flags = parts[0], set(parts[1:])
    base = why.split('+')[0].rstrip('?')
    struck = 'struck' in flags
    if move[:1] == 'S' and struck and why not in ('pedal', 'upper-pedal'):
        return 'restruck'
    if why == 'line-stops':
        return 'line-stops'
    if why == 'free-anticipation':
        return 'free-anticipation'
    if 'bass' in flags and struck and move[:1] == 's' and why not in ('pedal', 'upper-pedal'):
        return 'bass-by-step'
    if why == 'unjudged':
        return 'held-into'
    if why.startswith('appoggiatura-after-rest'):
        return 'appoggiatura-after-rest'
    return base


SPAN_ORDER = ['line-stops', 'free-anticipation', 'upper-pedal', 'pedal', 'not-shown', 'nokind', 'anticipation',
              'appoggiatura-after-rest', 'appoggiatura', 'escape_tone', 'incomplete_neighbor', 'neighbor_group',
              'retardation', 'embellished_suspension', 'suspension', 'ninth', 'neighboring_tone', 'passing_tone',
              'pedal_point']


def is_thin(t):
    return t[31] != '-' and 0 < bin(int(t[31], 16)).count('1') <= 2


def span_class(t):
    """For a moment where one or two pitch classes sound: what let the chord stand over its span (`allowances`)."""
    notes, changes, triads = t[21], t[22], t[24]
    if t[25].startswith('ruled@'):
        return 'thin:span-ruled-on-rehearing'
    if changes not in ('-', ''):
        return 'thin:span-held-over-another-chord'
    if any(x.split(':')[0] in ('struck-earlier', 'other') for x in triads.split(',')):
        return 'thin:span-another-triad-sounds'
    if notes not in ('-', ''):
        kinds = []
        for tok in notes.split(','):
            name = tok.rsplit(':', 1)[0]
            why = name.split('.')[0]
            base = why.split('+')[0].rstrip('?')
            kinds.append('appoggiatura-after-rest' if base.startswith('appoggiatura-after-rest') else base)
        worst = min(kinds, key=lambda k: SPAN_ORDER.index(k) if k in SPAN_ORDER else 99)
        bass = any('.bass' in tok for tok in notes.split(','))
        return 'thin:span-notes-outside' + (':bass' if bass else '')
    return 'thin:span-only-members'


def classify(t):
    """Returns (class, detail) for a trace line split on tabs."""
    source, atm = t[4], t[28]
    if source in ('open.dominant', 'open.parallel_mode'):
        return 'answer:' + source[5:], ''
    if atm == '-' or atm.count(';') != 2:
        return 'no-segment', ''
    notes, change, triad = atm.split(';')
    pcs = int(t[31], 16) if t[31] != '-' else 0
    if pcs == 0:
        return 'silence', ''
    if change != '-':
        return 'kept:' + change, notes
    toks = [] if notes == '-' else notes.split(',')
    if toks:
        exact = t[3].split('|')[1].split()
        if triad in ('struck-earlier', 'other') or (triad == 'seventh' and exact[2] in ('M', 'm', 'd', 'a')):
            # A whole triad sounds whose note outside a triad read is only its seventh: it is still another triad.
            return 'other-triad-sounds', triad
        classes = [note_class(x) for x in toks]
        worst = min(classes, key=lambda c: NOTE_ORDER.index(c) if c in NOTE_ORDER else 99)
        return 'excused:' + worst, notes
    # every note sounding is a member
    root, members = chord_members(t[3])
    heard = members_heard(t)
    if triad in ('within-chord', 'seventh'):
        return 'members:upper-triad', triad
    if members is not None and not heard >> root & 1:
        return 'members:root-later', ''
    if members is not None and members & ~heard:
        return 'members:other-later', ''
    if not pcs >> root & 1:
        return 'members:root-silent-now', ''
    if members is not None and members & ~pcs:
        return 'members:incomplete-now', ''
    return 'members:whole', ''


TEMPLATES = {'M': (0, 4, 7), 'm': (0, 3, 7), 'd': (0, 3, 6), 'a': (0, 4, 8), 'Mm7': (0, 4, 7, 10),
             'mm7': (0, 3, 7, 10), 'MM7': (0, 4, 7, 11), 'dm7': (0, 3, 6, 10), 'dd7': (0, 3, 6, 9),
             'mM7': (0, 3, 7, 11)}


def chord_members(reading):
    """The root's pitch class and the members' pitch-class set (None for augmented sixths)."""
    exact = reading.split('|')[1].split()
    root = pc(exact[1])
    template = TEMPLATES.get(exact[2])
    if template is None:
        return root, None
    return root, sum(1 << (root + i) % 12 for i in template)


def members_heard(t):
    kind = t[9]
    return int(kind.split(':')[1], 16) if kind.count(':') >= 3 else 0


def features(t):
    """The allowances and steps a label rests on at its moment, not exclusive."""
    f = set()
    atm = t[28]
    if atm.count(';') == 2:
        notes, change, triad = atm.split(';')
        for tok in ([] if notes == '-' else notes.split(',')):
            f.add('note:' + note_class(tok))
            why = tok.rpartition(':')[0].split('.')[0]
            if why.endswith('?'):
                f.add('resolution-pending')
            if '+to-nct' in why:
                f.add('resolves-to-nct')
            if '+leap-back' in why:
                f.add('leap-back')
        if change != '-':
            f.add('kept:' + change)
        is_triad = t[3].split('|')[1].split()[2] in ('M', 'm', 'd', 'a')
        if change == '-' and (triad in ('struck-earlier', 'other') or (triad == 'seventh' and is_triad)):
            f.add('other-triad-sounds:' + triad)
    if 'chord.propose_resolution' in t[20] and 'chord.propose_templates' not in t[20]:
        f.add('proposed-only-by-resolution')
    if t[27][:1] == '1':
        f.add('opening-unsettled')
    f.add('kind:' + t[9].split(':')[0])
    f.add('source:' + t[4])
    return f


def family(cls):
    if cls.startswith('thin:'):
        return 'one or two pitch classes sound: ' + cls[5:]
    if cls.startswith('kept:from-start'):
        return 'begins where the notes state another chord'
    if cls.startswith('kept:') or cls == 'other-triad-sounds':
        return 'held on while the notes state another chord'
    if cls.startswith('members:'):
        return 'only its members sound (a chord over part of the notes)'
    if cls == 'excused:bass-by-step':
        return 'bass outside it, struck by step'
    if cls.startswith('excused:'):
        return 'other notes outside it excused'
    if cls.startswith('answer:'):
        return 'another answer added by the offering'
    return cls


def chord_key(reading):
    exact = reading.split('|')[1].split()
    return (pc(exact[1]), exact[2], exact[3])


def main():
    d = sys.argv[1]
    sample = None
    if '--sample' in sys.argv:
        i = sys.argv.index('--sample')
        sample = (int(sys.argv[i + 1]), int(sys.argv[i + 2]))
    by_label = collections.Counter()
    by_chord = collections.Counter()
    by_label_nc = collections.Counter()
    by_chord_nc = collections.Counter()
    partial = collections.Counter()
    feat_all, feat_wrong = collections.Counter(), collections.Counter()
    thin_members = collections.Counter()
    frames = frames_nc = 0
    labels_all = 0
    pool = []
    for name in sorted(os.listdir(d)):
        if not name.endswith('.tsv') or name.endswith('.layer.tsv'):
            continue
        groups = collections.OrderedDict()
        for line in open(os.path.join(d, name)):
            t = line.rstrip('\n').split('\t')
            groups.setdefault(t[0], []).append(t)
        for frame, rows in groups.items():
            nc = rows[0][30] == '1'
            frames += 1
            frames_nc += nc
            labels_all += len(rows)
            seen = {}
            for t in rows:
                if not nc:
                    for x in features(t):
                        feat_all[x] += 1
                        feat_wrong[x] += t[5][2] in 'tu'
                if t[5][2] not in 'tu':
                    continue
                cls, detail = classify(t)
                (by_label_nc if nc else by_label)[cls] += 1
                if is_thin(t):
                    partial[(nc, cls)] += 1
                    if cls.startswith('members:') and not nc:
                        thin_members[span_class(t)] += 1
                key = chord_key(t[3])
                if key not in seen:
                    seen[key] = cls
                    (by_chord_nc if nc else by_chord)[cls] += 1
                pool.append((name[:-4], frame, t[29], t[3], t[4], t[5], cls, detail, t[9], t[11], t[28], int(nc)))
    out = []
    w = out.append
    w(f'labelled frames {frames} (notes state no chord: {frames_nc}); labels {labels_all / frames:.2f}/moment')
    for title, lab, ch, n in (('chord stated', by_label, by_chord, frames - frames_nc),
                              ('no chord stated', by_label_nc, by_chord_nc, frames_nc)):
        tl, tc = sum(lab.values()), sum(ch.values())
        w(f'\n## {title}: {n} moments, wrong-chord labels {tl / max(n, 1):.2f}/moment, distinct chords over a bass {tc / max(n, 1):.2f}/moment')
        w(f'all {"":36s} {100:8.1f} {tl / n:8.2f} {100:8.1f} {tc / n:8.2f} {100 * sum(v for k, v in partial.items() if k[0] == (lab is by_label_nc)) / tl:8.0f}')
        w(f'{"class":40s} {"labels%":>8s} {"/moment":>8s} {"chords%":>8s} {"/moment":>8s} {"%thin":>8s}')
        for cls, c in sorted(lab.items(), key=lambda x: -x[1]):
            w(f'{cls:40s} {100 * c / tl:8.1f} {c / n:8.2f} {100 * ch[cls] / max(tc, 1):8.1f} {ch[cls] / n:8.2f} {100 * partial[(lab is by_label_nc, cls)] / c:8.0f}')
    tl = sum(by_label.values())
    w('\n## allowances at the moment (chord stated; not exclusive): share of wrong-chord labels resting on it, '
      'and of the labels resting on it, the share wrong')
    for x, c in sorted(feat_wrong.items(), key=lambda x: -x[1]):
        w(f'{x:45s} {100 * c / tl:6.1f}% of wrong   {100 * c / feat_all[x]:5.1f}% wrong of {feat_all[x]}')
    w('\n## only members sound at a thin moment (1-2 pitch classes): what let the chord stand over its span')
    tm = sum(thin_members.values())
    for k, c in thin_members.most_common():
        w(f'{k:45s} {100 * c / tm:6.1f}% ({100 * c / tl:4.1f}% of wrong)')
    w('\n## families (chord stated): labels% / chords%')
    fam = collections.Counter(); famc = collections.Counter()
    for cls, c in by_label.items():
        fam[family(cls)] += c
        famc[family(cls)] += by_chord[cls]
    tc = sum(by_chord.values())
    for f, c in fam.most_common():
        w(f'{f:45s} {100 * c / tl:6.1f} {100 * famc[f] / tc:6.1f}')
    print('\n'.join(out))
    if sample:
        n, seed = sample
        rng = random.Random(seed)
        stated = [x for x in pool if not x[-1]]
        with open(sys.argv[sys.argv.index('--sample') + 3], 'w') as f:
            for x in rng.sample(stated, n):
                f.write('\t'.join(map(str, x)) + '\n')


main()

"""Counts what became of the passages, over all of them and by group. A part kept aside is only ever shown through these
counts, so nothing here holds the name of a passage, a piece or a place."""

import collections
import random

from lib import keys_beneath
from lib.beneath import SILENT, VERDICTS, is_said
from lib.standing import FIRST, LOWER, NAMELESS, STATUSES

DRAWS = 2000
FEWEST_ASIDE = 5  # Fewer passages than this could tell which they are.


def passage_status(passage, with_beneath=False):
    """Returns reached, partly, missed or no name, by the moments of which the collector was sure, or by all where there
    is none. A moment that harmo has no name for isn't reached, but only where all are so is the passage called that.
    `with_beneath` counts a moment as reached, too, where harmo says that the author's main chord goes on beneath."""
    statuses = [
        FIRST if with_beneath and is_said(moment) else moment["end"]["author"]["status"]
        for moment in _counted(passage)
    ]
    firsts = [status == FIRST for status in statuses]
    if set(statuses) == {NAMELESS}:
        return NAMELESS
    return "reached" if all(firsts) else "partly" if any(firsts) else "missed"


def _counted(passage):
    return [moment for moment in passage["moments"] if moment["sure"]] or passage["moments"]


def is_sure(passage):
    return any(moment["sure"] for moment in passage["moments"])


def totals(results, fewest=1):
    """Returns every count of the report. Groups with fewer than `fewest` passages are left out."""
    judged = [result for result in results if "error" not in result]
    sure = [passage for passage in judged if is_sure(passage)]
    return {
        "failed": len(results) - len(judged),
        "pieces": len({passage["piece_key"] for passage in judged}),
        "all": _without_rare(tally(sure), sure, fewest),
        "intervals": intervals(sure),
        "not sure": _enough(_unsure(judged), fewest),
        "stopped at": _named(_stops(sure), fewest),
        "groups": {name: _named(group(sure, of), fewest) for name, of in GROUPS.items()},
        "reasons": _reasons(sure, fewest),
        "reconsiders": _reconsiders(judged, fewest),
    }


def tally(passages):
    """Counts passages by status and moments by where the author's reading stands, with the whole piece heard."""
    statuses = collections.Counter(passage_status(passage) for passage in passages)
    moments = [moment for passage in passages for moment in _counted(passage)]
    return {
        "passages": {
            "all": len(passages),
            **{name: statuses[name] for name in ("reached", "partly", "missed", NAMELESS)},
        },
        "moments": {
            **_places(moments, lambda moment: moment["end"]["author"]),
            "shared": sum(moment["end"]["author"].get("shared", False) for moment in moments),
        },
        "no name, by notes": _places(moments, lambda moment: moment["end"]["author"].get("by notes")),
        "nearest": dict(collections.Counter(moment["instead"]["nearest"] for moment in _missed(moments))),
        "two bars on": _places(moments, lambda moment: moment["two_bars"]["author"]),
        "chord alone": _places(moments, lambda moment: moment["end"].get("chord")),
        "key alone": _places(moments, lambda moment: moment["end"].get("key")),
        "also accepted": _places(_entries(moments, "others"), lambda entry: entry),
        "decorating chord": _places(
            _entries([m for m in moments if m["decorates"]], "others"), lambda entry: entry
        ),
        "argued against": {
            **_places(_entries(moments, "argued"), lambda entry: entry),
            "above": sum(entry["above"] > 0.5 for entry in _entries(moments, "argued")),
        },
        "beneath": _beneath(passages),
        "key beneath": _key_beneath(moments),
    }


def _beneath(passages):
    """Counts what harmo says goes on beneath the chords that authors hear as decorating another, and how often it says
    so of a chord that the author names without a word of that."""
    moments = [moment for passage in passages for moment in _counted(passage)]
    decorating = [moment for moment in moments if moment["decorates"]]
    others = [moment for moment in moments if not moment["decorates"] and moment["asks"] == "reading"]
    verdicts = collections.Counter(moment["beneath"]["verdict"] for moment in decorating)
    reached = sum(passage_status(passage, with_beneath=True) == "reached" for passage in passages)
    firsts = sum(is_said(moment) or moment["end"]["author"]["status"] == FIRST for moment in moments)
    return {
        "all": len(decorating),
        **{verdict: verdicts[verdict] for verdict in VERDICTS},
        "others": len(others),
        "others said to decorate": sum(moment["beneath"]["verdict"] != SILENT for moment in others),
        "others demoted": sum(moment["beneath"]["demotes"] for moment in others),
        "passages reached with it": reached,
        "moments reached with it": firsts,
    }


def _key_beneath(moments):
    """Counts what harmo says of a home key beneath, where its first readings differ from the author and where they don't."""
    asked = [moment for moment in moments if moment["asks"] != "chord"]
    parted = {True: [], False: []}
    for moment in asked:
        parted[moment["end"]["author"]["status"] == FIRST].append(moment["key_beneath"]["verdict"])
    return {
        name: {
            "all": len(verdicts),
            **{verdict: verdicts.count(verdict) for verdict in keys_beneath.VERDICTS},
        }
        for name, verdicts in (("author first", parted[True]), ("author not first", parted[False]))
    }


def _missed(moments):
    """Returns the moments where harmo ranks another reading first, but for those where only the key is asked."""
    return [moment for moment in moments if moment.get("instead", {}).get("nearest")]


def _without_rare(found, passages, fewest):
    """Empties the counts of readings beside the author's where fewer than `fewest` passages have any."""
    holders = {
        "also accepted": [p for p in passages if _entries(_counted(p), "others")],
        "decorating chord": [p for p in passages if any(moment["decorates"] for moment in _counted(p))],
        "beneath": [p for p in passages if any(moment["decorates"] for moment in _counted(p))],
        "key beneath": [
            p
            for p in passages
            if any(m["key_beneath"]["verdict"] != keys_beneath.SILENT for m in _counted(p))
        ],
        "argued against": [p for p in passages if _entries(_counted(p), "argued")],
        "no name, by notes": [
            p for p in passages if any("by notes" in m["end"]["author"] for m in _counted(p))
        ],
    }
    rare = [name for name, members in holders.items() if len(members) < fewest]
    missed = [p for p in passages if _missed(_counted(p))]
    nearest = found["nearest"] if len(missed) >= fewest else {}
    return {**found, "nearest": nearest, **{name: dict.fromkeys(found[name], 0) for name in rare}}


def _entries(moments, name):
    return [entry for moment in moments for entry in moment["end"][name]]


def _places(entries, of):
    found = [of(entry) for entry in entries if of(entry)]
    counts = collections.Counter(standing["status"] for standing in found)
    return {"all": len(found), **{status: counts[status] for status in STATUSES}}


def _unsure(passages):
    """Returns the passages with only their moments marked as not sure."""
    kept = [{**p, "moments": [moment for moment in p["moments"] if not moment["sure"]]} for p in passages]
    return [passage for passage in kept if passage["moments"]]


def _enough(passages, fewest):
    return _without_rare(tally(passages), passages, fewest) if len(passages) >= max(fewest, 1) else None


GROUPS = {
    "kind of passage": lambda passage: passage["kinds"],
    "author": lambda passage: [
        passage["source"] if passage["from"] == "print" else "analysts' notes in corpora"
    ],
    "pattern": lambda passage: [passage["pattern"]] if passage.get("pattern") else [],
    "part of the benchmark": lambda passage: [passage["part"]],
    "print or corpus notes": lambda passage: [passage["from"]],
    "seen before": lambda passage: [
        {True: "seen before", False: "new"}.get(passage["seen_before"], "not recorded")
    ],
}


def group(passages, names_of):
    found = collections.defaultdict(list)
    for passage in passages:
        for name in names_of(passage):
            found[name].append(passage)
    return found


def names_shown(holders, fewest):
    """Returns the names of the groups that may be shown, given the passages of each. Where the groups left out hold fewer
    than `fewest` passages in all, the smallest of the others goes too, since the total less the rest would tell them."""
    shown = sorted(
        (name for name in holders if len(holders[name]) >= fewest), key=lambda name: -len(holders[name])
    )
    while shown and 0 < len({id for name in holders if name not in shown for id in holders[name]}) < fewest:
        shown.pop()
    return set(shown)


def _named(groups, fewest):
    shown = names_shown(
        {name: {passage["id"] for passage in members} for name, members in groups.items()}, fewest
    )
    kept = {
        name: _without_rare(tally(members), members, fewest)
        for name, members in groups.items()
        if name in shown
    }
    return dict(sorted(kept.items(), key=lambda item: (-item[1]["passages"]["all"], item[0])))


def _stops(passages):
    """Groups the moments whose reading isn't offered by the step and rule that stopped it, with their passages."""
    found = collections.defaultdict(list)
    for passage in passages:
        for name, moments in _by_stop(passage).items():
            found[name].append({**passage, "moments": moments})
    return found


def _by_stop(passage):
    found = collections.defaultdict(list)
    for moment in _counted(passage):
        stop = moment["end"]["author"].get("stopped")
        if stop:
            found[f"{stop['step']}: {stop['rule'] or stop['short']}"].append(moment)
    return found


def _reasons(passages, fewest):
    """Counts the reasons of the moments reached, by kind, and what readers of the sheets answered."""
    verdicts, holders = collections.defaultdict(collections.Counter), collections.defaultdict(set)
    answers = collections.Counter()
    for passage in passages:
        for moment in _counted(passage):
            answers.update([moment["judged"]] if moment.get("judged") else [])
            for reason in moment["reasons"]:
                verdicts[reason["kind"]][reason["verdict"]] += 1
                holders[reason["kind"]].add(passage["id"])
    shown = names_shown(holders, fewest)
    kinds = {kind: dict(counts) for kind, counts in verdicts.items() if kind in shown}
    everything = sum(verdicts.values(), collections.Counter())
    ordered = dict(sorted(kinds.items(), key=lambda item: (-sum(item[1].values()), item[0])))
    return {"all": dict(everything), "kinds": ordered, "judged": dict(answers)}


def _reconsiders(passages, fewest):
    holders = [passage for passage in passages if passage["reconsiders"]]
    found = [entry for passage in holders for entry in passage["reconsiders"]]
    if len(holders) < fewest or not found:
        return None
    outcomes = collections.Counter(entry["outcome"] for entry in found)
    later = sorted(entry["later"] for entry in found if entry["outcome"] == "moved as the author")
    because = collections.Counter(entry["because"]["verdict"] for entry in found if entry.get("because"))
    return {
        "all": len(found),
        "outcomes": dict(outcomes.most_common()),
        "later": later,
        "because": dict(because),
    }


def intervals(passages, seed=1):
    """Returns 95% intervals of the main shares, by drawing the pieces again with replacement."""
    by_piece = list(group(passages, lambda passage: [passage["piece_key"]]).values())
    if len(by_piece) < 2:
        return {}
    counts = [[_counts(passage) for passage in piece] for piece in by_piece]
    summed = [[sum(column) for column in zip(*piece, strict=True)] for piece in counts]
    rng = random.Random(seed)
    draws = [
        [sum(column) for column in zip(*rng.choices(summed, k=len(summed)), strict=True)]
        for _ in range(DRAWS)
    ]
    return {
        "reached": _middle([reached / passages for passages, reached, *_ in draws]),
        FIRST: _middle([first / moments for _, _, moments, first, _ in draws]),
        "offered": _middle([offered / moments for _, _, moments, _, offered in draws]),
    }


def _counts(passage):
    statuses = [moment["end"]["author"]["status"] for moment in _counted(passage)]
    reached = passage_status(passage) == "reached"
    return 1, reached, len(statuses), statuses.count(FIRST), statuses.count(FIRST) + statuses.count(LOWER)


def _middle(shares):
    ordered = sorted(shares)
    return [ordered[int(0.025 * len(ordered))], ordered[int(0.975 * len(ordered)) - 1]]

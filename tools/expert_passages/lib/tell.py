"""Writes the counts of a run as lines of text, none longer than 100 characters."""

from lib import keys_beneath
from lib.beneath import ANOTHER, AS_AUTHOR, SILENT
from lib.nearest import KINDS
from lib.standing import ABSENT, FIRST, LOWER, NAMELESS, STATUSES
from lib.totals import passage_status

WIDTH = 100


def tell_totals(run):
    totals = run["totals"]
    lines = [f"{run['set']} set, harmo {run['binary']}, {run['made']}", ""]
    if totals["failed"]:
        lines += [f"{totals['failed']} passages could not be judged.", ""]
    lines += _overall(totals) + _stopped(totals["stopped at"])
    for name, groups in totals["groups"].items():
        lines += _groups(*(_patterns(groups) if name == "pattern" else (f"By {name}", groups)))
    lines += _reasons(totals["reasons"]) + _reconsiders(totals["reconsiders"])
    if totals["not sure"]:
        lines += [
            "Moments of which the collector was not sure, counted nowhere above but in reconsiderations"
        ]
        lines += _standings([("author's reading", totals["not sure"]["moments"])])
    return "\n".join(line[:WIDTH] for line in lines)


def tell_places(run):
    """Lists every moment of a run with where the author's reading stands."""
    return "\n".join(_places(run))


def _places(run):
    for passage in run.get("passages", []):
        if "error" in passage:
            continue
        yield f"{passage['id']}: {passage_status(passage)}"
        for moment in passage["moments"]:
            yield f"  {moment['at']:>7}  {' or '.join(moment['author'])}: {_told(moment['end']['author'])}"
            if moment["beneath"]["says"]:
                yield f"{'':11}harmo, beside its readings: {moment['beneath']['says']}"
            if moment["key_beneath"]["says"]:
                yield f"{'':11}harmo, of the key: {moment['key_beneath']['says']} ({moment['key_beneath']['verdict']})"
            if "instead" in moment:
                yield f"{'':11}harmo first: {' or '.join(moment['instead']['first'])}{_near(moment)}"
        for anew in passage["reconsiders"]:
            yield f"  {anew['at']:>7}  {anew['first'] or 'uncertain'}, then {anew['then']} by {anew['once']}: {anew['outcome']}"


def _near(moment):
    nearest = moment["instead"]["nearest"]
    return f" ({nearest})" if nearest else ""


def _told(standing):
    if standing["status"] == NAMELESS:
        by_notes = f"; by its notes, {_told(standing['by notes'])}" if "by notes" in standing else ""
        return f"harmo has no name for it{by_notes}"
    if "stopped" in standing:
        return f"not offered ({standing['stopped']['step']}: {standing['stopped']['short']})"
    shared = ", shared" if standing.get("shared") else ""
    share = "" if standing["offered"] == 1 else f", for {100 * standing['offered']:.0f}% of the time"
    return f"rank {standing['rank']}{shared}{share}"


def _overall(totals):
    found, spread = totals["all"], totals["intervals"]
    passages = found["passages"]
    lines = [
        f"{passages['all']} passages on {totals['pieces']} pieces, {found['moments']['all']} moments",
        f"  reached   {_share(passages, 'reached')}{_interval(spread, 'reached')}",
        f"  partly    {_share(passages, 'partly')}",
        f"  missed    {_share(passages, 'missed')}",
        f"  no name   {_share(passages, NAMELESS)}  (harmo's notation has none for the author's readings)",
        "",
        "Where the readings stand, by moments",
    ]
    names = [
        "moments",
        "two bars on",
        "no name, by notes",
        "chord alone",
        "key alone",
        "also accepted",
        "decorating chord",
        "argued against",
    ]
    titles = {
        "moments": "author's reading",
        "two bars on": "  the same, two bars on",
        "no name, by notes": "  no name, by its notes",
    }
    lines += _standings([(titles.get(name, name), found[name]) for name in names])
    if spread:
        lines += [
            f"  author's reading first{_interval(spread, FIRST)}, offered{_interval(spread, 'offered')}"
        ]
    if found["moments"][FIRST]:
        shared, first = found["moments"]["shared"], found["moments"][FIRST]
        lines += [
            f"  of those first, sharing the rank with another reading: {shared} ({100 * shared / first:.0f}%)"
        ]
    if found["argued against"]["all"]:
        lines += [f"  argued against and yet above the author's: {found['argued against']['above']}"]
    return [*lines, "", *_beneath(found), *_key_beneath(found), *_nearest(found["nearest"])]


def _beneath(found):
    counts = found["beneath"]
    if not counts["all"]:
        return []
    passages, moments = found["passages"]["all"], found["moments"]["all"]
    return [
        "The chord that goes on beneath, which harmo says beside its readings",
        f"  at the {counts['all']} moments where the author hears the chord as decorating another, harmo says it",
        f"    as the author {_share(counts, AS_AUTHOR)}, of another chord {_share(counts, ANOTHER)}, not at all {_share(counts, SILENT)}",
        (
            f"  at the {counts['others']} other moments with a chord, harmo says it at {counts['others said to decorate']},"
            f" at {counts['others demoted']} of them of the chord the author names"
        ),
        (
            f"  with it, harmo comes to the author at {counts['moments reached with it']} of {moments} moments and all through "
            f"{counts['passages reached with it']} of {passages} passages"
        ),
        "",
    ]


def _key_beneath(found):
    if not all(found["key beneath"].values()):
        return []
    lines = ["The home key that goes on beneath, which harmo says beside its readings"]
    for name, counts in found["key beneath"].items():
        said = ", ".join(f"{verdict} {counts[verdict]}" for verdict in keys_beneath.VERDICTS)
        lines.append(f"  {name} ({counts['all']} moments): {said}")
    return [*lines, ""]


def _nearest(counts):
    if not counts:
        return []
    everything = sum(counts.values())
    lines = [
        f"What harmo ranks first instead, at {everything} moments, but for those where only a key is asked"
    ]
    lines += [f"  {counts[k]:>4} {100 * counts[k] / everything:>4.0f}%  {k}" for k in KINDS if k in counts]
    return [*lines, ""]


def _standings(rows):
    lines = [f"  {'':26}{'all':>5} {'first':>11} {'lower':>11} {'not offered':>12} {'no name':>10}"]
    for name, counts in rows:
        if counts["all"]:
            widths = zip(STATUSES, (11, 11, 12, 10), strict=True)
            cells = "".join(f" {_share(counts, status):>{width}}" for status, width in widths)
            lines.append(f"  {name:26}{counts['all']:>5}{cells}")
    return lines


def _stopped(stops):
    if not stops:
        return []
    lines = ["What stopped the author's reading, where it is not offered"]
    lines += [f"  {tally['moments']['all']:>4}  {name}" for name, tally in stops.items()]
    return [*lines, ""]


def _patterns(groups):
    """Leaves out the many patterns of one or two passages, which `report.py --places` shows passage by passage."""
    shown = {name: tally for name, tally in groups.items() if tally["passages"]["all"] >= 3}
    return f"By pattern, those with 3 passages or more ({len(shown)} of {len(groups)})", shown


def _groups(title, groups):
    if not groups:
        return []
    lines = [
        title,
        f"  {'':44}{'passages':>8} {'reached':>8} {'partly':>7} | {'moments':>7} {'first':>6} {'lower':>6} {'not':>5} {'no name':>8}",
    ]
    for name, tally in groups.items():
        passages, moments = tally["passages"], tally["moments"]
        lines.append(
            f"  {name[:43]:44}{passages['all']:>8} {passages['reached']:>8} {passages['partly']:>7} | "
            f"{moments['all']:>7} {moments[FIRST]:>6} {moments[LOWER]:>6} {moments[ABSENT]:>5} {moments[NAMELESS]:>8}"
        )
    return [*lines, ""]


def _reasons(reasons):
    if not reasons["all"]:
        return []
    lines = ["Reasons, at the moments reached (by the names of harmo's rules, so only a rough sign)"]
    lines.append(f"  {'':34}{'given':>7} {'not given':>10} {'cannot tell':>12}")
    for kind, counts in [("all", reasons["all"]), *reasons["kinds"].items()]:
        cells = [counts.get(verdict, 0) for verdict in ("given", "not given", "can't tell")]
        lines.append(f"  {kind[:33]:34}{cells[0]:>7} {cells[1]:>10} {cells[2]:>12}")
    if reasons["judged"]:
        answers = ", ".join(f"{answer} {count}" for answer, count in sorted(reasons["judged"].items()))
        lines.append(f"  Judged by readers of the sheets, by moments: {answers}")
    return [*lines, ""]


def _reconsiders(found):
    if not found:
        return []
    lines = [f"Reconsiderations: {found['all']}"]
    lines += [f"  {count:>4}  {outcome}" for outcome, count in found["outcomes"].items()]
    if found["later"]:
        middle = found["later"][len(found["later"]) // 2]
        lines.append(
            f"  moved as the author: {middle:g} quarter notes later (median), {found['later'][-1]:g} at most"
        )
    if found["because"]:
        lines.append(
            "  the author's reason: "
            + ", ".join(f"{name} {count}" for name, count in found["because"].items())
        )
    return [*lines, ""]


def _share(counts, name):
    return f"{counts[name]} ({100 * counts[name] / counts['all']:.0f}%)" if counts["all"] else "0"


def _interval(spread, name):
    return f" [{100 * spread[name][0]:.0f} to {100 * spread[name][1]:.0f}%]" if name in spread else ""

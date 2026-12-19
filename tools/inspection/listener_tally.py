"""Counts the kinds of context that the judges of the listener sample (tools/inspection/listener/) named.

usage: python3 tools/inspection/listener_tally.py SAMPLE.json JUDGMENTS_DIR

For each kind it gives the places where it is the primary kind and where it is named at all, overall and
by stratum, with each count's share of the sample. It then estimates how much of the music each kind
decides a failure in: each failure stratum's share of the labelled music, times the kind's share of
that stratum's places, summed over the four failure strata (which do not overlap). The random places
are counted apart.
"""

import collections
import json
import pathlib
import sys

FAILURES = ("none", "order", "held-low", "dropped")


def load(sample_path, judgments_dir):
    sample = json.loads(pathlib.Path(sample_path).read_text())
    strata = {place["name"]: place["stratum"] for place in sample["places"]}
    paths = sorted(pathlib.Path(judgments_dir).glob("*.json"))
    judged = [judgment for path in paths for judgment in json.loads(path.read_text())]
    return sample, strata, judged


def counts_by_stratum(judged, strata, kinds_of):
    """Returns, for each stratum, a counter of kinds over its places."""
    found = collections.defaultdict(collections.Counter)
    for judgment in judged:
        for kind in kinds_of(judgment):
            found[strata[judgment["name"]]][kind] += 1
    return found


def music_share(found, sizes, places, total):
    """Estimates, for each kind, the share of the labelled music where it decides a failure."""
    shares = collections.Counter()
    for stratum in FAILURES:
        for kind, count in found[stratum].items():
            shares[kind] += sizes[stratum] / total * count / places[stratum]
    return shares


def print_table(title, found, places, shares):
    print(f"\n{title}")
    every = {kind for counter in found.values() for kind in counter}
    kinds = sorted(every, key=lambda kind: -sum(counter[kind] for counter in found.values()))
    columns = "".join(f"{stratum:>10}" for stratum in FAILURES + ("random",))
    print(f"{'kind':<16}{'all':>5}{'share':>7}{columns}  music")
    judged = sum(places.values())
    for kind in kinds:
        total = sum(found[s][kind] for s in found)
        row = "".join(f"{found[s][kind]:>4}/{places[s]:<5}" for s in FAILURES + ("random",))
        print(f"{kind:<16}{total:>5}{total / judged:>7.0%}{row}  {shares[kind]:.1%}")


def main():
    sample, strata, judged = load(*sys.argv[1:3])
    sizes = sample["frames"]
    total = sizes["random"]
    places = collections.Counter(strata[j["name"]] for j in judged)
    covered = sum(sizes[s] for s in FAILURES) / total
    print(f"{len(judged)} places judged; the failure strata cover {covered:.1%} of the music")
    primary = counts_by_stratum(judged, strata, lambda j: [j["primary"]])
    print_table("Primary kind", primary, places, music_share(primary, sizes, places, total))
    named = counts_by_stratum(judged, strata, lambda j: {j["primary"], *j.get("secondary", [])})
    print_table("Named at all", named, places, music_share(named, sizes, places, total))
    fixes = collections.Counter((j["primary"], j.get("would_fix")) for j in judged)
    print("\nWould the context fix it, by primary kind:")
    for (kind, fix), count in sorted(fixes.items(), key=str):
        print(f"  {kind:<16}{fix!s:<8}{count}")


if __name__ == "__main__":
    main()

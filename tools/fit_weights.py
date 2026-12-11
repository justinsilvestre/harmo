# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Fits the rule weights together by a structured perceptron, judged on held-out pieces.

See docs/commands.md for usage. Subcommands:
- folds: splits `tune` into five folds by piece, deterministically, balanced across corpora.
- fit: fits weights on the pieces of the given folds and writes them as a weights file for `--weights`.
- pool: pools the held-out bench runs of a cross-fit and prints the change against a base run
  with paired bootstrap intervals over pieces, as `bench --compare` computes them.

Each weight is fitted as a factor on its current value, w = w0 * exp(t), so it keeps the sign
of its rule's cited direction; rules switched off (weight 0) stay off.

Usage:
  uv run tools/fit_weights.py folds --out DIR
  uv run tools/fit_weights.py fit --train DIR/fold1.txt ... --variant expert|hope|hope-fear --out W.json
  uv run tools/fit_weights.py pool --base BASE.json RUN.json...
"""

import argparse
import hashlib
import json
import math
import random
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HARMO = "./target/release/harmo"
FOLDS = 5
# the verdicts of a run's piece records: the categories of `Kind` in crates/harmo-bench/src/practical.rs, by the kind's index
KIND_CATEGORIES = [0, 0, 1, 1] + [2] * 10 + [3] * 4
# the shares that `pool` compares, each read from a piece record as (part, whole)
POOL_COLUMNS = {
    "right at the end": lambda p: (category_counts(p["practical"]["any"])[0], p["practical"]["frames"]),
    "acceptable at the end": lambda p: (
        sum(category_counts(p["practical"]["any"])[:3]),
        p["practical"]["frames"],
    ),
    "acceptable offered": lambda p: (sum(p["offered"]["best"]["whole"][:3]), p["offered"]["frames"]),
}
RESAMPLES = 1000


def main() -> None:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    commands = parser.add_subparsers(dest="command", required=True)
    folds = commands.add_parser("folds")
    folds.add_argument("--out", required=True, type=Path)
    folds.add_argument("--data", default="data", type=Path)
    fit = commands.add_parser("fit")
    fit.add_argument("--train", action="append", required=True, type=Path)
    fit.add_argument("--variant", choices=sorted(VARIANTS), default="hope")
    fit.add_argument("--out", required=True, type=Path)
    fit.add_argument("--log", type=Path)
    pool = commands.add_parser("pool")
    pool.add_argument("--base", required=True, type=Path)
    pool.add_argument("runs", nargs="+", type=Path)
    args = parser.parse_args()
    {"folds": write_folds, "fit": fit_weights, "pool": pool_runs}[args.command](args)


# ---------------------------------------------------------------- folds


def write_folds(args) -> None:
    """Deals the pieces of each `tune` corpus, ordered by a hash of their id, to the folds in turn."""
    manifest = json.loads((args.data / "manifest.json").read_text())
    tune = [p for p in manifest if "tune" in p["sets"]]
    by_corpus: dict[str, list[str]] = {}
    for piece in tune:
        corpus = next((s for s in piece["sets"] if s.startswith("tune-")), "tune")
        by_corpus.setdefault(corpus, []).append(piece["id"])
    folds: list[list[str]] = [[] for _ in range(FOLDS)]
    dealt = 0
    for corpus in sorted(by_corpus):
        for piece in sorted(by_corpus[corpus], key=id_hash):
            folds[dealt % FOLDS].append(piece)
            dealt += 1
    args.out.mkdir(parents=True, exist_ok=True)
    for index, fold in enumerate(folds, start=1):
        (args.out / f"fold{index}.txt").write_text("".join(f"{piece}\n" for piece in sorted(fold)))
        print(f"fold{index}: {len(fold)} pieces")


def id_hash(piece: str) -> str:
    return hashlib.sha1(piece.encode()).hexdigest()


# ---------------------------------------------------------------- fit

# A perceptron's loss falls as every weight shrinks together, since a path's score scales with them,
# so one rule is held at its weight to fix the scale. Compatibility, the evidence of the notes for a chord,
# is the rule every reading rests on.
ANCHOR = "chord.compatibility"

# The variants. Each compares, piece by piece, a path that reads more as the expert does with one that
# reads less so, both found by the search with the oracle's `full` mode at a weight per slice
# (see `probe-fit`), and moves each log factor by the difference of the rule's totals along them:
# - expert: the best path that reads as the expert wherever the rules can (oracle weight 100)
#   against the reading ranked first at the end. This was fixed first; it failed,
#   and the other two were fixed after it.
# - hope: the best path once each slice read as the expert reads it earns HOPE ("hope" path)
#   against the reading ranked first at the end, a local update in the manner of Liang et al. (2006) and Chiang (2012).
# - hope-fear: the hope path against the best path once each slice read as the expert reads it
#   costs HOPE ("fear" path), so that the expert's reading must win by a margin (Chiang 2012).
# Each step is the gradient over its root mean square across rules, times STEP over the square root
# of the step's number; the fitted factors are the mean over the steps.
HOPE = 0.03
VARIANTS = {
    "expert": {"oracle": 100.0, "cost": None},
    "hope": {"oracle": HOPE, "cost": None},
    "hope-fear": {"oracle": HOPE, "cost": HOPE},
}
STEP = 0.1
EPOCHS = 3
BATCHES = 4
SEED = 1


def fit_weights(args) -> None:
    variant = VARIANTS[args.variant]
    current = current_weights()
    pieces = sorted(
        {line.strip() for path in args.train for line in path.read_text().splitlines() if line.strip()}
    )
    log = args.log.open("w") if args.log else None
    factors: dict[str, float] = {rule: 0.0 for rule in current}
    summed: dict[str, float] = {rule: 0.0 for rule in current}
    steps = 0
    rng = random.Random(SEED)
    for epoch in range(EPOCHS):
        order = pieces[:]
        rng.shuffle(order)
        for batch_index in range(BATCHES):
            batch = order[batch_index::BATCHES]
            weights = weights_of(current, factors)
            records = probe(batch, weights, variant)
            gradient, summary = gradient_of(records, current, variant["cost"] is None)
            gradient[ANCHOR] = 0.0
            scale = math.sqrt(sum(g * g for g in gradient.values()) / len(gradient)) or 1.0
            steps += 1
            for rule, factor in factors.items():
                factors[rule] = factor + STEP / math.sqrt(steps) * gradient.get(rule, 0.0) / scale
                summed[rule] += factors[rule]
            summary.update(epoch=epoch + 1, batch=batch_index + 1)
            print(json.dumps(summary), flush=True)
            if log:
                log.write(json.dumps({**summary, "factors": factors}) + "\n")
    averaged = {rule: summed[rule] / steps for rule in factors}
    fitted = weights_of(current, averaged)
    args.out.write_text(json.dumps(fitted, indent=2, sort_keys=True) + "\n")
    print(f"wrote {args.out}")


def current_weights() -> dict[str, float]:
    """Returns the default weight of every rule that is switched on, from `harmo rules`."""
    text = subprocess.run([HARMO, "rules"], capture_output=True, text=True, check=True).stdout
    pattern = re.compile(r"^(\S+) \[.*\] weight (\S+)$")
    weights = {m[1]: float(m[2]) for m in map(pattern.match, text.splitlines()) if m}
    return {rule: weight for rule, weight in weights.items() if weight != 0}


def weights_of(current: dict[str, float], factors: dict[str, float]) -> dict[str, float]:
    return {rule: current[rule] * math.exp(factors[rule]) for rule in current}


def probe(pieces: list[str], weights: dict[str, float], variant: dict) -> list[dict]:
    """Runs `harmo probe-fit` on the pieces with the weights and returns its records."""
    with tempfile.TemporaryDirectory() as directory:
        piece_file, weight_file = Path(directory) / "pieces.txt", Path(directory) / "weights.json"
        piece_file.write_text("".join(f"{p}\n" for p in pieces))
        weight_file.write_text(json.dumps(weights))
        command = [
            HARMO,
            "probe-fit",
            "--set",
            "tune",
            "--pieces",
            str(piece_file),
            "--weights",
            str(weight_file),
        ]
        command += ["--oracle-weight", str(variant["oracle"])]
        if variant["cost"] is not None:
            command += ["--cost", str(variant["cost"])]
        result = subprocess.run(command, capture_output=True, text=True, check=True)
    return [json.loads(line) for line in result.stdout.splitlines()]


def gradient_of(records: list[dict], current: dict[str, float], violations_only: bool) -> tuple[dict, dict]:
    """Sums each rule's total along the path that reads more as the expert does, less its total along
    the compared path. A rule's weighted total is the derivative of the path's score by the rule's log factor.
    Without a cost, pieces where the first path outscores the reading ranked first at the end are left out:
    there the search lost that path, and the weights are not to blame.
    With a cost, every piece counts, since the compared path wins only once the cost is added."""
    gradient: dict[str, float] = {}
    used = search_errors = 0
    for record in records:
        if violations_only and record["ranked_first"]["score"] < record["expert"]["score"] - 1e-3:
            search_errors += 1
            continue
        used += 1
        for rule in current:
            difference = record["expert"]["rules"].get(rule, 0.0) - record["ranked_first"]["rules"].get(rule, 0.0)
            gradient[rule] = gradient.get(rule, 0.0) + difference
    frames = sum(r["frames"] for r in records)
    summary = {
        "pieces": len(records),
        "used": used,
        "search_errors": search_errors,
        "right": round(100 * sum(r["ranked_first"]["right"] for r in records) / frames, 2),
        "expert_path_right": round(100 * sum(r["expert"]["right"] for r in records) / frames, 2),
    }
    return gradient, summary


# ---------------------------------------------------------------- pool


def pool_runs(args) -> None:
    """Prints the pooled change of the runs against the base, with paired bootstrap intervals over pieces."""
    base = {p["id"]: p for p in json.loads(args.base.read_text())["pieces"]}
    pieces = [p for run in args.runs for p in json.loads(run.read_text())["pieces"] if p["id"] in base]
    rows = [paired_row(p, base[p["id"]]) for p in pieces if p.get("practical", {}).get("frames", 0) > 0]
    rng = random.Random(SEED)
    samples = [pooled_change([rng.choice(rows) for _ in rows]) for _ in range(RESAMPLES)]
    change = pooled_change(rows)
    print(f"{len(rows)} pieces, {sum(r[0] for r in rows):.0f} frames")
    for index, name in enumerate(POOL_COLUMNS):
        column = sorted(s[index] for s in samples)
        low, high = column[int(0.025 * RESAMPLES)], column[int(0.975 * RESAMPLES) - 1]
        print(f"{name:>22} {change[index]:+.2f} [{low:+.2f}, {high:+.2f}]")


def category_counts(kinds: list[int]) -> list[int]:
    counts = [0, 0, 0, 0]
    for kind, frames in enumerate(kinds):
        counts[KIND_CATEGORIES[kind]] += frames
    return counts


def paired_row(piece: dict, old: dict) -> list[float]:
    """The piece's frames, then the change in each share of `POOL_COLUMNS` times those frames."""
    frames = piece["practical"]["frames"]
    changes = []
    for share in POOL_COLUMNS.values():
        (part, whole), (old_part, old_whole) = share(piece), share(old)
        changes.append((part / max(whole, 1) - old_part / max(old_whole, 1)) * frames)
    return [frames] + changes


def pooled_change(rows: list[list[float]]) -> list[float]:
    frames = sum(r[0] for r in rows)
    return [100 * sum(r[i] for r in rows) / frames for i in range(1, len(POOL_COLUMNS) + 1)]


if __name__ == "__main__":
    sys.exit(main())

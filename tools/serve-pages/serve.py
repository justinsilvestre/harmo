"""Serves the viewer page of any corpus piece, building each page on first request.

usage: python3 tools/serve-pages/serve.py [--repo DIR] [--cache DIR] [--port N]

See "serve-pages" in docs/commands.md.
"""

import argparse
import gzip
import html
import json
import os
import pathlib
import shutil
import subprocess
import threading
import time
import urllib.parse
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

ENGINES = {
    "default": [],
    "listener": ["--listener-state", "1", "--offer-by-states", "1"],
}
MAX_BUILDS = 2
CACHE_LIMIT = 2 * 1024**3
VEROVIO_PATH = "/verovio-toolkit-wasm.js"

MULTI_MOVEMENT = {"Quartets": "String Quartet", "Piano_Sonatas": "Piano Sonata", "Orchestral": ""}


def corpus_title(wir_path):
    """The title `harmo view` gives a corpus piece (crates/harmo-cli/src/view/corpus_title.rs)."""
    parts = (wir_path or "").split("/")
    if len(parts) < 2:
        return None
    collection, composer, work = parts[0], parts[1], parts[2:]
    work = [words(part) for part in work if part != "_"]
    if collection in MULTI_MOVEMENT:
        kind = MULTI_MOVEMENT[collection]
        title = ""
        if work:
            *number, movement = work
            movement = roman(int(movement)) if movement.isdigit() else movement
            title = f"{'/'.join(number)}/{movement}"
        work = " ".join(part for part in [kind, title] if part)
    else:
        work = "/".join(work)
    composer = composer.replace("_", " ")
    if "," in composer:
        surname, given = composer.split(",", 1)
        composer = f"{given.strip()} {surname}"
    return f"{composer}: {work}"


def words(part):
    return " ".join(catalogue_number(word) for word in part.split("_"))


def catalogue_number(word):
    for prefix in ["Op", "No", "K"]:
        rest = word[len(prefix) :]
        if word.startswith(prefix) and rest.isdigit():
            return f"{prefix}. {int(rest)}"
    return word


def roman(number):
    written = ""
    for value, numeral in [(40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")]:
        while number >= value:
            written += numeral
            number -= value
    return written


class Pages:
    """The page cache and the builds under way."""

    def __init__(self, repo, cache):
        self.repo = repo
        self.binary = repo / "target/release/harmo"
        self.cache = cache
        self.cache.mkdir(parents=True, exist_ok=True)
        manifest = json.loads((repo / "data/manifest.json").read_text())
        self.pieces = {piece["id"]: piece for piece in manifest}
        self.lock = threading.Lock()
        self.builds = {}  # cache file name -> "building" or the error text of a failed build
        self.pool = ThreadPoolExecutor(max_workers=MAX_BUILDS)

    def page_file(self, piece_id, engine):
        stamp = self.binary.stat().st_mtime_ns
        return self.cache / f"{piece_id}--{engine}--{stamp}.html.gz"

    def get(self, piece_id, engine, retry=False):
        """Returns ("ready", path), ("building", None) or ("failed", error text)."""
        path = self.page_file(piece_id, engine)
        with self.lock:
            state = self.builds.get(path.name)
            if state == "building":
                return "building", None
            if state is not None and not retry:
                return "failed", state
            if path.exists():
                os.utime(path)  # marks it recently used
                return "ready", path
            self.builds[path.name] = "building"
        self.pool.submit(self.build, piece_id, engine, path)
        return "building", None

    def build(self, piece_id, engine, path):
        piece = self.pieces[piece_id]
        partial = self.cache / f"{path.name}.partial.html"
        command = [str(self.binary), "view", f"data/{piece['score']}", "--out", str(partial)]
        command += ["--expert", "--verovio", VEROVIO_PATH, *ENGINES[engine]]
        started = time.monotonic()
        try:
            result = subprocess.run(command, check=False, cwd=self.repo, capture_output=True, text=True)
            if result.returncode == 0 and partial.exists():
                compressed = self.cache / f"{path.name}.partial"
                with partial.open("rb") as source, gzip.open(compressed, "wb", compresslevel=6) as target:
                    shutil.copyfileobj(source, target)
                compressed.replace(path)
                state = None
            else:
                output = (result.stderr + result.stdout).strip()
                state = f"$ {' '.join(command)}\nexit status {result.returncode}\n\n{output}"
        except OSError as error:
            state = f"$ {' '.join(command)}\n\n{error!r}"
        partial.unlink(missing_ok=True)
        outcome = "built" if state is None else "failed"
        print(f"{outcome} {path.name} in {time.monotonic() - started:.1f} s", flush=True)
        with self.lock:
            if state is None:
                self.builds.pop(path.name, None)
            else:
                self.builds[path.name] = state
        self.trim()

    def trim(self):
        """Deletes the least recently used pages until the cache is within its limit."""
        with self.lock:
            files = [(f.stat().st_mtime, f.stat().st_size, f) for f in self.cache.glob("*.html.gz")]
            total = sum(size for _, size, _ in files)
            for _, size, f in sorted(files, key=lambda entry: entry[0]):
                if total <= CACHE_LIMIT:
                    break
                f.unlink(missing_ok=True)
                total -= size


def page(title, body, refresh=False):
    meta = '<meta http-equiv="refresh" content="3">' if refresh else ""
    return f"""<!DOCTYPE html>
<html><head><meta charset="utf-8">{meta}<title>{html.escape(title)}</title>
<style>
body {{ font: 15px/1.4 system-ui, sans-serif; margin: 2em; max-width: 60em; }}
input {{ font: inherit; width: 30em; padding: .3em; }}
li {{ margin: .15em 0; }} li a {{ margin-left: .6em; }} .id {{ color: #888; font-size: 85%; }}
pre {{ white-space: pre-wrap; background: #f4f4f4; padding: 1em; }}
</style></head><body>{body}</body></html>"""


def index_page(pages):
    items = []
    for piece_id, piece in pages.pieces.items():
        title = corpus_title(piece.get("wir_path")) or piece_id
        search = html.escape(f"{title} {piece.get('wir_path', '')} {piece_id}".lower())
        quoted = urllib.parse.quote(piece_id)
        items.append(
            f'<li data-search="{search}">{html.escape(title)}'
            f'<a href="/piece/{quoted}/default">default</a>'
            f'<a href="/piece/{quoted}/listener">listener</a>'
            f' <span class="id">{html.escape(piece_id)}</span></li>'
        )
    body = f"""<h1>harmo viewer pages</h1>
<p>Default: harmo's usual engine. Listener: the same with <code>--listener-state 1 --offer-by-states 1</code>.</p>
<p><input id="q" placeholder="Filter by composer, work or id" autofocus> <span id="n"></span></p>
<ul id="list">{"".join(items)}</ul>
<script>
const q = document.getElementById("q"), n = document.getElementById("n");
const rows = [...document.querySelectorAll("#list li")];
function filter() {{
  const terms = q.value.toLowerCase().split(/\\s+/).filter(Boolean);
  let shown = 0;
  for (const row of rows) {{
    const hit = terms.every(t => row.dataset.search.includes(t));
    row.hidden = !hit; shown += hit;
  }}
  n.textContent = shown + " of " + rows.length;
}}
q.addEventListener("input", filter); filter();
</script>"""
    return page("harmo viewer pages", body)


class Handler(BaseHTTPRequestHandler):
    pages = None
    verovio = None

    def send(self, status, content, content_type="text/html; charset=utf-8"):
        data = content.encode() if isinstance(content, str) else content
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def send_page(self, path):
        """Sends a cached page, compressed where the browser accepts it."""
        compressed = "gzip" in self.headers.get("Accept-Encoding", "")
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        if compressed:
            self.send_header("Content-Encoding", "gzip")
            self.send_header("Content-Length", str(path.stat().st_size))
        self.end_headers()
        with path.open("rb") if compressed else gzip.open(path, "rb") as source:
            shutil.copyfileobj(source, self.wfile)
        if not compressed:
            self.close_connection = True

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        parts = [urllib.parse.unquote(part) for part in url.path.split("/") if part]
        if not parts:
            return self.send(200, index_page(self.pages))
        if url.path == VEROVIO_PATH:
            return self.send(200, self.verovio.read_bytes(), "text/javascript")
        if len(parts) == 3 and parts[0] == "piece" and parts[2] in ENGINES and parts[1] in self.pages.pieces:
            return self.piece(parts[1], parts[2], "retry" in urllib.parse.parse_qs(url.query))
        self.send(404, page("Not found", "<p>Not found. <a href='/'>All pieces</a></p>"))

    def piece(self, piece_id, engine, retry):
        state, value = self.pages.get(piece_id, engine, retry)
        title = corpus_title(self.pages.pieces[piece_id].get("wir_path")) or piece_id
        heading = f"<h1>{html.escape(title)}</h1><p>{html.escape(piece_id)}, {engine} engine</p>"
        if state == "ready":
            return self.send_page(value)
        if state == "building":
            body = f"{heading}<p>Building the page… This page reloads until it is ready.</p>"
            return self.send(202, page(f"Building {title}", body, refresh=True))
        body = (
            f"{heading}<p>The page could not be built. <a href='?retry=1'>Try again</a> · "
            f"<a href='/'>All pieces</a></p><pre>{html.escape(value)}</pre>"
        )
        self.send(500, page(f"Failed: {title}", body))

    def log_message(self, format, *args):
        print(f"{self.address_string()} {format % args}", flush=True)


def main_checkout(directory):
    """The main checkout of the repository, also when this file is in a worktree."""
    common = subprocess.run(
        ["git", "rev-parse", "--path-format=absolute", "--git-common-dir"],
        cwd=directory,
        capture_output=True,
        text=True,
        check=True,
    )
    return pathlib.Path(common.stdout.strip()).parent


def main():
    here = pathlib.Path(__file__).resolve()
    parser = argparse.ArgumentParser(description="Serves harmo viewer pages for the corpus.")
    parser.add_argument(
        "--repo",
        type=pathlib.Path,
        default=main_checkout(here.parent),
        help="checkout with data/ and target/release/harmo (default: the main checkout)",
    )
    parser.add_argument(
        "--cache",
        type=pathlib.Path,
        default=pathlib.Path("/tmp/claude-1000/s/618160983288/scratchpad/viewer-cache"),
    )
    parser.add_argument("--host", default="0.0.0.0")
    parser.add_argument("--port", type=int, default=8080)
    args = parser.parse_args()
    repo = args.repo.resolve()
    Handler.pages = Pages(repo, args.cache)
    Handler.verovio = repo / "viewer/node_modules/verovio/dist/verovio-toolkit-wasm.js"
    print(
        f"serving {len(Handler.pages.pieces)} pieces from {repo} on http://{args.host}:{args.port}/",
        flush=True,
    )
    ThreadingHTTPServer((args.host, args.port), Handler).serve_forever()


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Regenerate the docs' generated blocks and check the docs; prints only problems.

    python3 scripts/docs.py            # rewrite stale blocks, then check
    python3 scripts/docs.py --check    # CI: a stale block is an error too

Blocks sit between `<!-- generated: WHAT -->` and `<!-- end generated -->` in
any Markdown file. WHAT is `map [glob...]` for the map, or a shell command
whose output fills the block (run from the repository root).

The map has one row per area: the paths matched by `areas` in docs/map/map.toml
(default: top-level folders; `!glob` removes paths, and only globs starting
with `.` reach hidden paths). What an area is comes from its own doc comment
(Rust `//!`, Python docstring, Go package comment, a leading comment, a
manifest description, a README's first line, or a folder's only file), unless
`about` in docs/map/map.toml overrides it; that file also holds each area's
`tests` and `docs`. `map` globs
(`!glob` excludes) limit a block to some areas, so a large repository splits
its map into pages; a block over `max_rows` (default 60) is an error.

Checks: relative links and #anchors resolve, no `<placeholder>` is left,
every area has a purpose, every docs/map/map.toml key is an area, areas matching
`require_tests` (`!glob` excludes) list tests, every file matching `test_files` is listed under
some area or sits inside one that also holds code, and every tests path or glob matches a file. Markdown matching
`unchecked` (for example vendored code) is skipped. An area's own
`tests/` folder is linked, and Rust `#[cfg(test)]` or Go `_test.go` files add
"unit tests"; both satisfy `require_tests`. Needs Python 3.11+.
"""

import ast
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path, PurePosixPath

ROOT = Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip())
CONFIG = ROOT / "docs/map/map.toml"
# Markers start a line, so prose can name one in inline code.
BLOCK_RE = re.compile(r"(^<!-- generated: (.+?) -->\n)(.*?)(^<!-- end generated(?:: [^>]*)? -->)", re.S | re.M)
LINK_RE = re.compile(r"(?<!!)\[[^\]\n]+\]\(\s*<?([^)\s>]+)>?")
HEADING_RE = re.compile(r"^ {0,3}#{1,6}[ \t]+(.*?)[ \t#]*$")
FENCE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
CODE_RE = re.compile(r"(`+).+?\1")
# `<Project name>`: angle brackets around words with a space, not tags, comments or autolinks.
PLACEHOLDER_RE = re.compile(r"<(?![\s!/?]|https?:|mailto:)[^<>=\n]*\s[^<>=\n]*(?<!\s)>")
COMMENT_RE = re.compile(r"^\s*(?:#+|//+|/\*+|\*+(?!/)|--|<!--|::|@?rem\b)\s?(.*?)\s*(?:\*/|-->)?\s*$", re.I)
INDEX_FILES = ("mod.rs", "lib.rs", "main.rs", "src/lib.rs", "src/main.rs", "__init__.py", "doc.go",
               "index.ts", "index.tsx", "index.js", "README.md")


def git_files():
    out = subprocess.run(["git", "ls-files", "-coz", "--exclude-standard"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True).stdout
    return sorted(f for f in out.split("\0") if f and (ROOT / f).is_file())


def glob_re(pattern):
    """`*` stays within a folder, `**` crosses folders."""
    out = ""
    for part in re.split(r"(\*\*/?|\*|\?)", pattern):
        out += {"**/": "(?:.*/)?", "**": ".*", "*": "[^/]*", "?": "[^/]"}.get(part, re.escape(part))
    return re.compile(out + "$")


def matches(pattern, paths):
    rx = glob_re(pattern)
    return [p for p in paths if rx.match(p)]


def first_sentence(text):
    text = " ".join(text.split())
    m = re.match(r"(.+?[.!?])(?:\s|$)", text)
    return (m.group(1) if m else text).strip()


def file_purpose(path):
    try:
        text = path.read_text(encoding="utf-8")
    except (UnicodeDecodeError, OSError):
        return ""
    kind = path.with_suffix("") if path.suffix in (".example", ".sample", ".in") else path
    if kind.suffix == ".py" or not kind.suffix and re.match(r"#!.*python", text):
        try:
            doc = ast.get_docstring(ast.parse(text))
        except SyntaxError:
            doc = None
        return first_sentence(doc.split("\n\n")[0]) if doc else ""
    if path.name == "Cargo.toml" or path.name == "pyproject.toml":
        m = re.search(r'^description\s*=\s*"([^"]+)"', text, re.M)
        return first_sentence(m.group(1)) if m else ""
    if path.name == "package.json":
        try:
            return first_sentence(json.loads(text).get("description", ""))
        except ValueError:
            return ""
    lines = text.splitlines()
    if lines and (lines[0].startswith("#!") or lines[0].strip().lower() == "@echo off"):
        lines = lines[1:]
    if kind.suffix == ".md":
        para = []
        for line in lines:
            if line.strip() and not line.startswith("#"):
                para.append(line)
            elif para:
                break
        return first_sentence(" ".join(para))
    if kind.suffix == ".rs":
        doc = "\n".join(l.strip()[3:].strip() for l in lines if l.strip().startswith("//!"))
        return first_sentence(doc.strip().split("\n\n")[0]) if doc else ""
    if kind.suffix == ".go":
        m = re.search(r"^// (Package \w+ .+(?:\n// .+)*)", text, re.M)
        return first_sentence(m.group(1).replace("\n// ", " ")) if m else ""
    words = []
    for line in lines:
        if not line.strip():
            if words:
                break
            continue
        m = COMMENT_RE.match(line)
        if not m:
            break
        if m.group(1):
            words.append(m.group(1))
        elif words:
            break
    return first_sentence(" ".join(words))


def area_purpose(area):
    path = ROOT / area
    if path.is_file():
        return file_purpose(path)
    for name in INDEX_FILES:
        if (path / name).is_file() and (found := file_purpose(path / name)):
            return found
    if path.with_suffix(".rs").is_file():
        return file_purpose(path.with_suffix(".rs"))
    for manifest in ("Cargo.toml", "package.json", "pyproject.toml"):
        if (path / manifest).is_file() and (found := file_purpose(path / manifest)):
            return found
    for go in sorted(path.glob("*.go")):
        if found := file_purpose(go):
            return found
    only = [p for p in path.rglob("*") if p.is_file()]
    return file_purpose(only[0]) if len(only) == 1 else ""


def selected(path, globs):
    """Whether globs pick path; a later `!glob` removes it again."""
    picked = False
    for g in globs:
        if glob_re(g.lstrip("!")).match(path):
            picked = not g.startswith("!")
    return picked


def has_unit_tests(area):
    """Rust `#[cfg(test)]` or Go `_test.go` files inside the area (or its x.rs)."""
    path = ROOT / area
    files = [path] if path.is_file() else [p for p in path.rglob("*") if p.is_file()]
    if path.with_suffix(".rs").is_file():
        files.append(path.with_suffix(".rs"))
    for f in files:
        if f.name.endswith("_test.go"):
            return True
        if f.suffix == ".rs" and "#[cfg(test)]" in f.read_text(encoding="utf-8", errors="ignore"):
            return True
    return False


def load_config():
    try:
        return tomllib.loads(CONFIG.read_text(encoding="utf-8")) if CONFIG.exists() else {}
    except tomllib.TOMLDecodeError as e:
        sys.exit(f"{CONFIG.relative_to(ROOT).as_posix()}: {e}")


class Map:
    def __init__(self, files, errors):
        self.files, self.errors = files, errors
        cfg = load_config()
        settings = cfg.pop("map", {})
        self.max_rows = settings.get("max_rows", 60)
        self.entries = cfg
        dirs = sorted({d for f in files for d in map(str, list(PurePosixPath(f).parents)[:-1])})
        areas = set()
        for g in settings.get("areas", ["*/"]):
            drop, g = g.startswith("!"), g.lstrip("!")
            pool = dirs if g.endswith("/") else dirs + files
            if not g.startswith("."):  # hidden paths only when the glob names them
                pool = [p for p in pool if not any(part.startswith(".") for part in p.split("/"))]
            found = set(matches(g.rstrip("/"), pool))
            areas = areas - found if drop else areas | found
        # A Rust module that is both x.rs and x/ is one area, x.
        self.areas = sorted(a for a in areas if not (a.endswith(".rs") and a[:-3] in areas))
        rel = CONFIG.relative_to(ROOT).as_posix()
        for key in self.entries:
            if key not in self.areas:
                errors.append(f"{rel}: [\"{key}\"] is not an area (renamed or removed?)")
        listed = []
        for area in self.areas:
            for t in self.entries.get(area, {}).get("tests", []):
                if not re.search(r"\s", t) and (any(c in t for c in "*?[") or "/" in t or re.search(r"\.\w+$", t)):
                    hit = matches(t, files) or ([t] if (ROOT / t).exists() else [])
                    if not hit:
                        errors.append(f"{rel}: [\"{area}\"] tests {t} matches no file")
                    listed += hit
        for area in self.areas:
            if not self.entries.get(area, {}).get("tests") and not has_unit_tests(area) and not (ROOT / area / "tests").is_dir() and selected(area, settings.get("require_tests", [])):
                errors.append(f"{rel}: [\"{area}\"] needs tests")
        test_files = {f for g in settings.get("test_files", []) for f in matches(g, files)}
        # A test file inside an area that also holds code counts as that area's.
        homes = [a for a in self.areas if any(f.startswith(a + "/") and f not in test_files for f in files)]
        for g in settings.get("test_files", []):
            for f in matches(g, files):
                if f not in listed and not any(f.startswith(l + "/") for l in listed) and not any(f.startswith(a + "/") for a in homes):
                    errors.append(f"{rel}: test file {f} is not listed under any area")

    def render(self, page, globs):
        here = page.parent
        link = lambda target: Path(os.path.relpath(ROOT / target, here)).as_posix()
        rows = ["| Area | What | Tests | Docs |", "| --- | --- | --- | --- |"]
        for area in self.areas:
            if globs and not selected(area, globs):
                continue
            entry = self.entries.get(area, {})
            what = entry.get("about") or area_purpose(area)
            if not what:
                self.errors.append(f"{area}: no purpose; add a doc comment or `about` in docs/map/map.toml")
            tests = [f"[{Path(t).name}]({link(t)})" if (ROOT / t).exists() else (f"`{t}`" if any(c in t for c in "*?[") else t)
                     for t in entry.get("tests", [])]
            if (ROOT / area / "tests").is_dir() and not any(t.startswith(f"{area}/tests") for t in entry.get("tests", [])):
                tests.append(f"[tests/]({link(area + '/tests')})")
            if has_unit_tests(area):
                tests.append("unit tests")
            docs = []
            for d in entry.get("docs", []):
                file, _, anchor = d.partition("#")
                label = Path(file).stem if not anchor or anchor == Path(file).stem else f"{Path(file).stem} › {anchor}"
                docs.append(f"[{label}]({link(file)}{'#' + anchor if anchor else ''})")
            cells = [f"`{area}`", what, ", ".join(tests), ", ".join(docs)]
            rows.append("| " + " | ".join(c.replace("|", "\\|") for c in cells) + " |")
        if len(rows) - 2 > self.max_rows:
            self.errors.append(f"{page.relative_to(ROOT).as_posix()}: map block has {len(rows) - 2} rows (max_rows {self.max_rows}); "
                               "split it into pages in docs/map/, one per area group, with `map <globs>` blocks")
        return "\n".join(rows) + "\n"


def regenerate(page, text, the_map, errors):
    def fill(m):
        what = m.group(2).strip()
        if what == "map" or what.startswith("map "):
            body = the_map.render(page, what.split()[1:])
        else:
            # sh by name, not shell=True: on Windows that is cmd.exe, which reads the same command differently.
            # A Python command there prints the old code page unless told otherwise.
            r = subprocess.run(["sh", "-c", what], cwd=ROOT, capture_output=True, text=True, encoding="utf-8",
                               env={**os.environ, "PYTHONUTF8": "1"})
            if r.returncode:
                errors.append(f"{page.relative_to(ROOT).as_posix()}: `{what}` failed: {r.stderr.strip()[:300]}")
                return m.group(0)
            body = r.stdout if r.stdout.endswith("\n") or not r.stdout else r.stdout + "\n"
        return m.group(1) + body + m.group(4)
    return BLOCK_RE.sub(fill, text)


def prose(text, strip_code=True):
    """Yield (line number, line) outside fenced code, with inline code removed unless strip_code is false."""
    fence = None
    for n, line in enumerate(text.splitlines(), 1):
        m = FENCE_RE.match(line)
        if m and (fence is None or m.group(1)[0] == fence[0] and len(m.group(1)) >= len(fence)):
            fence = None if fence else m.group(1)
            continue
        if fence is None:
            yield n, CODE_RE.sub("", line) if strip_code else line


def anchors(path, cache={}):
    if path not in cache:
        seen, out = {}, set()
        for _, line in prose(path.read_text(encoding="utf-8"), strip_code=False):
            m = HEADING_RE.match(line)
            if m:
                slug = re.sub(r"[^\w\- ]", "", m.group(1).lower()).replace(" ", "-")
                count = seen.get(slug, 0)
                seen[slug] = count + 1
                out.add(f"{slug}-{count}" if count else slug)
        cache[path] = out
    return cache[path]


def check_page(name, text, errors):
    path = ROOT / name
    for n, line in prose(text):
        for m in PLACEHOLDER_RE.finditer(line):
            errors.append(f"{name}:{n}: unfilled placeholder {m.group(0)}")
        for target in LINK_RE.findall(line):
            if re.match(r"[a-z][a-z0-9+.-]*:|/", target, re.I):
                continue  # URLs, and site-root paths a website resolves
            file, _, anchor = target.partition("#")
            dest = (path.parent / file).resolve() if file else path
            if file and ROOT not in dest.parents and dest != ROOT:
                errors.append(f"{name}:{n}: link leaves the repository: {target}")
            elif not dest.exists():
                errors.append(f"{name}:{n}: broken link: {target}")
            elif anchor and dest.suffix == ".md" and anchor.lower() not in anchors(dest):
                errors.append(f"{name}:{n}: missing anchor: {target}")


def main():
    check_only = "--check" in sys.argv[1:]
    files = git_files()
    errors = []
    the_map = None
    settings = load_config().get("map", {})
    skip = [glob_re(g) for g in settings.get("unchecked", [])]
    for name in [f for f in files if f.endswith(".md") and not any(rx.match(f) for rx in skip)]:
        page = ROOT / name
        text = page.read_text(encoding="utf-8")
        if BLOCK_RE.search(text):
            the_map = the_map or Map(files, errors)
            new = regenerate(page, text, the_map, errors)
            if new != text:
                if check_only:
                    errors.append(f"{name}: generated block is stale; run python3 scripts/docs.py")
                else:
                    page.write_text(new, encoding="utf-8", newline="\n")
                    text = new
        check_page(name, text, errors)
    print("\n".join(dict.fromkeys(errors)), end="\n" if errors else "")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    sys.stdout.reconfigure(encoding="utf-8")  # A pipe on Windows takes the old code page, which lacks most characters.
    sys.exit(main())

#!/usr/bin/env python3
# Copyright 2026 Zyvor AI Labs · https://zyvor.dev
# SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

"""Check the documentation for broken links and for references to docs/ files that do not exist.

Two checks:

1. Links. Every relative Markdown link, and every HTML src/href/srcset, in the Markdown files below must point at a file or
   directory that exists, and a #fragment must match a GitHub-slugified heading or an explicit <a id="..."> in the target.
   Files checked: the top-level *.md files, docs/, legal/, assets/ and the README.md files under deploy/ and contrib/.
2. docs/ references. Any other tracked text file (scripts, workflows, Rust, TypeScript, Terraform, ...) that names a path
   starting with docs/ must name one that exists. This is what catches a renamed or deleted page that code still points at.
   CHANGELOG.md is a historical record and is skipped for this check, as are vendored code, applied SQL migrations (immutable)
   and the website, site, marketing and spec trees, which have their own docs/ directories.

Usage: scripts/check-doc-links.py [file ...]   (with file arguments, only the link check runs, on those files)
Exit status is non-zero when anything is broken.
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

LINK_RE = re.compile(r"!?\[[^\]\n]*\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
HTML_RE = re.compile(r"""(?:src|href|srcset)\s*=\s*["']([^"']+)["']""", re.I)
ID_RE = re.compile(r"""<a\s+[^>]*?(?:id|name)\s*=\s*["']([^"']+)["']""", re.I)
FENCE_RE = re.compile(r"^\s*(```|~~~)")


def strip_fences(text):
    out, fenced = [], False
    for line in text.splitlines():
        if FENCE_RE.match(line):
            fenced = not fenced
            out.append("")
            continue
        out.append("" if fenced else line)
    return out


def slugify(heading):
    s = re.sub(r"<[^>]+>", "", heading)
    s = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", s)
    s = s.replace("`", "").replace("*", "")
    s = s.strip().lower()
    s = re.sub(r"[^\w\- ]", "", s, flags=re.UNICODE)
    return s.replace(" ", "-")


_anchor_cache = {}


def anchors(path):
    if path in _anchor_cache:
        return _anchor_cache[path]
    found, seen = set(), {}
    for line in strip_fences(path.read_text(encoding="utf-8", errors="replace")):
        m = re.match(r"^\s{0,3}#{1,6}\s+(.*?)\s*#*\s*$", line)
        if m:
            base = slugify(m.group(1))
            n = seen.get(base, 0)
            seen[base] = n + 1
            found.add(base if n == 0 else f"{base}-{n}")
        for i in ID_RE.findall(line):
            found.add(i)
    _anchor_cache[path] = found
    return found


def targets(path):
    for lineno, line in enumerate(strip_fences(path.read_text(encoding="utf-8", errors="replace")), 1):
        for m in LINK_RE.finditer(line):
            yield lineno, m.group(1)
        for m in HTML_RE.finditer(line):
            for part in re.split(r"[\s,]+", m.group(1)):
                if part:
                    yield lineno, part


def check(path):
    bad = []
    for lineno, target in targets(path):
        if re.match(r"^(?:[a-z][a-z0-9+.-]*:|//)", target, re.I):
            continue
        ref, _, frag = target.partition("#")
        ref = ref.split("?")[0]
        dest = path if not ref else (path.parent / ref).resolve()
        if ref and not dest.exists():
            bad.append((lineno, target, "missing file"))
            continue
        if frag and dest.is_file() and dest.suffix.lower() == ".md":
            if frag not in anchors(dest):
                bad.append((lineno, target, "missing anchor"))
    return bad


# Tracked files whose docs/ mentions are not about this repository's docs/ directory.
REF_SKIP_PREFIXES = ("vendor/", "website/", "site/", "marketing/", "spec/", "web/node_modules/")
REF_SKIP_FILES = {"CHANGELOG.md", ".gitleaksignore"}
# Applied SQL migrations are immutable (CI refuses edits), so a stale comment in one cannot be fixed.
REF_SKIP_PREFIXES += ("controller/migrations/",)
REF_SKIP_SUFFIXES = (".lock", ".png", ".jpg", ".jpeg", ".svg", ".pdf", ".gif", ".ico", ".woff", ".woff2", ".json")
# Paths that name a file in another repository (the GuestKit repo), not ours.
REF_ALLOW = {"docs/features/guest-agent.md"}
DOCS_REF_RE = re.compile(r"(?<![\w/.:@-])docs/[\w./-]*")


def tracked_files():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, capture_output=True).stdout
    return [p for p in out.decode("utf-8", "replace").split("\0") if p]


def default_link_files():
    files = sorted(ROOT.glob("*.md"))
    for sub in ("docs", "legal", "assets"):
        files += sorted((ROOT / sub).rglob("*.md"))
    for sub in ("deploy", "contrib"):
        files += sorted(p for p in (ROOT / sub).rglob("README.md"))
    return files


def check_docs_references():
    bad = []
    for rel in tracked_files():
        if rel in REF_SKIP_FILES or rel.startswith(REF_SKIP_PREFIXES) or rel.endswith(REF_SKIP_SUFFIXES):
            continue
        path = ROOT / rel
        if not path.is_file():
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            for m in DOCS_REF_RE.finditer(line):
                token = m.group(0).rstrip(".,:;")
                if any(c in token for c in "*{$"):
                    continue
                if token in REF_ALLOW or token == "docs/":
                    continue
                # Third-party URLs such as https://helm.sh/docs/... are excluded by the lookbehind; also skip a
                # match that is followed by a glob or template character.
                if line[m.end():m.end() + 1] in ("*", "{", "$"):
                    continue
                if not (ROOT / token).exists():
                    bad.append((rel, lineno, token))
    return bad


def main(argv):
    total = 0
    if argv:
        files = [Path(a).resolve() for a in argv]
    else:
        files = default_link_files()
    for f in files:
        if not f.exists():
            continue
        for lineno, target, why in check(f):
            print(f"{f.relative_to(ROOT)}:{lineno}: {why}: {target}")
            total += 1
    refs = 0
    if not argv:
        for rel, lineno, token in check_docs_references():
            print(f"{rel}:{lineno}: names {token}, which does not exist")
            refs += 1
    print(f"{total} broken link(s) in {len(files)} file(s); {refs} dangling docs/ reference(s)")
    return 1 if (total or refs) else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

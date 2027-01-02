"""Check the usage guides' links, pictures and headings, offline, against this checkout."""

import re
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

# The usage guides live in this repository (ADR 0108); links from the app and the docs name
# them by their address on GitHub.
GUIDE = Path("docs/guide")
REPO_URL = "https://github.com/hanlexon/velorbit/blob/main/"
RAW_URL = "https://raw.githubusercontent.com/hanlexon/velorbit/main/"
# A wiki no longer holds the guides: links into one are stale.
WIKI = re.compile(r"https://github\.com/(?:ORQWA/ORQWA|hanlexon/velorbit|yumima/velorbit)/wiki\b")
# Usage pages that moved out of docs/ long ago.
MOVED = "start courses video riding riders hud workouts overlay uploads ghosts history analysis audio cli".split()
LINK = re.compile(r"\]\(([^\s)]+)\)|(?:src|srcset|href)=[\"']([^\"']+)")


def anchors(text):
    """Approximate GitHub heading IDs, including duplicate-heading suffixes."""
    result = set()
    counts = {}
    for heading in re.findall(r"^#{1,6}\s+(.+?)\s*#*\s*$", text, re.M):
        slug = re.sub(r"[^\w\- ]", "", heading.lower()).replace(" ", "-")
        number = counts.get(slug, 0)
        counts[slug] = number + 1
        result.add(slug + (f"-{number}" if number else ""))
    return result


def _target(root, page, link):
    """The file `link` in `page` points to in this checkout, or None for an outside address."""
    parsed = urlsplit(link)
    if link.startswith(REPO_URL):
        return root / unquote(parsed.path.split("/blob/main/", 1)[1]), parsed.fragment
    if link.startswith(RAW_URL):
        return root / unquote(parsed.path.split("/main/", 1)[1]), parsed.fragment
    if parsed.scheme or link.startswith("//"):
        return None, ""
    if not parsed.path:
        return page, parsed.fragment
    return (page.parent / unquote(parsed.path)).resolve(), parsed.fragment


def _check_link(root, page, link, errors, where):
    target, fragment = _target(root, page, link)
    if target is None:
        return
    if not target.exists():
        errors.append(f"{where}: missing target {link}")
    elif fragment and target.suffix == ".md" and unquote(fragment) not in anchors(target.read_text()):
        errors.append(f"{where}: missing heading {link}")


def check(root):
    root = Path(root).resolve()
    guide = root / GUIDE
    errors = []
    index = guide / "README.md"
    if not index.exists():
        return [f"{GUIDE}/README.md is missing"]
    contents = index.read_text()
    for page in sorted(guide.glob("*.md")):
        text = page.read_text()
        where = page.relative_to(root)
        if page != index and f"]({page.name}" not in contents:
            errors.append(f"{where}: not linked from {GUIDE}/README.md")
        for match in LINK.finditer(text):
            link = match.group(1) or match.group(2)
            if link.startswith(("http://", "https://")) and not link.startswith((REPO_URL, RAW_URL)):
                if WIKI.match(link):
                    errors.append(f"{where}: link into a wiki, not the guides: {link}")
                continue
            _check_link(root, page, link, errors, where)
    # Elsewhere, links into the guides must land, and none may still go to a wiki.
    # CI mounts the checkout under another user's UID; git would refuse it as dubious ownership.
    tracked = subprocess.check_output(
        ["git", "-c", f"safe.directory={root}", "ls-files", "-z"], cwd=root
    ).decode().split("\0")
    moved = re.compile(r"docs/(?:" + "|".join(MOVED) + r")\.md")
    into_guide = re.compile(re.escape(REPO_URL + GUIDE.as_posix()) + r"/[^\s)\"'>`]+")
    for name in tracked:
        path = root / name
        # Decisions and research keep the addresses they were written with.
        history = ("docs/adr/", "docs/velorbit/research")
        if not path.is_file() or name.startswith(("scripts/guide/", GUIDE.as_posix(), *history)):
            continue
        try:
            text = path.read_text()
        except UnicodeError:
            continue
        if moved.search(text):
            errors.append(f"{name}: reference to a migrated docs page")
        if WIKI.search(text):
            errors.append(f"{name}: link into a wiki, not the guides")
        for link in into_guide.findall(text):
            _check_link(root, path, link.rstrip(".,;"), errors, name)
    return errors


if __name__ == "__main__":
    failures = check(Path(__file__).resolve().parents[2])
    if failures:
        print("\n".join(failures), file=sys.stderr)
        sys.exit(1)
    print("Guide links, pictures and headings checked.")

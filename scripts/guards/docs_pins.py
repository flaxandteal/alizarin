"""
The docs' pinned versions are the release's (PARITY-RESEARCH.md, J-3).

pip and cargo installs must pin the exact alpha: the paused 2.0.0b* releases
sort above every alpha, so an unpinned `pip install --pre alizarin` or a
caret `cargo add` gets beta.9. The docs pin it, and scripts/sync-version.sh
rewrites those pins on each bump; this checks that every prerelease version
in the docs (README.md and docs/), in either spelling (PEP 440 `2.0.0a158`,
semver `2.0.0-alpha.158`), is VERSION's, so a missed bump or a pin in a form
sync-version.sh doesn't rewrite fails CI before the release is tagged.

Usage: python3 scripts/guards/docs_pins.py [--check]
  prints each version found and whether it is VERSION's
  --check  exit 1 if any isn't
"""

import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]

# A prerelease of any release, in either spelling.
PRERELEASE = re.compile(r"\b\d+\.\d+\.\d+(?:(?:a|b|rc)\d+|-(?:alpha|beta|rc)\.\d+)\b")


def spellings(version: str) -> set[str]:
    """VERSION's semver form and its PEP 440 form."""
    pep440 = re.sub(r"-alpha\.", "a", version)
    pep440 = re.sub(r"-beta\.", "b", pep440)
    pep440 = re.sub(r"-rc\.", "rc", pep440)
    return {version, pep440}


def doc_files() -> list[pathlib.Path]:
    out = subprocess.run(
        ["git", "-C", str(ROOT), "ls-files", "README.md", "docs"],
        capture_output=True, text=True, check=True,
    ).stdout.split()
    return [ROOT / f for f in out if f.endswith((".md", ".mdx"))]


def main(args: list[str]) -> int:
    version = (ROOT / "VERSION").read_text().strip()
    allowed = spellings(version)
    stale = []
    for path in doc_files():
        for n, line in enumerate(path.read_text().splitlines(), 1):
            for found in PRERELEASE.findall(line):
                where = f"{path.relative_to(ROOT)}:{n}"
                ok = found in allowed
                if not ok:
                    stale.append(f"{where}: {found}")
                if "--check" not in args:
                    print(f"{'ok   ' if ok else 'STALE'} {where}: {found}")
    if "--check" in args:
        for line in stale:
            print(f"{line}, not {version} (run scripts/sync-version.sh)")
        if not stale:
            print(f"docs pins: all {version}")
    return 1 if stale and "--check" in args else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
"""A second implementation of format 3, checked against bytes the Rust app wrote."""

import collections
import pathlib
import sys
import time

sys.dont_write_bytecode = True

import fixed  # noqa: E402
import fixtures  # noqa: E402
import selftest  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parents[3]
GOLDEN = REPO / "crates/app/fixtures/golden"
WORD_LIST = REPO / "crates/vault/src/recovery/english.txt"
DOCUMENTS = tuple(REPO / "docs/architecture" / name
                  for name in ("vault-test-vectors.md", "vault-test-vectors-v3.md"))


class Report:
    """Counts what was checked."""

    def __init__(self):
        self.counts = collections.Counter()

    def done(self, item, number=1):
        """Notes `number` passed checks of `item`."""
        self.counts[item] += number


def show(title, report):
    """Prints what one part checked."""
    print(f"\n{title}")
    for item, number in report.counts.items():
        print(f"  {number:4}  {item}")


def main():
    """Self-test, the documented values, then each fixture."""
    start = time.monotonic()
    print(f"primitives: {selftest.run()} published vectors pass")
    report = Report()
    fixed.check(DOCUMENTS, report)
    show("fixed vectors", report)
    for name in fixtures.NAMES:
        report = Report()
        fixtures.check(GOLDEN, name, WORD_LIST, report)
        show(name, report)
    print(f"\nall checks passed in {time.monotonic() - start:.1f} s")


if __name__ == "__main__":
    main()

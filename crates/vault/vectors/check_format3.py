#!/usr/bin/env python3
"""A second implementation of format 3, checked against bytes the Rust app wrote."""

import collections
import pathlib
import sys
import time

sys.dont_write_bytecode = True

import fixtures  # noqa: E402
import selftest  # noqa: E402

REPO = pathlib.Path(__file__).resolve().parents[3]
GOLDEN = REPO / "crates/app/fixtures/golden"
WORD_LIST = REPO / "crates/vault/src/recovery/english.txt"


class Report:
    """Counts what was checked."""

    def __init__(self):
        self.counts = collections.Counter()

    def done(self, item, number=1):
        """Notes `number` passed checks of `item`."""
        self.counts[item] += number


def main():
    """Self-test, then each fixture."""
    start = time.monotonic()
    print(f"primitives: {selftest.run()} published vectors pass")
    for name in fixtures.NAMES:
        report = Report()
        fixtures.check(GOLDEN, name, WORD_LIST, report)
        print(f"\n{name}")
        for item, number in report.counts.items():
            print(f"  {number:4}  {item}")
    print(f"\nall checks passed in {time.monotonic() - start:.1f} s")


if __name__ == "__main__":
    main()

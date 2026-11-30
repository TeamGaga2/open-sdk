"""Keeps each README.md / README.zh-CN.md pair structurally in sync.

The two files are translations of each other. This test cannot judge the translation, but it
catches a section, code block, or table row that was added to one file and forgotten in the
other. It covers the Python SDK's READMEs and the repository-root READMEs; the Rust crate's
READMEs are covered by the Rust test suite.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path

import pytest

PYTHON_DIR = Path(__file__).resolve().parent.parent
REPO_ROOT = PYTHON_DIR.parent


@dataclass
class Outline:
    heading_levels: list[int] = field(default_factory=list)
    """Heading levels in document order, e.g. ``[1, 2, 2, 3]``."""
    code_blocks: list[str] = field(default_factory=list)
    """Language tag of each fenced code block, in order."""
    table_rows: list[int] = field(default_factory=list)
    """Number of rows in each table, in order."""


def outline(markdown: str) -> Outline:
    result = Outline()
    in_code = False
    current_table = 0
    for line in markdown.splitlines():
        if line.startswith("```"):
            if not in_code:
                result.code_blocks.append(line[3:].strip())
            in_code = not in_code
            continue
        if in_code:
            continue
        if line.startswith("|"):
            current_table += 1
            continue
        if current_table:
            result.table_rows.append(current_table)
            current_table = 0
        level = len(line) - len(line.lstrip("#"))
        if level and line[level:].startswith(" "):
            result.heading_levels.append(level)
    if current_table:
        result.table_rows.append(current_table)
    return result


@pytest.mark.parametrize("directory", [PYTHON_DIR, REPO_ROOT], ids=["python", "root"])
def test_readme_translations_have_the_same_structure(directory: Path) -> None:
    en = outline((directory / "README.md").read_text(encoding="utf-8"))
    zh = outline((directory / "README.zh-CN.md").read_text(encoding="utf-8"))
    assert en == zh, "README.md and README.zh-CN.md have drifted apart; update both together"


def test_outline_detects_drift() -> None:
    base = "# T\n\n## A\n\n```rust\nx\n```\n\n| a |\n|---|\n| 1 |\n"
    extra_row = "# T\n\n## A\n\n```rust\nx\n```\n\n| a |\n|---|\n| 1 |\n| 2 |\n"
    extra_heading = "# T\n\n## A\n\n### B\n\n```rust\nx\n```\n\n| a |\n|---|\n| 1 |\n"
    assert outline(base) != outline(extra_row)
    assert outline(base) != outline(extra_heading)
    assert outline(base) == outline(base)

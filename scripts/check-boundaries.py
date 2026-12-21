#!/usr/bin/env python3
"""Keep the dependency arrows pointing the documented way.

A file's production code is checked without its #[cfg(test)] module: tests may
construct real clients and cache handles, production modules may not reach
across a boundary they are not allowed to see.
"""
from pathlib import Path
import sys

ROOT = Path("src")
FAILURES = []


def production(path: Path) -> str:
    lines = path.read_text().splitlines()
    for index, line in enumerate(lines):
        if line.strip() == "#[cfg(test)]":
            return "\n".join(lines[:index])
    return "\n".join(lines)


def check(path: Path, patterns: list[str], reason: str) -> None:
    text = production(path)
    for line_no, line in enumerate(text.splitlines(), 1):
        for pattern in patterns:
            if pattern in line:
                FAILURES.append(f"{path}:{line_no}: {reason}: {pattern}")
                break


def each(*paths: str) -> list[Path]:
    out: list[Path] = []
    for item in paths:
        path = ROOT / item
        if path.is_dir():
            out.extend(sorted(p for p in path.rglob("*.rs") if "tests" not in p.parts and p.name != "tests.rs"))
        elif path.exists():
            out.append(path)
    return out


# Pure data and outside-world adapters never reach into the view or controller.
for path in each(
    "model",
    "api",
    "cache.rs",
    "playback",
    "external.rs",
    "paths.rs",
    "settings.rs",
    "format.rs",
    "quality.rs",
):
    check(
        path,
        ["crate::ui", "crate::app"],
        "data/adapter module must not depend on ui or app",
    )

# The model is the bottom of the graph.
for path in each("model"):
    check(
        path,
        ["crate::api", "crate::cache"],
        "model must not depend on api or cache",
    )

# The API adapter does not know about the cache or the view.
for path in each("api"):
    check(
        path,
        ["crate::cache", "crate::ui", "crate::app"],
        "api must not depend on cache, ui, or app",
    )

# Pages and widgets do not talk to the client, the cache, or subprocesses
# directly; those live behind the controller and the backend seam.
for path in each("ui"):
    check(
        path,
        [
            "crate::App",
            "crate::app::",
            "crate::cache::",
            "crate::api::fetch_",
            "crate::api::Provider",
            "bili::BiliClient",
            "ctx.client",
            "base.client",
            ".cache.",
            "crate::external::",
            "page.borrow_mut()",
            "detail.borrow_mut()",
        ],
        "ui production code must go through the controller/service layer",
    )

# Input adapters translate keys into controller calls, not view/external work.
for path in each("event"):
    check(
        path,
        [
            "crate::cache::",
            "crate::external::",
            "notify_toast",
            "layouts::restyle",
        ],
        "event must stay an input adapter",
    )

if FAILURES:
    print("boundary violations:", file=sys.stderr)
    for failure in FAILURES:
        print("  " + failure, file=sys.stderr)
    sys.exit(1)
print("boundaries ok")

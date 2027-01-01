#!/usr/bin/env python3
"""Keep the dependency arrows pointing the documented way.

A file's production code is checked without its #[cfg(test)] module: tests may
construct real clients and cache handles, production modules may not reach
across a boundary they are not allowed to see.
"""
from pathlib import Path
import sys

ROOT = Path("crates")
FAILURES = []


def skip_item(text: str, start: int) -> int:
    """Return the offset just past the Rust item that starts at `start`.

    `#[cfg(test)]` can sit on a module or function with a braced body, or on a
    single `use` statement. Skipping one item rather than the rest of the file
    keeps production code that comes after a test-only item under the boundary
    check too.
    """
    index = start
    depth = 0
    while index < len(text):
        ch = text[index]
        if ch == "/" and text.startswith("//", index):
            newline = text.find("\n", index)
            index = len(text) if newline == -1 else newline
            continue
        if ch == '"':
            index = skip_string(text, index + 1, '"')
            continue
        if ch == "'":
            # A char literal closes after one char (or an escape); a lifetime
            # does not, so only skip real literals.
            if index + 1 < len(text) and text[index + 1] == "\\":
                index = skip_string(text, index + 2, "'")
                continue
            if index + 2 < len(text) and text[index + 2] == "'":
                index += 3
                continue
        if ch == "{":
            depth += 1
        elif ch == "}":
            if depth == 0:
                return index + 1
            depth -= 1
            if depth == 0:
                return index + 1
        elif ch == ";" and depth == 0:
            return index + 1
        index += 1
    return len(text)


def skip_string(text: str, start: int, quote: str) -> int:
    index = start
    while index < len(text):
        if text[index] == "\\":
            index += 2
        elif text[index] == quote:
            return index + 1
        else:
            index += 1
    return len(text)


def strip_comments_and_strings(text: str) -> str:
    """Blank comments and string/char literals, keeping line breaks."""
    out: list[str] = []
    index = 0
    while index < len(text):
        ch = text[index]
        if ch == "/" and text.startswith("//", index):
            newline = text.find("\n", index)
            end = len(text) if newline == -1 else newline
            out.append(" " * (end - index))
            index = end
            continue
        if ch == "/" and text.startswith("/*", index):
            depth = 1
            index += 2
            while index < len(text) and depth:
                if text.startswith("/*", index):
                    depth += 1
                    index += 2
                elif text.startswith("*/", index):
                    depth -= 1
                    index += 2
                else:
                    if text[index] == "\n":
                        out.append("\n")
                    index += 1
            continue
        if ch == '"':
            end = skip_string(text, index + 1, '"')
            out.append("".join("\n" if c == "\n" else " " for c in text[index:end]))
            index = end
            continue
        if ch == "'":
            if index + 1 < len(text) and text[index + 1] == "\\":
                end = skip_string(text, index + 2, "'")
                out.append(" " * (end - index))
                index = end
                continue
            if index + 2 < len(text) and text[index + 2] == "'":
                out.append("   ")
                index += 3
                continue
        out.append(ch)
        index += 1
    return "".join(out)


def production(path: Path) -> str:
    text = path.read_text(encoding="utf-8")
    out: list[str] = []
    cursor = 0
    while True:
        marker = text.find("#[cfg(test)]", cursor)
        if marker == -1:
            out.append(text[cursor:])
            break
        out.append(text[cursor:marker])
        end = skip_item(text, marker + len("#[cfg(test)]"))
        out.append("\n" * text.count("\n", marker, end))
        cursor = end
    return strip_comments_and_strings("".join(out))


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
    "core/src/model",
    "core/src/provider.rs",
    "core/src/text.rs",
    "core/src/quality.rs",
    "config/src/paths.rs",
    "config/src/settings.rs",
    "cache/src",
    "playback/src",
    "mpv/src",
    "bili/src",
):
    check(
        path,
        ["biliterm_ui", "opentui"],
        "data/adapter crate must not depend on ui or the UI runtime",
    )

# The core data and provider contract are the bottom of the graph.
for path in each(
    "core/src/model",
    "core/src/provider.rs",
    "core/src/text.rs",
    "core/src/quality.rs",
):
    check(
        path,
        [
            "biliterm_bili",
            "biliterm_cache",
            "biliterm_playback",
            "biliterm_mpv",
            "biliterm_config",
            "biliterm_theme",
        ],
        "core must not depend on any higher crate",
    )

# The UI crate renders snapshots through actions and the facade only.
for path in each("ui/src"):
    check(
        path,
        [
            "biliterm_bili",
            "biliterm_cache",
            "biliterm_playback",
            "biliterm_mpv",
            "biliterm_config",
            "ctx.client",
            "base.client",
            "page.borrow_mut()",
            "detail.borrow_mut()",
        ],
        "ui production code must go through the controller/service layer",
    )

# Input adapters translate keys into controller calls, not view/external work.
for path in each("biliterm/src/event"):
    check(
        path,
        [
            "biliterm_ui",
            "crate::ui::",
            "crate::cache::",
            "crate::external::",
            ".ui.",
            ".page.borrow",
            "notify_toast",
            "layouts::restyle",
        ],
        "event must stay an input adapter",
    )

# The controller drives the view through its facade, not through internal
# widget modules.
for path in each("biliterm/src/app"):
    check(
        path,
        [
            "crate::ui::pages",
            "crate::ui::components",
            "crate::ui::dialogs",
            "crate::ui::layouts",
            "crate::ui::state",
            "crate::ui::video",
            "crate::ui::context",
            "crate::ui::prefs",
            "biliterm_ui::pages",
            "biliterm_ui::components",
            "biliterm_ui::dialogs",
            "biliterm_ui::layouts",
            "biliterm_ui::state",
            "biliterm_ui::video",
            "biliterm_ui::context",
        ],
        "app must use the ui facade, not its internal modules",
    )

if FAILURES:
    print("boundary violations:", file=sys.stderr)
    for failure in FAILURES:
        print("  " + failure, file=sys.stderr)
    sys.exit(1)
print("boundaries ok")

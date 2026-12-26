"""ADR-0001 check: Rust source files stay at or below 300 lines, excluding inline `#[cfg(test)]` test blocks.

The full tree is checked, so the ceiling holds for every file, not only the ones a pull request touched:
a new file may not start over 300 lines, and a file already over it (GRANDFATHERED, from before this check)
may shrink but not grow. The generated/static data tables the ADR names are listed in TABLES.

Run from the repository root:  python -X utf8 scripts/check-adr-lines.py
"""
from pathlib import Path
import os
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
LIMIT = 300

# ADR-0001 exception: static or generated data tables.
TABLES = {
    'common/src/tables.rs',
    'plugins/topbar/src/emoji_data.rs',
    'plugins/topbar/src/emoji_tw.rs',
}

# Files already over the ceiling when the check was added: the count they had then. They may shrink, not grow.
# Remove an entry once the file is at or below LIMIT.
GRANDFATHERED = {
    'plugins/view-bar-spotify/src/app.rs': 302,
    'plugins/view-bar-spotify/src/customize.rs': 455,
    'plugins/view-bar-spotify/src/mirror.rs': 814,
    'plugins/view-bar-spotify/src/scene.rs': 708,
    'plugins/view-bar-spotify/src/widget.rs': 733,
    'plugins/rust-explorer/src/main.rs': 317,
    'plugins/rust-explorer/src/navigate/tabs.rs': 322,
    'plugins/rust-explorer/src/shellwin.rs': 306,
    'plugins/rust-explorer/src/ui/marquee.rs': 336,
    'plugins/rust-explorer/src/wndproc.rs': 414,
    'plugins/topbar/src/widgets.rs': 341,
    'src/main.rs': 311,
}

MOD_OPEN = re.compile(r'\s*mod\s+\w+\s*\{')


def block_end(lines, start):
    """Index of the line closing the `{` block opened at or after `start`; None if the file ends first.
    Skips line and nested block comments, strings (with escapes and r#"..."# raw strings) and char literals."""
    depth = 0
    started = False
    i = start
    n = len(lines)
    while i < n:
        s = lines[i]
        j = 0
        while j < len(s):
            ch = s[j]
            if s.startswith('//', j):
                break
            if s.startswith('/*', j):
                nested = 1
                j += 2
                while j < len(s) and nested > 0:
                    if s.startswith('/*', j):
                        nested += 1
                        j += 2
                    elif s.startswith('*/', j):
                        nested -= 1
                        j += 2
                    else:
                        j += 1
                continue
            if ch == '"':
                # raw string: r"..." / r#"..."# (the r may follow b or c)
                k = j - 1
                hashes = 0
                while k >= 0 and s[k] == '#':
                    hashes += 1
                    k -= 1
                if k >= 0 and s[k] == 'r':
                    end = '"' + '#' * hashes
                    pos = s.find(end, j + 1)
                    while pos == -1:
                        i += 1
                        if i >= n:
                            return None
                        s = lines[i]
                        pos = s.find(end, 0)
                    j = pos + len(end)
                    continue
                j += 1
                while j < len(s):
                    if s[j] == '\\':
                        j += 2
                        continue
                    if s[j] == '"':
                        break
                    j += 1
                j += 1
                continue
            if ch == "'":
                # char literal '{' / '\'' / '\u{..}' is three or more chars; a lifetime like 'a is not
                if j + 2 < len(s) and s[j + 1] != '\\' and s[j + 2] == "'":
                    j += 3
                    continue
                if j + 3 < len(s) and s[j + 1] == '\\' and s[j + 3] == "'":
                    j += 4
                    continue
                j += 1
                continue
            if ch == '{':
                depth += 1
                started = True
            elif ch == '}':
                depth -= 1
                if started and depth == 0:
                    return i
            j += 1
        i += 1
    return None


def code_lines(text):
    """Lines of `text` without the inline `#[cfg(test)] mod name { ... }` blocks."""
    lines = text.splitlines()
    kept = []
    i = 0
    n = len(lines)
    while i < n:
        if lines[i].strip() == '#[cfg(test)]':
            j = i + 1
            while j < n and (lines[j].strip() == '' or lines[j].strip().startswith('#[')):
                j += 1
            if j < n and MOD_OPEN.match(lines[j]):
                end = block_end(lines, j)
                if end is not None:
                    i = end + 1
                    continue
        kept.append(lines[i])
        i += 1
    return len(kept)


def is_test_file(rel):
    parts = rel.split('/')
    # integration tests (tests/*.rs) and test-only modules declared under #[cfg(test)] (foo_tests.rs, tests.rs)
    return 'tests' in parts[:-1] or parts[-1] == 'tests.rs' or parts[-1].endswith('_tests.rs')


def main():
    errors = []
    stale = []
    files = []
    for dirpath, dirnames, filenames in os.walk(ROOT):
        dirnames[:] = [d for d in dirnames if d not in ('target', '.git', 'node_modules') and not (d == 'vendor' and Path(dirpath) == ROOT)]
        files += [Path(dirpath) / f for f in filenames if f.endswith('.rs')]
    for path in sorted(files):
        rel = path.relative_to(ROOT).as_posix()
        if rel in TABLES or is_test_file(rel):
            continue
        count = code_lines(path.read_text(encoding='utf-8'))
        allowed = max(LIMIT, GRANDFATHERED.get(rel, 0))
        if count > allowed:
            if rel in GRANDFATHERED:
                errors.append(f'{rel}: {count} lines, over its grandfathered {GRANDFATHERED[rel]} (ADR-0001 ceiling is {LIMIT})')
            else:
                errors.append(f'{rel}: {count} lines (ADR-0001 ceiling is {LIMIT}); split it, or add the file to the ADR exceptions')
        elif rel in GRANDFATHERED and count <= LIMIT:
            stale.append(rel)
    for error in errors:
        print(error)
    for rel in stale:
        print(f'note: {rel} is at or below {LIMIT} lines now; remove it from GRANDFATHERED')
    print(f'ADR-0001: {len(errors)} file(s) over the line ceiling')
    return bool(errors)


if __name__ == '__main__':
    sys.exit(main())

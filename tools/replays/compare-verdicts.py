#!/usr/bin/env python3
"""compare-verdicts.py <report> <report> [--all]

Sets two rrec verify reports side by side, recording by recording: each result line without its time, and each
divergence report's text, with the paths under /home/builder read as this machine's, a recording's path from its
`fastrsc-corpus/` on (a builder's, this machine's and a gh-replays clone's are one recording), and the server log directories,
the target jar's sha256 (two trees' jars differ by design), the target a divergence report's `file` line names (a jar
and the same jar behind `process:rrec-host` are one target; the Rust server is another whose verdicts are to be the same)
and the note that the world feed was on (a coverage run's option, not the recording's) left out. Prints every recording whose line or report
differs, and a summary. With --all, a recording in one report and not the other is a difference; without it, only the
recordings both hold are compared (a quick-tier run against a full one). Exits 0 when nothing differs.
"""
import os
import re
import sys

FEED_NOTE = re.compile(r'^\s*note\s+the world feed on\b')
RESULT = re.compile(r'^(CLEAN|DIVERGED|FAILED|REFUSED|ERROR|STOPPED)\s+(/\S.*?\.rrec(?:\.zst)?)\s+(.*?)\s*\(\d+ ms\)\s*$')


def norm(s):
    s = re.sub(r'/home/builder/', os.path.expanduser('~') + '/', s)
    # A corpus wherever it was replayed: on a builder, here, or in a clone of the recordings (gh-replays).
    s = re.sub(r'(?<!\S)/\S*?/fastrsc-corpus/', '/fastrsc-corpus/', s)
    s = re.sub(r'target log: \S+', 'target log: <log>', s)
    s = re.sub(r'; target [0-9a-f]{64}', '; target <jar>', s)
    s = re.sub(r'/tmp/rrec-logs-[^/\s]+/[^/\s]+', '<logs>', s)
    s = re.sub(r'^(\s*file\s+\S.*?) → .*$', r'\1 → <target>', s)
    return s


def read(path):
    out = {}
    current = None
    for line in open(path, errors='replace'):
        line = norm(line.rstrip('\n'))
        if FEED_NOTE.match(line):
            continue
        m = RESULT.match(line)
        if m:
            current = m.group(2)
            out[current] = [m.group(1) + ' ' + m.group(3)]
        elif line.startswith('total:') or line.startswith('warning:'):
            current = None
        elif current is not None:
            out[current].append(line)
    return out


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    everything = '--all' in sys.argv
    a, b = read(args[0]), read(args[1])
    keys = sorted(set(a) | set(b)) if everything else sorted(set(a) & set(b))
    differ = 0
    for k in keys:
        x, y = a.get(k), b.get(k)
        if x != y:
            differ += 1
            print(f'differs: {k}')
            print(f'  {args[0]}: {x[0] if x else "absent"}')
            print(f'  {args[1]}: {y[0] if y else "absent"}')
            if x and y and x[0] == y[0]:
                for i, (p, q) in enumerate(zip(x, y)):
                    if p != q:
                        print(f'  report line {i}: {p!r} / {q!r}')
                        break
    print(f'{len(keys)} recordings compared ({len(a)} and {len(b)} in the reports), {differ} differ')
    sys.exit(1 if differ else 0)


if __name__ == '__main__':
    main()

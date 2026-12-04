#!/usr/bin/env python3
"""gh-shard.py: one shard of the replay workflow (.github/workflows/replays.yml), over a clone of the recordings.

    gh-shard.py select  REC TIER SHARDS INDEX OUT
        Deals the tier's recordings (MANIFEST's, `full` or `quick`) out to SHARDS shards by their baseline times,
        longest first, each to the shard with the least time so far, and writes shard INDEX's (from 0) to OUT, one
        absolute path a line, longest first. Prints them numbered: the numbers are the shard's own (#1 is OUT's first).

    gh-shard.py summary REC FILES REPORT PUBLIC STATUS
        Sets the shard's `rrec verify` report beside REC's expected.txt, recording by recording, as compare-verdicts.py
        does: each result line without its time and each divergence report's text. Prints every recording that
        differs, with its path. Writes to PUBLIC only numbers: the counts, and each recording that is not CLEAN or
        differs, by its number in FILES, its verdict and its tick, beside what was expected. STATUS gets `same` or
        `differs`.

    gh-shard.py combine DIR OUT
        gh-replays's: the decrypted shard logs in DIR (shard-<n>.log) as one report in OUT/report.txt, and the
        verdicts of the whole run printed: the counts, then each shard's differences.

A shard's log is sections, each opened by a line `=== gh-shard <name>`: `files`, `report` (rrec's output), `compare`.
"""
import importlib.util
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('compare_verdicts', os.path.join(HERE, 'compare-verdicts.py'))
CV = importlib.util.module_from_spec(spec)
spec.loader.exec_module(CV)

VERDICTS = ('CLEAN', 'DIVERGED', 'FAILED', 'REFUSED', 'ERROR', 'STOPPED')
TICK = re.compile(r'\bat tick (\d+)')
SECTION = '=== gh-shard '


def manifest(rec):
    rows = []
    with open(os.path.join(rec, 'MANIFEST'), encoding='utf-8') as f:
        for line in f:
            if line.startswith('#') or not line.strip():
                continue
            path, _, ms, *tier = line.rstrip('\n').split('\t')
            rows.append((path, int(ms), 'quick' in tier))
    return rows


def deal(rows, shards):
    """Longest first, each to the shard with the least time dealt so far (the lowest index among equals)."""
    loads = [0] * shards
    dealt = [[] for _ in range(shards)]
    for path, ms, _ in sorted(rows, key=lambda r: (-r[1], r[0])):
        i = min(range(shards), key=lambda k: (loads[k], k))
        loads[i] += max(ms, 1)
        dealt[i].append(path)
    return dealt, loads


def select(rec, tier, shards, index, out):
    if tier not in ('full', 'quick'):
        sys.exit(f'gh-shard: tier full or quick, not {tier}')
    shards, index = int(shards), int(index)
    rows = [r for r in manifest(rec) if tier == 'full' or r[2]]
    dealt, loads = deal(rows, shards)
    files = [os.path.join(os.path.abspath(rec), p) for p in dealt[index]]
    with open(out, 'w', encoding='utf-8') as f:
        f.writelines(p + '\n' for p in files)
    print(f'shard {index} (of {shards}), tier {tier}: {len(files)} of {len(rows)} recordings, '
          f'{loads[index] / 1000:.0f} s of baseline time (the shards {min(loads) / 1000:.0f} to {max(loads) / 1000:.0f} s)')
    for n, p in enumerate(files, 1):
        print(f'#{n} {p}')


def key(path):
    """A recording's key in a report as compare-verdicts.py reads it."""
    return CV.norm(' ' + path).strip()


def outcome(lines):
    """A recording's verdict and tick from its result line, read back from compare-verdicts.py's (verdict, rest)."""
    if not lines:
        return 'MISSING', None
    verdict = lines[0].split(' ', 1)[0]
    m = TICK.search(lines[0])
    return (verdict if verdict in VERDICTS else 'OTHER'), (int(m.group(1)) if m else None)


def summary(rec, files, report, public, status):
    paths = [l.rstrip('\n') for l in open(files, encoding='utf-8') if l.strip()]
    actual = CV.read(report) if os.path.exists(report) else {}
    expected = CV.read(os.path.join(rec, 'expected.txt'))
    counts = {}
    rows = []
    differ = 0
    for n, p in enumerate(paths, 1):
        k = key(p)
        got, want = actual.get(k), expected.get(k)
        verdict, tick = outcome(got)
        counts[verdict] = counts.get(verdict, 0) + 1
        same = got is not None and got == want
        if not same:
            differ += 1
            print(f'differs: #{n} {k}')
            print(f'  actual:   {got[0] if got else "absent"}')
            print(f'  expected: {want[0] if want else "absent"}')
            if got and want and got[0] == want[0]:
                for i, (x, y) in enumerate(zip(got, want)):
                    if x != y:
                        print(f'  report line {i}: {x!r} / {y!r}')
                        break
                else:
                    print(f'  report lengths {len(got)} / {len(want)}')
        if verdict != 'CLEAN' or not same:
            rows.append((n, verdict, tick, *outcome(want), same))
    print(f'{len(paths)} recordings compared with expected.txt, {differ} differ')
    errors = sum(v for k, v in counts.items() if k not in ('CLEAN', 'DIVERGED'))
    with open(public, 'w', encoding='utf-8') as f:
        f.write(f'{len(paths)} recordings: CLEAN {counts.get("CLEAN", 0)}, DIVERGED {counts.get("DIVERGED", 0)}, '
                f'errors {errors}; {len(paths) - differ} as expected, {differ} differ\n')
        if rows:
            f.write('\n| # | verdict | tick | expected | expected tick | as expected |\n|---:|---|---:|---|---:|---|\n')
            for n, v, t, ev, et, same in rows:
                f.write(f'| {n} | {v} | {"" if t is None else t} | {ev} | {"" if et is None else et} | {"yes" if same else "NO"} |\n')
    with open(status, 'w', encoding='utf-8') as f:
        f.write('same\n' if differ == 0 and paths else 'differs\n')


def sections(path):
    out, name = {}, None
    for line in open(path, encoding='utf-8', errors='replace'):
        if line.startswith(SECTION):
            name = line[len(SECTION):].strip()
            out.setdefault(name, [])
        elif name:
            out[name].append(line)
    return out


def combine(directory, out):
    logs = sorted((f for f in os.listdir(directory) if re.fullmatch(r'shard-\d+\.log', f)),
                  key=lambda f: int(re.search(r'\d+', f).group()))
    if not logs:
        sys.exit(f'gh-shard: no shard-<n>.log in {directory}')
    os.makedirs(out, exist_ok=True)
    totals, differ, compared = {}, [], 0
    with open(os.path.join(out, 'report.txt'), 'w', encoding='utf-8') as r:
        for log in logs:
            s = sections(os.path.join(directory, log))
            for line in s.get('report', []):
                m = CV.RESULT.match(line.rstrip('\n'))
                if m:
                    totals[m.group(1)] = totals.get(m.group(1), 0) + 1
                if not line.startswith(('verify ', 'the worlds ', 'total:', 'warning:')):
                    r.write(line)
            compare = s.get('compare')
            if compare is None:
                differ.append(f'{log}: no comparison (the shard stopped before it)')
                continue
            for line in compare:
                m = re.match(r'(\d+) recordings compared', line)
                if m:
                    compared += int(m.group(1))
                elif line.startswith(('differs:', '  ')):
                    differ.append(f'{log}: {line.rstrip()}' if line.startswith('differs:') else line.rstrip())
        r.write('total: {' + ', '.join(f'{k}={v}' for k, v in sorted(totals.items())) + '}\n')
    print(f'{len(logs)} shards, {compared} recordings compared: '
          + ', '.join(f'{k} {v}' for k, v in sorted(totals.items())))
    print(f'report: {os.path.join(out, "report.txt")}')
    if differ:
        print('differences from the expected verdicts:')
        print('\n'.join(differ))
        return 1
    print('every recording as expected')
    return 0


def main():
    a = sys.argv[1:]
    if a[:1] == ['select'] and len(a) == 6:
        select(*a[1:])
    elif a[:1] == ['summary'] and len(a) == 6:
        summary(*a[1:])
    elif a[:1] == ['combine'] and len(a) == 3:
        sys.exit(combine(*a[1:]))
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()

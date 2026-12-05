#!/usr/bin/env python3
"""quick-tier.py <exec dir> <timing report> [--must <modules>] [--budget <share>] [--out <list>]

Chooses the quick tier (docs/replay-checks.md §2): a subset of the full set's recordings that runs as much of fastrsc's
code as the whole set does, for as little replay time as it can.

- <exec dir>: rrec verify's -Drrec.coverage output, searched recursively: one JaCoCo .exec per recording, its path in
  the .path beside it (gh-replays run --probes, fetched: its runs/).
- <timing report>: a full run's rrec verify report (gh-replays fetch's report.txt), for each recording's time; a
  recording is its path from fastrsc-corpus/ on, wherever it was replayed.

A unit of coverage is one JaCoCo probe (a class, by the CRC-64 of its bytes, and a probe index): every line and branch
a recording ran. The choice is the greedy weighted set cover: each step takes the recording with the most units not yet
run per second of its replay, until every unit the full set runs is run, then drops each pick whose units the others
run. --must first covers every unit of the modules it names (content, content-api, server, world, backbone) that way,
whatever the time; --budget then adds recordings only while the total stays within that share of the full set's
replay time. Prints the cover's curve (picks, time,
share of units) and, with --out, writes the chosen paths, one per line, the longest replay first.
"""
import argparse
import heapq
import os
import re
import struct
import sys
from collections import defaultdict


def read_exec(path):
    """{(class id, probe index)} for every probe set, and {class id: name}, from a JaCoCo .exec (format 0x1007)."""
    data = open(path, 'rb').read()
    i = 0
    units = set()
    names = {}

    def utf():
        nonlocal i
        (n,) = struct.unpack_from('>H', data, i)
        i += 2
        s = data[i:i + n].decode('utf-8', 'replace')
        i += n
        return s

    def varint():
        nonlocal i
        v = 0
        shift = 0
        while True:
            b = data[i]
            i += 1
            v |= (b & 0x7F) << shift
            if not b & 0x80:
                return v
            shift += 7

    while i < len(data):
        block = data[i]
        i += 1
        if block == 0x01:
            i += 4
        elif block == 0x10:
            utf()
            i += 16
        elif block == 0x11:
            (cid,) = struct.unpack_from('>q', data, i)
            i += 8
            name = utf()
            n = varint()
            nbytes = (n + 7) // 8
            probes = data[i:i + nbytes]
            i += nbytes
            names[cid] = name
            for b, byte in enumerate(probes):
                if byte:
                    for bit in range(8):
                        if byte >> bit & 1 and b * 8 + bit < n:
                            units.add((cid, b * 8 + bit))
        else:
            raise ValueError(f'{path}: unknown block {block:#x} at {i - 1}')
    return units, names


def list_root():
    """The corpus directory's parent as the list names it, under ~ (FASTRSC_CORPUS, tools/lab_env.py)."""
    sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
    import lab_env
    parent = os.path.dirname(os.path.abspath(os.path.expanduser(lab_env.need('FASTRSC_CORPUS'))))
    home = os.path.expanduser('~')
    return ('~/' + os.path.relpath(parent, home) if parent.startswith(home + '/') else parent) + '/'


def corpus_key(path):
    """A recording wherever it was replayed (here, on a builder, in a runner's clone): its path from fastrsc-corpus/ on."""
    path = re.sub(r'^/home/builder/', os.path.expanduser('~') + '/', path)
    return 'fastrsc-corpus/' + path.split('/fastrsc-corpus/', 1)[1] if '/fastrsc-corpus/' in path else path


def times(report):
    out = {}
    line = re.compile(r'^(CLEAN|DIVERGED|FAILED|REFUSED|ERROR|STOPPED)\s+(/\S.*?\.rrec(?:\.zst)?)\s.*\((\d+) ms\)\s*$')
    for l in open(report, errors='replace'):
        m = line.match(l)
        if m:
            out[corpus_key(m.group(2))] = (int(m.group(3)), m.group(1))
    return out


def module(name):
    for prefix, m in (('fastrsc/content/plugins/', 'content'), ('fastrsc/content/', 'content-api'),
                      ('fastrsc/server/', 'server'), ('fastrsc/world/', 'world'), ('fastrsc/backbone/', 'backbone')):
        if name.startswith(prefix):
            return m
    return 'other'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('execs')
    ap.add_argument('report')
    ap.add_argument('--budget', type=float)
    ap.add_argument('--out')
    ap.add_argument('--must', help='modules whose every probe is run first, whatever the budget, e.g. server,world')
    a = ap.parse_args()
    t = times(a.report)
    cover = {}
    names = {}
    for root, _, files in os.walk(a.execs):
        for f in sorted(files):
            if f.endswith('.exec'):
                p = open(os.path.join(root, f[:-5] + '.path')).read().strip()
                u, n = read_exec(os.path.join(root, f))
                cover[p] = u
                names.update(n)
    t = {p: t[corpus_key(p)] for p in cover if corpus_key(p) in t}
    missing = [p for p in cover if p not in t]
    if missing:
        print(f'{len(missing)} recording(s) have no time in the report, e.g. {missing[0]}', file=sys.stderr)
        sys.exit(2)
    universe = set().union(*cover.values())
    total_ms = sum(t[p][0] for p in cover)
    print(f'{len(cover)} recordings, {total_ms / 3.6e6:.2f} h of replay in the report, {len(universe)} probes run')
    picks = []
    spent = [0]

    def greedy(want, budget):
        """Takes recordings until every unit of want is run; with a budget (ms), only those that fit in it."""
        left = want - set().union(set(), *(cover[p] for p in picks))
        # Lazy greedy: a recording's gain per second only falls as others are taken, so a stale head is rescored and
        # pushed back until the head's score is current.
        heap = [(-len(cover[p] & left) / max(t[p][0], 1), p) for p in cover if p not in picks]
        heapq.heapify(heap)
        while left and heap:
            _, best = heapq.heappop(heap)
            gain = cover[best] & left
            if not gain:
                continue
            now = -len(gain) / max(t[best][0], 1)
            if heap and now > heap[0][0]:
                heapq.heappush(heap, (now, best))
                continue
            if budget is not None and spent[0] + t[best][0] > budget:
                continue
            picks.append(best)
            spent[0] += t[best][0]
            left -= gain
            n = len(picks)
            if n <= 10 or n % 10 == 0 or not left:
                run = len(universe) - len(universe - set().union(*(cover[q] for q in picks)))
                print(f'  {n:4d} picks  {spent[0] / total_ms * 100:5.1f}% of the time  {run / len(universe) * 100:7.3f}% of the probes')

    if a.must:
        must = {u for u in universe if module(names[u[0]]) in a.must.split(',')}
        greedy(must, None)
        print(f'  every probe of {a.must}: {len(picks)} picks, {spent[0] / total_ms * 100:.1f}% of the time')
    greedy(universe, None if a.budget is None else a.budget * total_ms)
    if a.budget is None and not a.must:
        count = defaultdict(int)
        for p in picks:
            for u in cover[p]:
                count[u] += 1
        for p in sorted(picks, key=lambda p: -t[p][0]):
            if all(count[u] > 1 for u in cover[p]):
                picks.remove(p)
                for u in cover[p]:
                    count[u] -= 1
    run = set().union(*(cover[p] for p in picks))
    spent = sum(t[p][0] for p in picks)
    print(f'chosen: {len(picks)} recordings, {spent / total_ms * 100:.1f}% of the full set\'s replay time, '
          f'{len(run) / len(universe) * 100:.3f}% of its probes')
    by_module = defaultdict(lambda: [0, 0])
    for u in universe:
        m = module(names[u[0]])
        by_module[m][0] += 1
        by_module[m][1] += u in run
    for m, (n, k) in sorted(by_module.items()):
        print(f'  {m:12s} {k:7d} of {n:7d} probes  {k / n * 100:7.3f}%')
    verdicts = defaultdict(int)
    for p in picks:
        verdicts[t[p][1]] += 1
    print('  verdicts in the full run: ' + ', '.join(f'{k} {v}' for k, v in sorted(verdicts.items())))
    if a.out:
        with open(a.out, 'w') as f:
            # Longest first: rrec verify starts them in this order, so the long ones do not end the run alone. Each as
            # this machine's corpus directory holds it, wherever it was replayed.
            root = list_root()
            for p in sorted(picks, key=lambda p: (-t[p][0], p)):
                f.write(root + corpus_key(p) + '\n')


if __name__ == '__main__':
    main()

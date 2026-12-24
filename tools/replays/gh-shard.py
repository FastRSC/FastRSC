#!/usr/bin/env python3
"""gh-shard.py: one shard of the replay workflow (.github/workflows/replays.yml), over a clone of the recordings.

    gh-shard.py select  REC TIER SHARDS INDEX OUT [SELECTION]
        Deals the tier's recordings (MANIFEST's, `full` or `quick`) out to SHARDS shards by their baseline times,
        longest first, each to the shard with the least time so far, and writes shard INDEX's (from 0) to OUT, one
        absolute path a line, longest first. Prints them numbered: the numbers are the shard's own (#1 is OUT's first).
        SELECTION (gh-replays run --files) narrows the tier to the recordings it names, one a line from
        `fastrsc-corpus/` on: a recording, or a directory of them. A line that names none fails the shard.

    gh-shard.py summary REC FILES REPORT PUBLIC STATUS
        Sets the shard's `rrec verify` report beside REC's expected.txt, recording by recording, as compare-verdicts.py
        does: each result line without its time and each divergence report's text. Prints every recording that
        differs, with its path. Writes to PUBLIC only numbers: the counts, and each recording that is not CLEAN or
        differs, by its number in FILES, its verdict and its tick, beside what was expected. STATUS gets `same` or
        `differs`. A shard of a selection that was dealt nothing is `same`. With REFERENCE set (a run into a reference
        server's jar, docs/upstream-tracking.md §3.3) every recording is expected CLEAN, whatever expected.txt says.
        With RUST_EXPECTED set (a shard of the Rust target) the expected verdicts are that file's (rust-select): a
        recording it holds as UNMEASURED is counted by its verdict, never as differing.

    gh-shard.py rust-select EXPECTED OUT
        The Rust target's selection: every recording or directory the Rust daemon's expected verdicts (EXPECTED,
        tools/replays/rust-expected.txt of the replayed tree) name, measured or UNMEASURED, one a line from
        `fastrsc-corpus/` on, to OUT, as select takes a selection. That file is expected.txt's form, with comments
        above the first entry and `UNMEASURED fastrsc-corpus/<recording or directory>` lines.

    gh-shard.py rust-baseline EXPECTED REPORT
        Rewrites EXPECTED with REPORT's verdicts (an `rrec verify` report: a run's rust/report.txt, as gh-replays
        fetch writes it): each recording it names that REPORT has takes REPORT's result line and divergence report,
        normalised as compare-verdicts.py reads them; an UNMEASURED recording REPORT has becomes measured, and an
        UNMEASURED directory stays, with its recordings REPORT has measured beside it. Prints what changed.

    gh-shard.py split REC FILES CLEAN REST
        Coverage (gh-shard.sh, COVERAGE=1): FILES into the recordings expected.txt has CLEAN, or lacks, and the rest.

    gh-shard.py clean REPORT FILES
        Coverage: prints those of FILES that REPORT has CLEAN, and the others with their verdict to stderr; exits 1 if
        any is not CLEAN.

    gh-shard.py lanes REC FILES N PREFIX
        Probes (gh-shard.sh, PROBES=1): FILES dealt out to N lanes by their baseline times as select deals the shards,
        lane k's to PREFIX-k.list, longest first.

    gh-shard.py merge OUT REPORT...
        Coverage and probes: the passes' or lanes' reports, in the order they ran, as one in OUT: each recording's
        last result with its report lines, then a total.

    gh-shard.py passes REC OUT REPORT...
        Coverage: each recording's last verdict as TSV in OUT: path from `fastrsc-corpus/` on, verdict, tick, the pass
        (its report's name), and whether its pass is proof (CLEAN, and neither `rest` nor a pass renamed `<pass>-<k>`).

    gh-shard.py combine DIR OUT [--reference | --rust]
        gh-replays's: the decrypted shard logs in DIR (shard-<n>.log) as one report in OUT/report.txt (and their phase
        times, with --phases, in OUT/phases.tsv), and the verdicts of the whole run printed: the counts, then what moved
        from the expected verdicts by recording path: newly DIVERGED (expected CLEAN), newly CLEAN (expected not), and
        changed (the rest: another verdict, tick or report), each with its lines. Writes beside the report, for
        gh-replays rerun, moved.list (the recordings that moved) and not-clean.list (those not CLEAN), quick-tier.list's
        form, and corpora.tsv, each corpus's counts. With --reference (a run into a reference server's jar), the sort of
        docs/upstream-tracking.md §3.3 instead: the CLEAN recordings, valid at that jar; those diverging at INIT, by
        corpus; those diverging later, each with its first finding; and those not replayed to a verdict. With --rust
        (the Rust target's shards), also the counts of the recordings not yet measured: those replayed, by verdict,
        and the set's others, not replayed.

    gh-shard.py junit DIR...
        The counts of the JUnit reports in DIR (TEST-*.xml): tests, skipped, failures and errors, per directory. Names
        no test: the authentic job's public summary of a lab branch's tests.

A shard's log is sections, each opened by a line `=== gh-shard <name>`: `files`, `passes` (with coverage: each pass's
rrec output) or `probes` (with probes: the lanes), `report` (rrec's output, or the passes' or lanes' merged), `phases`
(with --phases), `compare`.
"""
import glob
import importlib.util
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('compare_verdicts', os.path.join(HERE, 'compare-verdicts.py'))
CV = importlib.util.module_from_spec(spec)
spec.loader.exec_module(CV)

VERDICTS = ('CLEAN', 'DIVERGED', 'FAILED', 'REFUSED', 'ERROR', 'STOPPED')
TICK = re.compile(r'\bat (?:tick (\d+)|(INIT))\b')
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


def narrow(rows, selection):
    """The rows a selection names: each line a recording's path from `fastrsc-corpus/` on, or a directory of them."""
    wanted = [l.strip().strip('/') for l in open(selection, encoding='utf-8') if l.strip() and not l.startswith('#')]
    if not wanted:
        sys.exit('gh-shard: the selection names nothing')
    kept, unmatched = [], []
    for w in wanted:
        hit = [r for r in rows if r[0] == w or r[0].startswith(w + '/')]
        if not hit:
            unmatched.append(w)
        kept += hit
    if unmatched:
        print(f'{len(unmatched)} of the selection\'s {len(wanted)} lines name no recording of the tier:')
        print('\n'.join(f'  {w}' for w in unmatched))
        sys.exit(1)
    seen = set()
    return [r for r in kept if not (r[0] in seen or seen.add(r[0]))]


def select(rec, tier, shards, index, out, selection=None):
    if tier not in ('full', 'quick'):
        sys.exit(f'gh-shard: tier full or quick, not {tier}')
    shards, index = int(shards), int(index)
    rows = [r for r in manifest(rec) if tier == 'full' or r[2]]
    if selection:
        whole = len(rows)
        rows = narrow(rows, selection)
        print(f'selection: {len(rows)} of the tier\'s {whole} recordings')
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
    tick = None if not m else int(m.group(1)) if m.group(1) else m.group(2)
    return (verdict if verdict in VERDICTS else 'OTHER'), tick


def summary(rec, files, report, public, status, selected=False, reference=False, rust=None):
    paths = [l.rstrip('\n') for l in open(files, encoding='utf-8') if l.strip()]
    actual = CV.read(report) if os.path.exists(report) else {}
    unmeasured = []
    if rust:
        expected, unmeasured = rust_expected(rust)
    else:
        expected = CV.read(os.path.join(rec, 'expected.txt'))
    if reference:
        expected = {key(p): ['CLEAN'] for p in paths}
    counts = {}
    rows = []
    differ = 0
    waiting = {}
    for n, p in enumerate(paths, 1):
        k = key(p)
        got, want = actual.get(k), expected.get(k)
        verdict, tick = outcome(got)
        counts[verdict] = counts.get(verdict, 0) + 1
        if want is None and is_unmeasured(k, unmeasured):
            waiting[verdict] = waiting.get(verdict, 0) + 1
            print(f'unmeasured: #{n} {k}: {got[0] if got else "absent"}')
            if verdict != 'CLEAN':
                rows.append((n, verdict, tick, 'unmeasured', None, True))
            continue
        same = got is not None and (verdict == 'CLEAN' if reference else got == want)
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
    against = 'the Rust daemon\'s expected verdicts' if rust else 'expected.txt'
    waited = sum(waiting.values())
    print(f'{len(paths)} recordings compared with {against}, {differ} differ'
          + (f', {waited} not yet measured' if rust else ''))
    if rust:
        print(f'not yet measured, replayed: {waited}'
              + ''.join(f', {v} {n}' for v, n in sorted(waiting.items())))
    errors = sum(v for k, v in counts.items() if k not in ('CLEAN', 'DIVERGED'))
    with open(public, 'w', encoding='utf-8') as f:
        f.write(f'{len(paths)} recordings: CLEAN {counts.get("CLEAN", 0)}, DIVERGED {counts.get("DIVERGED", 0)}, '
                f'errors {errors}; {len(paths) - differ - waited} as expected, {differ} differ'
                + (f', {waited} not yet measured' if rust else '') + '\n')
        if rows:
            f.write('\n| # | verdict | tick | expected | expected tick | as expected |\n|---:|---|---:|---|---:|---|\n')
            for n, v, t, ev, et, same in rows:
                f.write(f'| {n} | {v} | {"" if t is None else t} | {ev} | {"" if et is None else et} | {"yes" if same else "NO"} |\n')
    with open(status, 'w', encoding='utf-8') as f:
        f.write('same\n' if differ == 0 and (paths or selected) else 'differs\n')


UNMEASURED = re.compile(r'^UNMEASURED\s+/?(fastrsc-corpus/\S.*?)/*\s*$')


def rust_entries(path):
    """The Rust daemon's expected verdicts as written: (header comments, [(key, lines) of a measured recording, or
    (key, None) of an UNMEASURED recording or directory]), each line normalised as compare-verdicts.py reads it."""
    header, entries, current = [], [], None
    for n, raw in enumerate(open(path, encoding='utf-8'), 1):
        line = CV.norm(raw.rstrip('\n'))
        if not entries and (line.startswith('#') or not line.strip()):
            header.append(line)
            continue
        m, u = CV.RESULT.match(line), UNMEASURED.match(line)
        if m:
            current = [line]
            entries.append((m.group(2), current))
        elif u:
            current = None
            entries.append(('/' + u.group(1), None))
        elif current is not None:
            current.append(line)
        else:
            sys.exit(f'gh-shard: {path}:{n}: neither a result, an UNMEASURED line nor a report\'s line')
    return header, entries


def rust_expected(path):
    """{key: [result line without its time, report lines]} of the measured recordings, as CV.read gives a report's;
    and the keys of the UNMEASURED recordings and directories."""
    measured, unmeasured = {}, []
    for k, lines in rust_entries(path)[1]:
        if lines is None:
            unmeasured.append(k)
        else:
            m = CV.RESULT.match(lines[0])
            measured[k] = [m.group(1) + ' ' + m.group(3)] + [l for l in lines[1:] if not CV.FEED_NOTE.match(l)]
    return measured, unmeasured


def is_unmeasured(k, unmeasured):
    return any(k == u or k.startswith(u + '/') for u in unmeasured)


def rust_select(expected, out):
    keys = [k for k, _ in rust_entries(expected)[1]]
    if not keys:
        sys.exit(f'gh-shard: {expected} names no recording')
    with open(out, 'w', encoding='utf-8') as f:
        f.writelines(k.lstrip('/') + '\n' for k in keys)
    print(f'the Rust daemon\'s expected verdicts name {len(keys)} recordings or directories')


def rust_baseline(expected, report):
    header, entries = rust_entries(expected)
    got = {}
    current = None
    for raw in open(report, encoding='utf-8', errors='replace'):
        line = CV.norm(raw.rstrip('\n'))
        m = CV.RESULT.match(line)
        if m:
            current = got[m.group(2)] = [line]
        elif line.startswith(('total:', 'warning:', 'verify ', 'the worlds ')):
            current = None
        elif current is not None:
            current.append(line)
    measured, dirs, kept, moved, added = {}, [], 0, 0, 0
    for k, lines in entries:
        if lines is not None:
            new = got.get(k)
            if new is None:
                kept += 1
                measured[k] = lines
            else:
                moved += strip_time(new) != strip_time(lines)
                measured[k] = new
        elif k in got:
            added += 1
            measured[k] = got[k]
        else:
            dirs.append(k)
    for d in dirs:
        for k in sorted(got):
            if k.startswith(d + '/') and k not in measured:
                added += 1
                measured[k] = got[k]
    with open(expected, 'w', encoding='utf-8') as f:
        f.writelines(h + '\n' for h in header)
        for k in sorted(measured):
            f.writelines(l + '\n' for l in measured[k])
        f.writelines(f'UNMEASURED {d.lstrip("/")}\n' for d in dirs)
    print(f'{expected}: {len(measured)} measured ({moved} with another verdict or report, {added} measured now, '
          f'{kept} not in the report, kept), {len(dirs)} UNMEASURED left')


def strip_time(lines):
    m = CV.RESULT.match(lines[0])
    return [m.group(1) + ' ' + m.group(3)] + lines[1:]


def split(rec, files, clean, rest):
    expected = CV.read(os.path.join(rec, 'expected.txt'))
    with open(clean, 'w', encoding='utf-8') as c, open(rest, 'w', encoding='utf-8') as r:
        for p in (l.rstrip('\n') for l in open(files, encoding='utf-8') if l.strip()):
            (c if outcome(expected.get(key(p), ['CLEAN']))[0] == 'CLEAN' else r).write(p + '\n')


def clean(report, files):
    got = CV.read(report) if os.path.exists(report) else {}
    bad = 0
    for p in (l.rstrip('\n') for l in open(files, encoding='utf-8') if l.strip()):
        verdict, _ = outcome(got.get(key(p)))
        if verdict == 'CLEAN':
            print(p)
        else:
            bad += 1
            print(f'{verdict} {p}', file=sys.stderr)
    return 1 if bad else 0


def blocks(path):
    """{key: (pass's report, raw lines)} of one report: each result line with the lines after it, as CV.read reads them."""
    out, current = {}, None
    for line in open(path, encoding='utf-8', errors='replace'):
        m = CV.RESULT.match(CV.norm(line.rstrip('\n')))
        if m:
            current = m.group(2)
            out[current] = [line]
        elif line.startswith(('total:', 'warning:')):
            current = None
        elif current is not None:
            out[current].append(line)
    return out


def last(reports):
    """{key: (report, raw lines)}: each recording's result in the last report that has one."""
    out = {}
    for r in reports:
        for k, lines in blocks(r).items():
            out.pop(k, None)
            out[k] = (r, lines)
    return out


def lanes(rec, files, n, prefix):
    ms = {os.path.join(os.path.abspath(rec), p): t for p, t, _ in manifest(rec)}
    paths = [l.strip() for l in open(files, encoding='utf-8') if l.strip()]
    dealt, loads = deal([(p, ms.get(p, 1), False) for p in paths], int(n))
    for k, d in enumerate(dealt):
        with open(f'{prefix}-{k}.list', 'w', encoding='utf-8') as f:
            f.writelines(p + '\n' for p in d)
        print(f'lane {k}: {len(d)} recordings, {loads[k] / 1000:.0f} s of baseline time')


def merge(out, *reports):
    results = last(reports)
    totals = {}
    with open(out, 'w', encoding='utf-8') as f:
        for _, lines in results.values():
            f.writelines(lines)
            v = lines[0].split(' ', 1)[0]
            totals[v] = totals.get(v, 0) + 1
        f.write('total: {' + ', '.join(f'{k}={v}' for k, v in sorted(totals.items())) + '}\n')


def passes(rec, out, *reports):
    with open(out, 'w', encoding='utf-8') as f:
        f.write('path\tverdict\ttick\tpass\tproof\n')
        for k, (r, lines) in sorted(last(reports).items()):
            verdict, tick = outcome([CV.norm(lines[0].rstrip('\n'))])
            name = os.path.basename(r).rsplit('.', 1)[0]
            proof = verdict == 'CLEAN' and name != 'rest' and '-' not in name
            f.write(f'{k.lstrip("/")}\t{verdict}\t{"" if tick is None else tick}\t{name}\t{"yes" if proof else "no"}\n')


def sections(path):
    out, name = {}, None
    for line in open(path, encoding='utf-8', errors='replace'):
        if line.startswith(SECTION):
            name = line[len(SECTION):].strip()
            out.setdefault(name, [])
        elif name:
            out[name].append(line)
    return out


def moved(compare, log):
    """The recordings a shard's comparison names: (log, path, actual line, expected line, detail lines)."""
    out, current = [], None
    for line in compare:
        line = line.rstrip('\n')
        m = re.match(r'differs: #\d+ /?(.*)$', line)
        if m:
            current = [log, m.group(1), 'absent', 'absent', []]
            out.append(current)
        elif current and line.startswith('  actual:'):
            current[2] = line.split(':', 1)[1].strip()
        elif current and line.startswith('  expected:'):
            current[3] = line.split(':', 1)[1].strip()
        elif current and line.startswith('  '):
            current[4].append(line.strip())
        else:
            current = None
    return out


PHASE_COLUMNS = 'path\tscan\tplan\tloader\tboot\tticks\tharness\ttail\tstop'


def combine(directory, out, reference=False, rust=False):
    logs = sorted((f for f in os.listdir(directory) if re.fullmatch(r'shard-\d+\.log', f)),
                  key=lambda f: int(re.search(r'\d+', f).group()))
    if not logs:
        sys.exit(f'gh-shard: no shard-<n>.log in {directory}')
    os.makedirs(out, exist_ok=True)
    totals, rows, stopped, compared, phases, verdicts, results = {}, [], [], 0, [], {}, {}
    selected = set()
    waiting, tier = {}, None
    with open(os.path.join(out, 'report.txt'), 'w', encoding='utf-8') as r:
        for log in logs:
            s = sections(os.path.join(directory, log))
            for line in s.get('files', []):
                m = re.match(r'#\d+ (.*)$', line.rstrip('\n'))
                if m:
                    selected.add(key(m.group(1)).lstrip('/'))
                m = re.match(r'selection: (\d+) of the tier\'s (\d+) recordings$', line.rstrip('\n'))
                if m:
                    tier = int(m.group(1)), int(m.group(2))
            block = None
            for line in s.get('report', []):
                m = CV.RESULT.match(line.rstrip('\n'))
                if m:
                    totals[m.group(1)] = totals.get(m.group(1), 0) + 1
                    path = key(m.group(2)).lstrip('/')
                    verdicts[path] = m.group(1)
                    block = results[path] = [m.group(1) + ' ' + m.group(3)]
                elif line.startswith(('verify ', 'the worlds ', 'total:', 'warning:')):
                    block = None
                elif block is not None:
                    block.append(line.rstrip('\n'))
                if not line.startswith(('verify ', 'the worlds ', 'total:', 'warning:')):
                    r.write(line)
            for line in s.get('phases', []):
                path, _, rest = line.rstrip('\n').partition('\t')
                phases.append(key(path).lstrip('/') + '\t' + rest)
            compare = s.get('compare')
            if compare is None:
                stopped.append(log)
                continue
            for line in compare:
                m = re.match(r'(\d+) recordings compared', line)
                if m:
                    compared += int(m.group(1))
                m = re.match(r'unmeasured: #\d+ .*?\.rrec(?:\.zst)?: (\S+)', line)
                if m:
                    v = m.group(1) if m.group(1) in VERDICTS else 'MISSING'
                    waiting[v] = waiting.get(v, 0) + 1
            rows += moved(compare, log)
        r.write('total: {' + ', '.join(f'{k}={v}' for k, v in sorted(totals.items())) + '}\n')
    print(f'{len(logs)} shards, {compared} recordings compared: '
          + ', '.join(f'{k} {v}' for k, v in sorted(totals.items())))
    print(f'report: {os.path.join(out, "report.txt")}')
    if phases:
        with open(os.path.join(out, 'phases.tsv'), 'w', encoding='utf-8') as f:
            f.write('# ' + PHASE_COLUMNS + ' (ms)\n' + '\n'.join(sorted(phases)) + '\n')
        print(f'phases: {os.path.join(out, "phases.tsv")}')
    corpora = {}
    for path, v in verdicts.items():
        c = path.split('/')[1] if path.startswith('fastrsc-corpus/') else path.split('/')[0]
        n = corpora.setdefault(c, {})
        n[v] = n.get(v, 0) + 1
    with open(os.path.join(out, 'corpora.tsv'), 'w', encoding='utf-8') as f:
        f.write('corpus\trecordings\t' + '\t'.join(VERDICTS) + '\n')
        for c, n in sorted(corpora.items()):
            f.write(f'{c}\t{sum(n.values())}\t' + '\t'.join(str(n.get(v, 0)) for v in VERDICTS) + '\n')
    with open(os.path.join(out, 'moved.list'), 'w', encoding='utf-8') as f:
        f.writelines(x[1] + '\n' for x in sorted(rows, key=lambda x: x[1]))
    with open(os.path.join(out, 'not-clean.list'), 'w', encoding='utf-8') as f:
        f.writelines(p + '\n' for p, v in sorted(verdicts.items()) if v != 'CLEAN')
    if reference:
        return sorted_for_reference(verdicts, results, stopped, sorted(selected - verdicts.keys()))
    if rust:
        # The not yet measured are counted, never moved: they are in neither group below.
        print(f'not yet measured: {sum(waiting.values())} replayed'
              + ''.join(f', {v} {n}' for v, n in sorted(waiting.items()))
              + (f'; {tier[1] - tier[0]} of the set\'s {tier[1]} not replayed' if tier else ''))
    verdict = lambda line: line.split(' ', 1)[0]
    newly_diverged = [x for x in rows if verdict(x[3]) == 'CLEAN' and verdict(x[2]) != 'CLEAN']
    newly_clean = [x for x in rows if verdict(x[3]) != 'CLEAN' and verdict(x[2]) == 'CLEAN']
    groups = [
        ('newly DIVERGED (expected CLEAN)', newly_diverged),
        ('newly CLEAN (expected not CLEAN)', newly_clean),
        ('changed (the rest: another verdict, tick or report)',
         [x for x in rows if x not in newly_diverged and x not in newly_clean]),
    ]
    for title, group in groups:
        if group:
            print(f'{title}: {len(group)}')
            for log, path, actual, expected, detail in sorted(group, key=lambda x: x[1]):
                print(f'  {path}')
                print(f'      actual:   {actual}')
                print(f'      expected: {expected}')
                for d in detail:
                    print(f'      {d}')
    for log in stopped:
        print(f'{log}: no comparison (the shard stopped before it)')
    if rows or stopped:
        return 1
    print('every recording as expected')
    return 0


def sorted_for_reference(verdicts, results, stopped, absent):
    """A run into a reference server's jar, sorted as docs/upstream-tracking.md §3.3 sorts it."""
    corpus = lambda path: path.split('/')[1] if path.startswith('fastrsc-corpus/') else path.split('/')[0]
    clean = [p for p, v in verdicts.items() if v == 'CLEAN']
    at_init = sorted(p for p, v in verdicts.items() if v == 'DIVERGED' and outcome(results[p])[1] == 'INIT')
    later = sorted(p for p, v in verdicts.items() if v == 'DIVERGED' and p not in at_init)
    other = sorted(p for p, v in verdicts.items() if v not in ('CLEAN', 'DIVERGED'))
    print('into a reference jar: every recording is expected CLEAN (docs/upstream-tracking.md §3.3)')
    print(f'CLEAN, valid at this jar: {len(clean)} of {len(verdicts)}')
    if at_init:
        by = {}
        for p in at_init:
            by[corpus(p)] = by.get(corpus(p), 0) + 1
        print(f'DIVERGED at INIT, the boot differs (re-record every corpus): {len(at_init)}')
        for c, n in sorted(by.items()):
            print(f'  {c}: {n}')
        findings = {}
        for p in at_init:
            f = results[p][0].split(': ', 1)[-1]
            findings[f] = findings.get(f, 0) + 1
        for f, n in sorted(findings.items(), key=lambda x: -x[1]):
            print(f'  {n} x {f}')
    if later:
        print(f'DIVERGED after the boot, each explained by the diff from the recordings\' reference or a bug: {len(later)}')
        for p in later:
            print(f'  {p}')
            print(f'      {results[p][0]}')
            for line in [l for l in results[p][1:] if l.split(' ', 1)[0] in ('conn', 'bytes', 'check', 'rng', 'digest')][:5]:
                print(f'      {line.strip()}')
    if other:
        print(f'not replayed to a verdict: {len(other)}')
        for p in other:
            print(f'  {p}')
            print(f'      {results[p][0]}')
    if absent:
        print(f'dealt to a shard, no verdict in its report: {len(absent)}')
        for p in absent:
            print(f'  {p}')
    for log in stopped:
        print(f'{log}: no comparison (the shard stopped before it)')
    return 1 if at_init or later or other or absent or stopped else 0


JUNIT = re.compile(r'<testsuite\b[^>]*?\btests="(\d+)"[^>]*?\bskipped="(\d+)"[^>]*?\bfailures="(\d+)"[^>]*?\berrors="(\d+)"')


def junit(*dirs):
    failed = False
    for d in dirs:
        n = [0, 0, 0, 0]
        files = sorted(glob.glob(os.path.join(d, 'TEST-*.xml')))
        for f in files:
            m = JUNIT.search(open(f, encoding='utf-8', errors='replace').read())
            if m:
                n = [a + int(b) for a, b in zip(n, m.groups())]
        failed |= not files or n[2] > 0 or n[3] > 0
        print(f'{d}: ' + (f'tests {n[0]}, skipped {n[1]}, failures {n[2]}, errors {n[3]}' if files else 'no reports'))
    return 1 if failed else 0


def main():
    a = sys.argv[1:]
    if a[:1] == ['select'] and len(a) in (6, 7):
        select(*a[1:])
    elif a[:1] == ['summary'] and len(a) == 6:
        summary(*a[1:], selected=bool(os.environ.get('SELECT') or os.environ.get('RUST_EXPECTED')),
                reference=bool(os.environ.get('REFERENCE')), rust=os.environ.get('RUST_EXPECTED') or None)
    elif a[:1] == ['rust-select'] and len(a) == 3:
        rust_select(*a[1:])
    elif a[:1] == ['rust-baseline'] and len(a) == 3:
        rust_baseline(*a[1:])
    elif a[:1] == ['split'] and len(a) == 5:
        split(*a[1:])
    elif a[:1] == ['clean'] and len(a) == 3:
        sys.exit(clean(*a[1:]))
    elif a[:1] == ['lanes'] and len(a) == 5:
        lanes(*a[1:])
    elif a[:1] == ['merge'] and len(a) > 2:
        merge(*a[1:])
    elif a[:1] == ['passes'] and len(a) > 3:
        passes(*a[1:])
    elif a[:1] == ['combine'] and len(a) == 3:
        sys.exit(combine(*a[1:]))
    elif a[:1] == ['combine'] and len(a) == 4 and a[3] == '--reference':
        sys.exit(combine(*a[1:3], reference=True))
    elif a[:1] == ['combine'] and len(a) == 4 and a[3] == '--rust':
        sys.exit(combine(*a[1:3], rust=True))
    elif a[:1] == ['junit'] and len(a) > 1:
        sys.exit(junit(*a[1:]))
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()

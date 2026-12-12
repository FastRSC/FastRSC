#!/usr/bin/env python3
"""The checks workflow's results (.github/workflows/checks.yml), read on the runner and here.

    checks.py counts TREE
        One line of counts over the tree's JUnit reports (*/build/test-results/*/TEST-*.xml): tests, failures, errors,
        skipped. What a shard prints to the public log: no class or test names.
    checks.py report DIR
        A fetched run (gh-check fetch): DIR/shard-<n>/ each shard's tree of results. Prints each test task's counts
        across the shards, then each failed test with the first lines of its failure, and the shards whose Gradle
        failed (DIR/shard-<n>/gradle.rc). A test task split by class (each shard's split.txt) that ran no test on any
        shard fails too, as Gradle fails a task that finds none. Exits 1 on any failure.
    checks.py args JSON GRADLE FETCH
        The decrypted `args` input, {"gradle": [...], "fetch": [...]}: its Gradle arguments to GRADLE and the paths in
        the tree to bring back to FETCH, each NUL-terminated.
    checks.py place DIR TOP
        The files a fetched run brought back (DIR/shard-<n>/fetched/), each into the checkout TOP at its path from the
        shard whose copy is newest (`fetched`): a shard that did not build it sent the tree's old copy, which never
        overwrites a built one. Prints each file and its shard.
    checks.py times DIR TREE PATHS
        Prints test-times.tsv from a fetched run: each test task's top-level classes (nested ones summed into them),
        their seconds, only the classes whose source file, in TREE's layout, PATHS lists (git ls-tree of main).
    checks.py long DIR TREE PATHS
        Prints gradle/long-test-classes.txt from a fetched run: each class, nested ones apart, that took LONG seconds
        or more, and every class of cabbageTest, as `times` picks them; a test task the run did not run keeps its
        lines from TREE's copy.
"""
import glob
import os
import re
import sys
import xml.etree.ElementTree as ET

SUITE = re.compile(r'<testsuite\b[^>]*>')
ATTR = re.compile(r'(\w+)="([^"]*)"')


def projects(tree):
    """Project directory (relative) -> project path, from settings.gradle.kts."""
    text = open(os.path.join(tree, 'settings.gradle.kts'), encoding='utf-8').read()
    out = {}
    for m in re.finditer(r'include\("(:[^"]+)"\)', text):
        p = m.group(1)
        out[p[1:].replace(':', '/')] = p
    for m in re.finditer(r'project\("(:[^"]+)"\)\.projectDir\s*=\s*file\("([^"]+)"\)', text):
        for d, p in list(out.items()):
            if p == m.group(1):
                del out[d]
        out[m.group(2)] = m.group(1)
    return out


def reports(tree):
    """(module dir, task name, file) for each JUnit report under the tree."""
    for f in sorted(glob.glob(os.path.join(tree, '**/build/test-results/*/TEST-*.xml'), recursive=True)):
        rel = os.path.relpath(f, tree)
        head, task = rel.split('/build/test-results/')[0], rel.split('/build/test-results/')[1].split('/')[0]
        if '/.gradle/' in rel or rel.startswith('.gradle/'):
            continue
        yield head, task, f


def suite(f):
    with open(f, encoding='utf-8', errors='replace') as h:
        m = SUITE.search(h.read(4096))
    if not m:
        return None
    a = dict(ATTR.findall(m.group(0)))
    return a


def counts(tree):
    n = [0, 0, 0, 0]
    for _, _, f in reports(tree):
        a = suite(f)
        if a:
            n = [x + int(a.get(k, 0)) for x, k in zip(n, ('tests', 'failures', 'errors', 'skipped'))]
    print(f'tests {n[0]}, failures {n[1]}, errors {n[2]}, skipped {n[3]}')


def task_path(mods, head, task):
    p = mods.get(head) or ':' + head.replace('/', ':')
    return f'{p}:{task}' if p != ':' else f':{task}'


def report(directory, tree_for_names=None):
    shard_dirs = sorted(glob.glob(os.path.join(directory, 'shard-*')), key=lambda d: int(d.rsplit('-', 1)[1]))
    if not shard_dirs:
        print(f'no shard results in {directory}')
        return 1
    mods = {}
    for d in shard_dirs:
        t = os.path.join(d, 'projects.tsv')
        if os.path.isfile(t):
            mods = dict(line.rstrip('\n').split('\t') for line in open(t, encoding='utf-8') if '\t' in line)
            break
        if os.path.isfile(os.path.join(d, 'settings.gradle.kts')):
            mods = projects(d)
    per_task = {}
    failures = []
    split = set()
    bad = 0
    for d in shard_dirs:
        s = os.path.join(d, 'split.txt')
        if os.path.isfile(s):
            split.update(x.strip() for x in open(s) if x.strip())
        for head, task, f in reports(d):
            a = suite(f)
            if not a:
                continue
            t = task_path(mods, head, task)
            n = per_task.setdefault(t, [0, 0, 0, 0])
            for i, k in enumerate(('tests', 'failures', 'errors', 'skipped')):
                n[i] += int(a.get(k, 0))
            if int(a.get('failures', 0)) or int(a.get('errors', 0)):
                try:
                    root = ET.parse(f).getroot()
                except ET.ParseError:
                    failures.append((t, a.get('name', f), '(unreadable report)', ''))
                    continue
                for case in root.iter('testcase'):
                    for kind in ('failure', 'error'):
                        e = case.find(kind)
                        if e is not None:
                            msg = (e.get('message') or e.text or '').strip().splitlines()
                            failures.append((t, f"{case.get('classname')}.{case.get('name')}", kind,
                                             msg[0][:300] if msg else ''))
    print('task                                          tests  failed  errors  skipped')
    for t in sorted(per_task):
        n = per_task[t]
        print(f'{t:44} {n[0]:6}  {n[1]:6}  {n[2]:6}  {n[3]:7}')
        if n[1] or n[2]:
            bad += 1
    for t in sorted(split):
        if per_task.get(t, [0])[0] == 0:
            print(f'{t}: split across the shards, and no shard ran a test of it')
            bad += 1
    total = [sum(n[i] for n in per_task.values()) for i in range(4)]
    print(f'total: tests {total[0]}, failures {total[1]}, errors {total[2]}, skipped {total[3]}')
    for t, name, kind, msg in failures:
        print(f'FAILED {t} {name} ({kind}): {msg}')
    for d in shard_dirs:
        rc = os.path.join(d, 'gradle.rc')
        code = open(rc).read().strip() if os.path.isfile(rc) else 'missing'
        if code != '0':
            print(f'{os.path.basename(d)}: Gradle exit {code} (its log: {os.path.join(d, "gradle.log")})')
            bad += 1
    return 1 if bad or failures else 0


def times(directory, tree, paths):
    mods = projects(tree)
    allowed = {x.strip() for x in open(paths, encoding='utf-8')}
    sources = {}
    for head, p in mods.items():
        prefix = f'{head}/src/test/java/'
        for f in allowed:
            if f.startswith(prefix) and f.endswith('.java'):
                sources.setdefault(p, set()).add(f[len(prefix):-5].replace('/', '.'))
    acc = {}
    longest = {}
    for d in [directory] + glob.glob(os.path.join(directory, 'shard-*')):
        for head, task, f in reports(d):
            a = suite(f)
            if not a:
                continue
            p = mods.get(head)
            if not p:
                continue
            top = a.get('name', '').split('$')[0]
            if top not in sources.get(p, ()):
                continue
            k = (f'{p}:{task}', top)
            took = float(a.get('time', 0) or 0)
            acc[k] = acc.get(k, 0.0) + took
            longest[k] = max(longest.get(k, 0.0), took)
    test_tasks = {t for t, _ in acc}
    for d in glob.glob(os.path.join(directory, 'shard-*')):
        test_tasks.update(task_path(mods, head, task) for head, task, _ in reports(d))
    runs = {}
    for d in glob.glob(os.path.join(directory, 'shard-*')):
        for t, s in task_seconds(d).items():
            if t not in test_tasks:
                runs.setdefault(t, []).append(s)
    for t, ss in runs.items():
        ss.sort()
        s = ss[len(ss) // 2]
        if s >= 1:
            acc[(t, '+')] = s
    print('# Each test class\'s seconds on a check\'s runner, its nested classes\' among them, and the longest of those when')
    print('# it has any; and each other task\'s own run time (`+`), the median of the shards that ran it')
    print('# (tools/checks/checks.py times), by which shard.init.gradle deals the work out. A class not here weighs its')
    print('# task\'s median, a task nothing.')
    print('# <task path>\t<top-level class, or +>\t<seconds>[\t<longest nested class\'s seconds>]')
    for (t, c), s in sorted(acc.items()):
        m = longest.get((t, c), s)
        print(f'{t}\t{c}\t{s:.1f}' + (f'\t{m:.1f}' if round(m, 1) < round(s, 1) else ''))


LONG = 40.0


def long_classes(directory, tree, paths):
    mods = projects(tree)
    allowed = {x.strip() for x in open(paths, encoding='utf-8')}
    sources = {}
    for head, p in mods.items():
        prefix = f'{head}/src/test/java/'
        for f in allowed:
            if f.startswith(prefix) and f.endswith('.java'):
                sources.setdefault(p, set()).add(f[len(prefix):-5].replace('/', '.'))
    ran = set()
    acc = {}
    for d in glob.glob(os.path.join(directory, 'shard-*')):
        for head, task, f in reports(d):
            p = mods.get(head)
            a = suite(f)
            if not p or not a:
                continue
            t = f'{p}:{task}'
            ran.add(t)
            name = a.get('name', '')
            if name.split('$')[0] in sources.get(p, ()):
                acc[(t, name)] = acc.get((t, name), 0.0) + float(a.get('time', 0) or 0)
    old = os.path.join(tree, 'gradle/long-test-classes.txt')
    kept = []
    if os.path.isfile(old):
        for line in open(old, encoding='utf-8'):
            f = line.split('#')[0].split()
            if len(f) == 2 and f[0] not in ran:
                kept.append((f[0], f[1]))
    rows = sorted({(t, c) for (t, c), s in acc.items() if s >= LONG or t.endswith(':cabbageTest')} | set(kept))
    print('# The test classes each test task deals out first (build.gradle.kts): the ones that took 40 s or more on a')
    print('# check\'s runner, and every class of cabbageTest, whose classes are few among the module\'s files it is dealt')
    print('# (tools/checks/checks.py long). Gradle hands a task\'s classes to its JVMs in turn, in the order it finds them,')
    print('# and never moves one; found first, each of these starts at once in a JVM of its own, and the rest fill in behind')
    print('# them. A listed class that is gone fails the Sync task that splits them out (<task>Order).')
    print('# <task path> <class>')
    for t, c in rows:
        print(f'{t} {c}')


PROFILE_ROW = re.compile(r'<td class="indentPath">(:[^<]*)</td>\s*<td class="numeric">([^<]*)</td>\s*<td>([^<]*)</td>')


def task_seconds(shard):
    """Task path -> seconds, for each task a shard ran (not from a cache, not up to date): from its tasks.tsv
    (shard.init.gradle), else its Gradle --profile report."""
    out = {}
    tsv = os.path.join(shard, 'tasks.tsv')
    if os.path.isfile(tsv):
        for line in open(tsv, encoding='utf-8'):
            f = line.rstrip('\n').split('\t')
            if len(f) == 4 and f[3] == 'ran':
                out[f[0]] = (int(f[2]) - int(f[1])) / 1000
        return out
    for f in glob.glob(os.path.join(shard, 'build/reports/profile/*.html')):
        for path, took, outcome in PROFILE_ROW.findall(open(f, encoding='utf-8', errors='replace').read()):
            if not outcome:
                out[path] = sum(float(v) * {'h': 3600, 'm': 60, 's': 1}[u] for v, u in re.findall(r'([\d.]+)(h|m|s)', took))
    return out


def args(path, gradle, fetch):
    import json
    with open(path, encoding='utf-8') as f:
        a = json.load(f)
    g, p = a.get('gradle'), a.get('fetch', [])
    if not isinstance(g, list) or not all(isinstance(x, str) and '\0' not in x for x in g):
        sys.exit('args: gradle is not a list of strings')
    if not isinstance(p, list) or not all(isinstance(x, str) and x and not x.startswith('/') and '\0' not in x
                                          and '..' not in x.split('/') for x in p):
        sys.exit('args: fetch is not a list of paths in the tree')
    with open(gradle, 'w', encoding='utf-8') as f:
        f.write(''.join(x + '\0' for x in g))
    with open(fetch, 'w', encoding='utf-8') as f:
        f.write(''.join(x + '\0' for x in p))


def fetched(run, top):
    """Each fetched file's copy to put at its path: the newest of the shards' copies, by modification time.

    Every shard sends each path asked for that is in its tree after its build, built there or not: a shard that skipped
    the task sends the tree's own copy, as it was sent, older than any shard's build of it. Of copies equally new, one
    that differs from the checkout's. Returns {path in the tree: the chosen copy}."""
    best = {}
    for shard in sorted(glob.glob(os.path.join(run, 'shard-*', 'fetched'))):
        for d, _, files in os.walk(shard):
            for n in files:
                f = os.path.join(d, n)
                rel = os.path.relpath(f, shard)
                key = (os.stat(f).st_mtime_ns, _differs(f, os.path.join(top, rel)))
                if rel not in best or key > best[rel][0]:
                    best[rel] = (key, f)
    return {rel: f for rel, (_, f) in best.items()}


def _differs(a, b):
    if not os.path.isfile(b) or os.path.getsize(a) != os.path.getsize(b):
        return True
    with open(a, 'rb') as x, open(b, 'rb') as y:
        while True:
            p, q = x.read(1 << 20), y.read(1 << 20)
            if p != q:
                return True
            if not p:
                return False


def place(run, top):
    import shutil
    for rel, f in sorted(fetched(run, top).items()):
        dst = os.path.join(top, rel)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(f, dst)
        print(f'fetched {rel} ({os.path.relpath(f, run).split(os.sep)[0]})')


def main():
    a = sys.argv[1:]
    if a[:1] == ['args'] and len(a) == 4:
        args(a[1], a[2], a[3])
        return
    if a[:1] == ['place'] and len(a) == 3:
        place(a[1], a[2])
        return
    if a[:1] == ['counts'] and len(a) == 2:
        counts(a[1])
    elif a[:1] == ['report'] and len(a) == 2:
        sys.exit(report(a[1]))
    elif a[:1] == ['times'] and len(a) == 4:
        times(a[1], a[2], a[3])
    elif a[:1] == ['long'] and len(a) == 4:
        long_classes(a[1], a[2], a[3])
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()

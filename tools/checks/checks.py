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
            acc[k] = acc.get(k, 0.0) + float(a.get('time', 0) or 0)
    print('# Each test class\'s seconds on a check\'s runner (tools/checks/checks.py times), by which shard.init.gradle deals')
    print('# the classes out. A class not here weighs its task\'s median.')
    print('# <task path>\t<top-level class>\t<seconds>')
    for (t, c), s in sorted(acc.items()):
        print(f'{t}\t{c}\t{s:.1f}')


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
    else:
        sys.exit(__doc__)


if __name__ == '__main__':
    main()

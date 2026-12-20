#!/usr/bin/env python3
"""The checks workflow's results (.github/workflows/checks.yml), read on the runner and here.

    checks.py counts TREE
        One line of counts over the tree's JUnit reports (*/build/test-results/*/TEST-*.xml): tests, failures, errors,
        skipped. What a shard prints to the public log: no class or test names.
    checks.py report DIR
        A fetched run (gh-check fetch): DIR/shard-<n>/ each shard's tree of results. Prints each test task's counts
        across the shards, then each failed test with the first lines of its failure, and the shards whose Gradle
        failed (DIR/shard-<n>/gradle.rc). A test task split by class (each shard's split.txt) that ran no test on any
        shard fails too, as Gradle fails a task that finds none; so do shards whose deals (deal.tsv) differ, as each
        runs what its own deal gives it, naming the units that no shard ran or that more than one did. Exits 1 on any
        failure.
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
    checks.py affected TREE
        The tasks a change reaches (gh-check suggest, --auto), from the changed paths on stdin, one a line: FULL for a
        change to the build itself (FULL_PATHS), else each reached project's build and EXTRA_TASKS, NUL-joined; why
        each was reached goes to stderr. A project's own tests and the files its tests read (docs/,
        gradle/test-reads.tsv) reach that project alone; any other change reaches its users too.
    checks.py estimate TREE ARGS...
        "shards seconds" for a run of ARGS, from TREE's test-times.tsv: one shard with --tests, else about
        SHARD_SECONDS of work a shard, at most MAX_SHARDS.
    checks.py needs TREE DIR ARGS...
        Exits 0 when the Gradle arguments ARGS name a task of a project under DIR (or a task of every project, such as
        `build`), else 1: gh-check sends the tree without the bot (hbj/) to a run that needs none of it.
    checks.py failed DIR
        The arguments that run again what failed in a fetched run, NUL-joined: each failed top-level test class after
        its task's --tests, and each task that failed without a failed test.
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
    cached = set()
    for d in shard_dirs:
        tsv = os.path.join(d, 'tasks.tsv')
        if os.path.isfile(tsv):
            for line in open(tsv, encoding='utf-8'):
                f = line.rstrip('\n').split('\t')
                if len(f) == 4 and f[3] == 'cache':
                    cached.add(f[0])
    print('task                                          tests  failed  errors  skipped')
    for t in sorted(per_task):
        n = per_task[t]
        print(f'{t:44} {n[0]:6}  {n[1]:6}  {n[2]:6}  {n[3]:7}' + ('  from the cache' if t in cached else ''))
        if n[1] or n[2]:
            bad += 1
    for t in sorted(split):
        if per_task.get(t, [0])[0] == 0:
            print(f'{t}: split across the shards, and no shard ran a test of it')
            bad += 1
    for line in dealt_apart(shard_dirs):
        print(line)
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


def dealt_apart(shard_dirs):
    """A line for each unit that the shards' own deals gave to no shard or to more than one, when they differ."""
    own = {}
    deals = set()
    for d in shard_dirs:
        p = os.path.join(d, 'deal.tsv')
        if not os.path.isfile(p):
            continue
        shard = os.path.basename(d).rsplit('-', 1)[1]
        rows = [line.rstrip('\n').split('\t')[:2] for line in open(p, encoding='utf-8') if '\t' in line]
        deals.add(tuple(map(tuple, rows)))
        for s, unit in rows:
            own.setdefault(unit, []).extend([shard] if s == shard else [])
    if len(deals) < 2:
        return []
    out = [f'the shards dealt the work {len(deals)} ways: each ran what its own deal gave it']
    for unit in sorted(own):
        if len(own[unit]) != 1:
            out.append(f'{unit}: run by ' + (f"shards {', '.join(own[unit])}" if own[unit] else 'no shard'))
    return out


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


# What a change reaches (gh-check suggest, run --auto): the projects whose directories it changes, the projects whose
# build files name one of those (project(":x"), a task path) or a path it changes, and so on
# up; each reached project's `build`, and the test tasks the full check names beside `build`. A change to the build
# itself (FULL_PATHS) reaches everything; one outside every project and every path a build file names reaches nothing.
FULL_PATHS = ('build.gradle.kts', 'settings.gradle.kts', 'gradle.properties', 'gradle/', 'buildSrc/',
              'rsc-map-renderer/build-logic/', 'rsc-map-renderer/gradle/', 'hbj/build-logic/', 'hbj/gradle/',
              'ops/test-inputs.properties', 'ops/inputs.tsv', '.tool-versions')
# The cargo workspace's own files (Cargo.toml, buildSrc's Cargo): they reach the projects that run cargo.
CARGO_PATHS = ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/')
CARGO_PROJECTS = (':bot-lang-rs', ':launcher-rs', ':launcher-gui-rs', ':nav-rust')
# The pnpm workspace's own files and its lint rules: they reach the projects that install and build its packages.
PNPM_PATHS = ('pnpm-workspace.yaml', 'pnpm-lock.yaml', 'package.json', 'rsc-map-renderer/eslint-config/')
PNPM_PROJECTS = (':live-map-web', ':frontend', ':web:frontend')
# The map renderer's and the bot's projects (their projects.settings.gradle.kts), each a project of the root build, and
# :hbj, the bot's folder, whose source checks (spotless) cover all of their Java.
SCRIPTS = (('rsc-map-renderer/gradle/projects.settings.gradle.kts', 'rsc-map-renderer'),
           ('hbj/gradle/projects.settings.gradle.kts', 'hbj'))
SOURCE_CHECKED = ('hbj/', 'rsc-map-renderer/')
# Beside a reached project's `build`: what the full check names on its own.
EXTRA_TASKS = {':server': [':server:differentialTest'], ':world': [':world:differentialTest']}
TEST_READS = 'gradle/test-reads.tsv'
STRING = re.compile(r'"([^"$\n]*)"')


def all_projects(tree):
    """Project directory (relative) -> project path: settings.gradle.kts's includes, the clients' loop, and the map
    renderer's and the bot's projects (SCRIPTS)."""
    out = {d: p for d, p in projects(tree).items() if '$' not in d}
    text = open(os.path.join(tree, 'settings.gradle.kts'), encoding='utf-8').read()
    loop = re.search(r'for \(\(client, dir\) in listOf\((.*?)\)\)', text, re.S)
    if loop:
        for client, d in re.findall(r'"([\w-]+)" to "([\w-]+)"', loop.group(1)):
            out[f'clients/{d}/{client}'] = f':clients:{client}'
    for script, base in SCRIPTS:
        f = os.path.join(tree, script)
        if not os.path.isfile(f):
            continue
        body = open(f, encoding='utf-8').read()
        for names in re.findall(r'listOf\((.*?)\)', body, re.S):
            for name in re.findall(r'"([\w-]+)"', names):
                out[f'{base}/{name}'] = f':{name}'
        for name, d in re.findall(r'\bbot\("([\w-]+)"(?:, "([^"]+)")?\)', body):
            out[f'{base}/{d or name}'] = f':{name}'
    out[''] = ':'
    return out


def project_graph(tree):
    """(dirs, users, reads): each project's directory; for each project, the projects whose build files name it; for
    each project, the tree paths its build file names outside its own directory."""
    dirs = all_projects(tree)
    by_path = {p: d for d, p in dirs.items()}
    users = {p: set() for p in by_path}
    reads = {p: set() for p in by_path}
    for d, p in dirs.items():
        f = os.path.join(tree, d, 'build.gradle.kts')
        if not os.path.isfile(f) or p == ':':
            continue
        text = open(f, encoding='utf-8').read()
        for ref in re.findall(r'"(:[\w:-]+)"', text):
            while ref and ref not in users:
                ref = ref.rpartition(':')[0]
            if ref and ref not in (p, ':'):
                users[ref].add(p)
        if 'projects.map' in text and ':map' in users:
            users[':map'].add(p)
        for s in STRING.findall(text):
            if s.startswith('../'):
                rel = os.path.normpath(os.path.join(d, s))
            elif '/' in s or s in ('docs',):
                rel = os.path.normpath(s)
            else:
                continue
            if rel.startswith('..') or not os.path.exists(os.path.join(tree, rel)):
                continue
            if not (rel == d or rel.startswith(d + '/')):
                reads[p].add(rel)
    return dirs, users, reads


def owner(dirs, path):
    """The project whose directory holds path: the deepest one."""
    best = ''
    for d in dirs:
        if d and (path == d or path.startswith(d + '/')) and len(d) > len(best):
            best = d
    return dirs[best] if best else None


def test_reads(tree):
    """Path in the tree -> the projects whose tests read it (gradle/test-reads.tsv, the root build's declarations)."""
    out = {}
    f = os.path.join(tree, TEST_READS)
    if os.path.isfile(f):
        for line in open(f, encoding='utf-8'):
            line = line.split('#')[0].strip()
            if line:
                project, path = line.split('\t')
                out.setdefault(path.rstrip('/'), set()).add(project)
    return out


def affected(tree, paths):
    """(full, projects, tasks, why): whether the change reaches everything, the fastrsc projects it reaches, their tasks,
    and for each changed path what it reached."""
    dirs, users, reads = project_graph(tree)
    extra = test_reads(tree)
    paths = [p for p in paths if p]
    full = [p for p in paths if any(p == f or (f.endswith('/') and p.startswith(f)) for f in FULL_PATHS)]
    if full:
        return True, [], [], {p: 'the build itself: everything' for p in full}
    # A project's own tests and the notes they read (docs/) reach it alone; its other files, and any other path a build
    # file names, reach the projects that build on it too.
    hit, alone, why = set(), set(), {}
    for p in paths:
        reached, mine_only = set(), set()
        if any(p == c or (c.endswith('/') and p.startswith(c)) for c in CARGO_PATHS):
            reached.update(q for q in CARGO_PROJECTS if q in users)
        if any(p == c or (c.endswith('/') and p.startswith(c)) for c in PNPM_PATHS):
            reached.update(q for q in PNPM_PROJECTS if q in users)
        if p.endswith('.java') and p.startswith(SOURCE_CHECKED) and ':hbj' in users:
            mine_only.add(':hbj')
        o = owner(dirs, p)
        if o and o != ':':
            d = next(d for d, q in dirs.items() if q == o)
            (mine_only if p.startswith(d + '/src/test/') else reached).add(o)
        for q, rs in reads.items():
            if any(p == r or p.startswith(r + '/') for r in rs):
                (mine_only if p.startswith('docs/') else reached).add(q)
        for prefix, qs in extra.items():
            if p == prefix or p.startswith(prefix + '/'):
                mine_only.update(qs)
        why[p] = ' '.join(sorted(reached | mine_only)) or 'nothing'
        hit |= reached
        alone |= mine_only
    todo = list(hit)
    while todo:
        p = todo.pop()
        for u in users.get(p, ()):
            if u not in hit:
                hit.add(u)
                todo.append(u)
    mine = sorted(p for p in hit | alone if p != ':')
    tasks = []
    for p in mine:
        tasks.append(f'{p}:build')
        tasks.extend(EXTRA_TASKS.get(p, []))
    return False, mine, tasks, why


def weights(times_file):
    """(test task -> its classes' seconds, task -> own seconds) from test-times.tsv."""
    tests, others = {}, {}
    if os.path.isfile(times_file):
        for line in open(times_file, encoding='utf-8'):
            if line.startswith('#') or not line.strip():
                continue
            f = line.rstrip('\n').split('\t')
            if f[1] == '+':
                others[f[0]] = others.get(f[0], 0.0) + float(f[2])
            else:
                tests[f[0]] = tests.get(f[0], 0.0) + float(f[2])
    return tests, others


# A shard's share by the estimate: about 4 minutes of its work beside its 2 minutes of setting up; the deal's fit
# (shard.init.gradle): a sixth of the test classes' seconds, a quarter of the other tasks'.
SHARD_SECONDS = 240.0
MAX_SHARDS = 16


def estimate(tree, gradle_args):
    """(seconds, shards): the work the Gradle arguments ask for by test-times.tsv, and the shards that end it in about
    SHARD_SECONDS each. A project's `build`/`check`/`test` counts its test tasks and its other tasks; a named task its
    own weight and its project's other tasks'; --tests asks for one shard."""
    if '--tests' in gradle_args:
        return 0.0, 1
    tests, others = weights(os.path.join(tree, 'tools/checks/test-times.tsv'))
    dirs, users, _ = project_graph(tree)
    known = set(dirs.values())
    excluded = {gradle_args[i + 1] for i, a in enumerate(gradle_args) if a == '-x' and i + 1 < len(gradle_args)}
    wanted_projects, wanted_tests = set(), set()
    skip = False
    for a in gradle_args:
        if skip:
            skip = False
            continue
        if a in ('-x', '--init-script', '--tests'):
            skip = True
            continue
        if a.startswith('-'):
            continue
        if a in ('build', 'check', 'test'):
            wanted_projects |= {p for p in known if not p.startswith('mr:') and p != ':'}
            wanted_tests |= {t for t in tests if a != 'test' or t.endswith(':test')}
            continue
        if not a.startswith(':'):
            continue
        p, _, name = a.rpartition(':')
        if p in known:
            wanted_projects.add(p)
            if name in ('build', 'check'):
                wanted_tests |= {t for t in tests if t.rpartition(':')[0] == p}
            elif a in tests:
                wanted_tests.add(a)
    for x in excluded:
        wanted_tests.discard(x)
    work = sum(tests[t] for t in wanted_tests) / 6.0
    work += sum(s for t, s in others.items() if t.rpartition(':')[0] in wanted_projects and t not in excluded) / 4.0
    shards = max(1, min(MAX_SHARDS, -(-int(work) // int(SHARD_SECONDS))))
    return work, shards


FAILED_TASK = re.compile(r"Execution failed for task '(:[^']+)'")


VALUED = ('-x', '--exclude-task', '--tests', '--init-script')


def needs(tree, directory, gradle_args):
    """Whether the Gradle arguments name a task of a project under directory, or one of every project's."""
    dirs = {p: d for d, p in all_projects(tree).items()}
    skip = False
    for a in gradle_args:
        if skip:
            skip = False
            continue
        if a in VALUED:
            skip = True
            continue
        if a.startswith('-'):
            continue
        if not a.startswith(':'):
            return True
        project = a.rpartition(':')[0] or ':'
        d = dirs.get(project)
        if d is None or d == '' or d == directory or d.startswith(directory.rstrip('/') + '/'):
            return d != ''
    return False


def failed(directory):
    """The Gradle arguments that run again what failed in a fetched run: each failed test class with --tests after its
    task, and each task that failed without a failed test (a compile, a lint)."""
    shard_dirs = sorted(glob.glob(os.path.join(directory, 'shard-*')))
    if not shard_dirs:
        sys.exit(f'no shard results in {directory}: gh-check fetch it first')
    mods = {}
    for d in shard_dirs:
        t = os.path.join(d, 'projects.tsv')
        if os.path.isfile(t):
            mods = dict(line.rstrip('\n').split('\t') for line in open(t, encoding='utf-8') if '\t' in line)
            break
    classes = {}
    for d in shard_dirs:
        for head, task, f in reports(d):
            a = suite(f)
            if a and (int(a.get('failures', 0)) or int(a.get('errors', 0))):
                classes.setdefault(task_path(mods, head, task), set()).add(a.get('name', '').split('$')[0])
    tasks = set()
    for d in shard_dirs:
        log = os.path.join(d, 'gradle.log')
        if os.path.isfile(log):
            tasks.update(FAILED_TASK.findall(open(log, encoding='utf-8', errors='replace').read()))
    out = []
    for t in sorted(classes):
        out.append(t)
        for c in sorted(classes[t]):
            out += ['--tests', c]
    for t in sorted(tasks - set(classes)):
        out.append(t)
    return out


def main():
    a = sys.argv[1:]
    if a[:1] == ['affected'] and len(a) == 2:
        full, mine, tasks, why = affected(a[1], [p.strip() for p in sys.stdin])
        for p, w in sorted(why.items()):
            print(f'# {p}: {w}', file=sys.stderr)
        print('FULL' if full else ' '.join(tasks))
        return
    if a[:1] == ['estimate'] and len(a) >= 2:
        work, shards = estimate(a[1], a[2:])
        print(f'{shards} {work:.0f}')
        return
    if a[:1] == ['needs'] and len(a) >= 3:
        sys.exit(0 if needs(a[1], a[2], a[3:]) else 1)
    if a[:1] == ['failed'] and len(a) == 2:
        print('\0'.join(failed(a[1])))
        return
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

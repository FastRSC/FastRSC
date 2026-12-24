#!/usr/bin/env python3
"""The checks workflow's results (.github/workflows/checks.yml), read on the runner and here.

    checks.py counts TREE
        One line of counts over the tree's JUnit reports (*/build/test-results/*/TEST-*.xml, target/ for the map
        renderer's and the bot's projects) and cargo's test logs (*/build/cargo-test/*.log): tests, failures, errors,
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
    checks.py estimate TREE [--share SECONDS] [--max N] ARGS...
        "shards seconds" for a run of ARGS, from TREE's test-times.tsv: one shard with --tests, else about SECONDS
        (SHARD_SECONDS) of work a shard, at most N (MAX_SHARDS).
    checks.py delta TOP BASE TREE OUT [SKIP...]
        The change from the commit BASE to the tree TREE (git objects of the checkout TOP), as a tar at OUT for a run's
        tree (gh-check, tools/gh/lib.sh's send_delta): delta/DELETED, the paths BASE has and TREE has not, each
        NUL-terminated, and tree/<path>, each path TREE adds or changes, with its mode; paths under a SKIP folder (hbj)
        are left out, and delta/SKIP names those folders.
    checks.py apply DELTA TREE
        A delta, unpacked at DELTA, applied over TREE, BASE's tree unpacked: each deleted path removed, each other put in
        place. Prints how many of each.
    checks.py cargo TREE ARGS_FILE
        Exits 0 when a task the Gradle arguments (ARGS_FILE, NUL-terminated) name can run cargo: a task of every
        project's (`build`), or one of a project that runs cargo (CARGO_PROJECTS) or builds on one; else 1. The
        workflow installs Rust for such a run only.
    checks.py cargo-keep TARGET TREE
        Leaves in the cargo target folder TARGET only the builds of the packages TREE's Cargo.lock takes from crates.io
        or git, for the checks' cache of cargo's builds (tools/checks/cargo-deps): nothing of the workspace's own.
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


# A project's build directory: build/, or target/ (the map renderer's and the bot's projects, their build-logic).
REPORT = re.compile(r'^(?:(.*)/)?(?:build|target)/test-results/([^/]+)/TEST-[^/]*\.xml$')
CARGO_LOG = re.compile(r'^(?:(.*)/)?build/cargo-test/([^/]+)\.log$')
CARGO_RESULT = re.compile(r'^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored', re.M)


def reports(tree):
    """(module dir, task name, file) for each JUnit report under the tree: Gradle's, and the node tests' one file
    (web/frontend's TEST-node.xml)."""
    found = []
    for pattern in ('**/build/test-results/*/TEST-*.xml', '**/target/test-results/*/TEST-*.xml'):
        found += glob.glob(os.path.join(tree, pattern), recursive=True)
    for f in sorted(set(found)):
        rel = os.path.relpath(f, tree)
        if '/.gradle/' in rel or rel.startswith('.gradle/') or '/node_modules/' in rel:
            continue
        m = REPORT.match(rel)
        if m:
            yield m.group(1) or '', m.group(2), f


def cargo_results(tree):
    """(module dir, task name, [tests, failures, errors, skipped], log) for each cargo test task's kept output
    (buildSrc's Cargo.cachedTest: build/cargo-test/<task>.log), summed over its `test result:` lines."""
    for f in sorted(glob.glob(os.path.join(tree, '**/build/cargo-test/*.log'), recursive=True)):
        rel = os.path.relpath(f, tree)
        m = CARGO_LOG.match(rel)
        if not m or '/node_modules/' in rel:
            continue
        n = [0, 0, 0, 0]
        for passed, failed, ignored in CARGO_RESULT.findall(open(f, encoding='utf-8', errors='replace').read()):
            n = [n[0] + int(passed) + int(failed) + int(ignored), n[1] + int(failed), n[2], n[3] + int(ignored)]
        yield m.group(1) or '', m.group(2), n, f


def suite(f):
    """A report's name and counts: its <testsuite>'s attributes, or for a file of many suites (node's junit reporter)
    its test cases counted."""
    with open(f, encoding='utf-8', errors='replace') as h:
        head = h.read(4096)
    if re.search(r'<testsuites\b', head):
        try:
            root = ET.parse(f).getroot()
        except ET.ParseError:
            return None
        cases = list(root.iter('testcase'))
        return {'name': os.path.basename(f)[5:-4], 'tests': str(len(cases)),
                'failures': str(sum(1 for c in cases if c.find('failure') is not None)),
                'errors': str(sum(1 for c in cases if c.find('error') is not None)),
                'skipped': str(sum(1 for c in cases if c.find('skipped') is not None))}
    m = SUITE.search(head)
    if not m:
        return None
    return dict(ATTR.findall(m.group(0)))


def counts(tree):
    n = [0, 0, 0, 0]
    for _, _, f in reports(tree):
        a = suite(f)
        if a:
            n = [x + int(a.get(k, 0)) for x, k in zip(n, ('tests', 'failures', 'errors', 'skipped'))]
    for _, _, c, _ in cargo_results(tree):
        n = [x + y for x, y in zip(n, c)]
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
        for head, task, c, log in cargo_results(d):
            t = task_path(mods, head, task)
            n = per_task.setdefault(t, [0, 0, 0, 0])
            for i in range(4):
                n[i] += c[i]
            if c[1]:
                failures.append((t, '(cargo)', 'failure', f'{c[1]} failed: its output, {os.path.relpath(log, directory)}'))
    cached = set()
    hows = {}
    for d in shard_dirs:
        tsv = os.path.join(d, 'tasks.tsv')
        if os.path.isfile(tsv):
            with open(tsv, encoding='utf-8') as lines:
                for line in lines:
                    f = line.rstrip('\n').split('\t')
                    if len(f) == 4:
                        hows.setdefault(f[0], set()).add(f[3])
                        if f[3] == 'cache':
                            cached.add(f[0])
    print('task                                          tests  failed  errors  skipped')
    for t in sorted(per_task):
        n = per_task[t]
        print(f'{t:44} {n[0]:6}  {n[1]:6}  {n[2]:6}  {n[3]:7}' + ('  from the cache' if t in cached else ''))
        if n[1] or n[2]:
            bad += 1
    for t in sorted(split):
        if per_task.get(t, [0])[0] == 0:
            how = hows.get(t, set())
            if how & {'ran', 'cache', 'up-to-date'}:
                print(f'{t}: split across the shards and run, and no results of it came back')
            else:
                print(f'{t}: split across the shards, and no shard ran it ({", ".join(sorted(how)) or "never reached"})')
            bad += 1
    for line in left_undone(shard_dirs) + dealt_apart(shard_dirs):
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


def left_undone(shard_dirs):
    """A line for each shard that was dealt test classes of a task and did not run it: its tests are missing from the
    counts (a task it needs failed, Gradle stopped first)."""
    out = []
    for d in shard_dirs:
        deal, tsv = os.path.join(d, 'deal.tsv'), os.path.join(d, 'tasks.tsv')
        if not (os.path.isfile(deal) and os.path.isfile(tsv)):
            continue
        shard = os.path.basename(d).rsplit('-', 1)[1]
        dealt = {}
        with open(deal, encoding='utf-8') as lines:
            for line in lines:
                f = line.rstrip('\n').split('\t')
                if len(f) >= 2 and f[0] == shard and ' ' in f[1] and not f[1].endswith(' -'):
                    task = f[1].split(' ', 1)[0]
                    dealt[task] = dealt.get(task, 0) + 1
        hows = {}
        with open(tsv, encoding='utf-8') as lines:
            for line in lines:
                f = line.rstrip('\n').split('\t')
                if len(f) == 4:
                    hows.setdefault(f[0], set()).add(f[3])
        for task in sorted(dealt):
            how = hows.get(task, set())
            if not how & {'ran', 'cache', 'up-to-date', 'failed'}:
                out.append(f'{task}: shard {shard} was dealt {dealt[task]} of its test classes and did not run it '
                           f'({", ".join(sorted(how)) or "never reached"}): their tests are not counted')
    return out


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
    mods = all_projects(tree)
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
CARGO_PROJECTS = (':bot-lang-rs', ':launcher-rs', ':launcher-gui-rs', ':nav-rust', ':rust')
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
            elif '/' in s:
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
# The Java test tasks that run their classes one after another in one JVM (build.gradle.kts gives its test forks to
# `test` and `cabbageTest` alone), by name: their seconds are a shard's whole. None of them is part of `check`.
SERIAL_TESTS = ('browserTest', 'differentialTest', 'soakTest')


def serial(task):
    return task.rpartition(':')[2] in SERIAL_TESTS


def estimate(tree, gradle_args, share=SHARD_SECONDS, most=MAX_SHARDS):
    """(seconds, shards): the work the Gradle arguments ask for by test-times.tsv, and the shards that end it in about
    SHARD_SECONDS each. A project's `build`/`check`/`test` counts its test tasks and its other tasks; a named task its
    own weight and its project's other tasks'; --tests asks for one shard. A test task's seconds count a sixth, as the
    deal counts them, but those of a task that runs in one JVM (SERIAL_TESTS, which no `build` runs) count whole."""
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
            wanted_tests |= {t for t in tests if (a != 'test' or t.endswith(':test')) and not serial(t)}
            continue
        if not a.startswith(':'):
            continue
        p, _, name = a.rpartition(':')
        if p in known:
            wanted_projects.add(p)
            if name in ('build', 'check'):
                wanted_tests |= {t for t in tests if t.rpartition(':')[0] == p and not serial(t)}
            elif a in tests:
                wanted_tests.add(a)
    for x in excluded:
        wanted_tests.discard(x)
    work = sum(tests[t] / (1.0 if serial(t) else 6.0) for t in wanted_tests)
    work += sum(s for t, s in others.items() if t.rpartition(':')[0] in wanted_projects and t not in excluded) / 4.0
    shards = max(1, min(most, -(-int(work) // int(share))))
    return work, shards


FAILED_TASK = re.compile(r"Execution failed for task '(:[^']+)'")


VALUED = ('-x', '--exclude-task', '--tests', '--init-script')


def cargo(tree, gradle_args):
    """Whether a task the Gradle arguments name can run cargo."""
    _, users, _ = project_graph(tree)
    reach = {p for p in CARGO_PROJECTS if p in users}
    todo = list(reach)
    while todo:
        for u in users.get(todo.pop(), ()):
            if u not in reach:
                reach.add(u)
                todo.append(u)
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
        if project == ':' or project in reach:
            return True
    return False


UNIT = re.compile(r'^(.+)-[0-9a-f]{16}$')
DEP_FILE = re.compile(r'^(lib)?(.+)-([0-9a-f]{16})(\.[a-z]+)$')


def cargo_keep(target, tree):
    """Leaves in the cargo target folder only what cargo built of the packages tree/Cargo.lock takes from a registry or a
    git repository: in each profile's folder (one with a .fingerprint/), their fingerprints, their build scripts' folders
    and their libraries in deps/ with each one's dep-info. Every crate of the workspace's own, its tests and binaries,
    the incremental state and every other file go. Prints what stays."""
    import shutil
    with open(os.path.join(tree, 'Cargo.lock'), encoding='utf-8') as f:
        lock = f.read()
    third, own = set(), set()
    for block in lock.split('[[package]]')[1:]:
        name = re.search(r'^name = "([^"]+)"', block, re.M).group(1)
        (third if re.search(r'^source = "(registry|git|sparse)\+', block, re.M) else own).add(name)
    third -= own
    crates = {n.replace('-', '_') for n in third} - {n.replace('-', '_') for n in own}
    profiles = {d for d, dirs, _ in os.walk(target) if '.fingerprint' in dirs}
    above = set()
    for p in profiles:
        q = os.path.dirname(p)
        while q != target:
            above.add(q)
            q = os.path.dirname(q)

    def drop(p):
        if os.path.isdir(p) and not os.path.islink(p):
            shutil.rmtree(p)
        else:
            os.unlink(p)

    def filter_profile(d):
        for e in os.listdir(d):
            p = os.path.join(d, e)
            if e in ('.fingerprint', 'build'):
                for u in os.listdir(p):
                    m = UNIT.match(u)
                    if not m or m.group(1) not in third:
                        drop(os.path.join(p, u))
            elif e == 'deps':
                files = os.listdir(p)
                libs = set()
                for f in files:
                    m = DEP_FILE.match(f)
                    if m and m.group(1) and m.group(2) in crates:
                        libs.add((m.group(2), m.group(3)))
                for f in files:
                    m = DEP_FILE.match(f)
                    if not m or (m.group(2), m.group(3)) not in libs or (not m.group(1) and m.group(4) != '.d'):
                        drop(os.path.join(p, f))
            else:
                drop(p)

    def walk(d):
        for e in os.listdir(d):
            p = os.path.join(d, e)
            if p in profiles:
                filter_profile(p)
            elif p in above and os.path.isdir(p):
                walk(p)
            else:
                drop(p)

    if os.path.isdir(target):
        walk(target)
    for p in sorted(profiles):
        n = sum(1 for f in os.listdir(os.path.join(p, 'deps')) if f.startswith('lib')) \
            if os.path.isdir(os.path.join(p, 'deps')) else 0
        print(f'{os.path.relpath(p, target)}: {n} libraries')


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
    tasks = set()
    for d in shard_dirs:
        for head, task, f in reports(d):
            a = suite(f)
            if a and (int(a.get('failures', 0)) or int(a.get('errors', 0))):
                # The node tests' tasks take no --tests: the whole task runs again.
                if os.path.basename(f) == 'TEST-node.xml':
                    tasks.add(task_path(mods, head, task))
                else:
                    classes.setdefault(task_path(mods, head, task), set()).add(a.get('name', '').split('$')[0])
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


DELTA_RAW = re.compile(rb':(\d+) (\d+) [0-9a-f]+ ([0-9a-f]+) ([A-Z])\d*')


def delta(top, base, tree, out, skip):
    """The tar of the change from base to tree: delta/DELETED, delta/SKIP and tree/<path> for each added or changed
    path (its blob, with its mode; a symlink as one)."""
    import io
    import subprocess
    import tarfile
    import time
    raw = subprocess.run(['git', '-C', top, 'diff-tree', '-r', '-z', '--no-renames', base, tree],
                         check=True, capture_output=True).stdout.split(b'\0')
    skipped = lambda p: any(p == d or p.startswith(d + '/') for d in skip)
    deleted, changed = [], []
    for meta, path in zip(raw[0::2], raw[1::2]):
        m = DELTA_RAW.match(meta)
        if not m:
            continue
        p = path.decode()
        if skipped(p):
            continue
        if m.group(4) == b'D':
            deleted.append(p)
        elif m.group(2) != b'160000':
            changed.append((p, m.group(2).decode(), m.group(3).decode()))
    cat = subprocess.Popen(['git', '-C', top, 'cat-file', '--batch'], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    with tarfile.open(out, 'w', format=tarfile.GNU_FORMAT) as t:
        now = int(time.time())

        def add(name, data, mode=0o644, link=None):
            info = tarfile.TarInfo(name)
            info.mtime = now
            if link is not None:
                info.type, info.linkname = tarfile.SYMTYPE, link
            else:
                info.size, info.mode = len(data), mode
            t.addfile(info, None if link is not None else io.BytesIO(data))
        add('delta/DELETED', b''.join(p.encode() + b'\0' for p in deleted))
        add('delta/SKIP', ''.join(d + '\n' for d in skip).encode())
        for p, mode, sha in changed:
            cat.stdin.write(sha.encode() + b'\n')
            cat.stdin.flush()
            header = cat.stdout.readline().split()
            if len(header) != 3 or header[1] != b'blob':
                sys.exit(f'delta: {p} is no blob in the checkout')
            data = cat.stdout.read(int(header[2]))
            cat.stdout.read(1)
            if mode == '120000':
                add('tree/' + p, b'', link=data.decode())
            else:
                add('tree/' + p, data, 0o755 if mode == '100755' else 0o644)
    cat.stdin.close()
    cat.wait()
    print(f'{len(changed)} changed, {len(deleted)} deleted')


def apply(delta_dir, tree):
    """The delta at delta_dir over tree: its deleted paths removed (and the folders they leave empty), each of its
    files put at its path, over a file, a symlink or a folder there."""
    import shutil
    tree = os.path.realpath(tree)

    def inside(rel):
        if not rel or rel.startswith('/') or '..' in rel.split('/') or '\0' in rel:
            sys.exit(f'apply: no path of the tree: {rel!r}')
        return os.path.join(tree, rel)

    def clear(at):
        if os.path.islink(at) or os.path.isfile(at):
            os.unlink(at)
        elif os.path.isdir(at):
            shutil.rmtree(at)

    deleted = [p for p in open(os.path.join(delta_dir, 'delta', 'DELETED'), 'rb').read().decode().split('\0') if p]
    for rel in deleted:
        at = inside(rel)
        clear(at)
        d = os.path.dirname(at)
        while d != tree and os.path.isdir(d) and not os.listdir(d):
            os.rmdir(d)
            d = os.path.dirname(d)
    src = os.path.join(delta_dir, 'tree')
    n = 0
    for d, dirs, files in os.walk(src):
        for name in files + [x for x in dirs if os.path.islink(os.path.join(d, x))]:
            f = os.path.join(d, name)
            rel = os.path.relpath(f, src)
            at = inside(rel)
            parent = os.path.dirname(at)
            # A path the base has as a file where the change has a folder.
            q = parent
            while q != tree and not os.path.isdir(q):
                if os.path.lexists(q):
                    os.unlink(q)
                    break
                q = os.path.dirname(q)
            os.makedirs(parent, exist_ok=True)
            if os.path.lexists(at):
                clear(at)
            os.replace(f, at)
            n += 1
    print(f'the change applied: {n} file(s) put in place, {len(deleted)} deleted')


def main():
    a = sys.argv[1:]
    if a[:1] == ['affected'] and len(a) == 2:
        full, mine, tasks, why = affected(a[1], [p.strip() for p in sys.stdin])
        for p, w in sorted(why.items()):
            print(f'# {p}: {w}', file=sys.stderr)
        print('FULL' if full else ' '.join(tasks))
        return
    if a[:1] == ['estimate'] and len(a) >= 2:
        rest, share, most = a[2:], SHARD_SECONDS, MAX_SHARDS
        while rest[:1] in (['--share'], ['--max']):
            if rest[0] == '--share':
                share = float(rest[1])
            else:
                most = int(rest[1])
            rest = rest[2:]
        work, shards = estimate(a[1], rest, share, most)
        print(f'{shards} {work:.0f}')
        return
    if a[:1] == ['failed'] and len(a) == 2:
        print('\0'.join(failed(a[1])))
        return
    if a[:1] == ['args'] and len(a) == 4:
        args(a[1], a[2], a[3])
        return
    if a[:1] == ['cargo'] and len(a) == 3:
        with open(a[2], encoding='utf-8') as f:
            sys.exit(0 if cargo(a[1], [x for x in f.read().split('\0') if x]) else 1)
    if a[:1] == ['cargo-keep'] and len(a) == 3:
        cargo_keep(os.path.realpath(a[1]), a[2])
        return
    if a[:1] == ['delta'] and len(a) >= 5:
        delta(a[1], a[2], a[3], a[4], a[5:])
        return
    if a[:1] == ['apply'] and len(a) == 3:
        apply(a[1], a[2])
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

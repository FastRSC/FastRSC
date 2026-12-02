#!/usr/bin/env python3
"""Upstream citations across an upstream bump (docs/upstream-tracking.md).

Every claim about upstream in fastrsc cites `File.java:line` at the pinned commit. This tool reads every citation in a
fastrsc tree, resolves it to a file of upstream's tree at the old pin, and follows it through upstream's diff to the
new pin. The citations are also the map from upstream's files to fastrsc's: a fastrsc file that cites lines upstream
changed has to be read again.

    citations.py --upstream <repo> --from <A> --to <B> [--root <fastrsc tree>] report
    citations.py ... map <upstream path>...      which fastrsc files cite these upstream files, and where
    citations.py ... files                       each upstream file changed A..B and what in fastrsc stands for it
    citations.py ... entries                     the entries whose upstream lines changed: U-numbers of
                                                 docs/upstream-bugs.md, rows of content-port.md §5.6, design §2
    citations.py ... rewrite                     move every citation whose lines upstream only shifted

A citation is `Path.java:N`, `Path.java:N-M`, and the bare `:N` or `:N-M` that follow it in the same paragraph or
comment (`(LoginPacketHandler.java:836-838, :776)`). Paths resolve by suffix in upstream's tree (`constants/Skills.java`
picks one of the two `Skills.java`), with the docs' shorthands: `P/` is the plugin package root, `S/` the core's, `M/`
the members' quests, `src/` and `plugins/` are under `server/`, and `.../` elides a path.

Each cited range, A to B, is one of:
  same     no hunk touches the file before or inside the range
  moved    lines added or removed above it only: same text, new numbers (`rewrite` applies them)
  changed  a hunk overlaps the range or inserts inside it: read upstream's change, then the fastrsc code citing it
  deleted  the file is gone at B (a rename is followed)
Resolution failures, reported apart: `ambiguous` (two files fit), `invalid` (the range is past the file's end at A: the
citation was already wrong, or a bare `:N` taken for the wrong file), `reference` (preceded by "reference": the
reference's lines, which move with its rebase, not with upstream), `elsewhere` (not an upstream file: fastrsc's own or
the bot's).

Reads git only (`ls-tree`, `diff`, `cat-file`); writes nothing but the cited files, and those only under `rewrite`.
"""
import argparse
import collections
import os
import re
import subprocess
import sys

SCANNED = ('.java', '.md', '.tsv', '.csv', '.kts', '.conf', '.txt', '.sh', '.py')
PLUGIN_ROOT = 'server/plugins/com/openrsc/server/plugins/'
CORE_ROOT = 'server/src/com/openrsc/server/'
CITE = re.compile(r'(?<![\w$])((?:\.\.\./)?(?:[\w$.-]+/)*[\w$]+\.java):(\d+)(?:-(\d+))?')
BARE = re.compile(r'(?<=[\s`(,;\[])(:)(\d+)(?:-(\d+))?(?![\w.:])')


def git(repo, *args):
    return subprocess.run(['git', '-C', repo, *args], check=True, capture_output=True, text=True,
                          errors='replace').stdout


class Tree:
    """Upstream's .java files at one commit, findable by path suffix, with line counts on demand."""

    def __init__(self, repo, rev):
        self.repo, self.rev = repo, rev
        self.paths = [p for p in git(repo, 'ls-tree', '-r', '--name-only', rev).splitlines() if p.endswith('.java')]
        self.by_name = collections.defaultdict(list)
        for p in self.paths:
            self.by_name[p.rsplit('/', 1)[-1]].append(p)
        self.lengths = {}

    def length(self, path):
        if path not in self.lengths:
            self.lengths[path] = git(self.repo, 'cat-file', '-p', f'{self.rev}:{path}').count('\n')
        return self.lengths[path]

    def resolve(self, cited, line, mirror=None):
        """(status, path): ok, ambiguous or elsewhere. A content-api or content file citing its own upstream file by
        name (`Skills.java:239` in `content/api/constants/Skills.java`) means the file it mirrors."""
        forms = [cited]
        if cited.startswith('P/'):
            forms = [PLUGIN_ROOT + cited[2:]]
        elif cited.startswith('S/'):
            forms = [CORE_ROOT + cited[2:]]
        elif cited.startswith('M/'):
            forms = [PLUGIN_ROOT + 'authentic/quests/members/' + cited[2:]]
        elif cited.startswith('.../'):
            forms = [cited[4:]]
        elif cited.startswith('src/'):
            forms = ['server/' + cited]
        elif cited.startswith('plugins/'):
            forms = ['server/' + cited, PLUGIN_ROOT + cited[len('plugins/'):]]
        elif cited.startswith('server/'):
            forms = [cited]
        found = []
        for f in forms:
            name = f.rsplit('/', 1)[-1]
            found = [p for p in self.by_name.get(name, []) if p == f or p.endswith('/' + f)]
            if found:
                break
        if len(found) > 1:
            server = [p for p in found if p.startswith('server/')]
            found = server or found
        if len(found) > 1 and mirror in found:
            found = [mirror]
        if len(found) > 1:
            fits = [p for p in found if line <= self.length(p)]
            found = fits if fits else found
        if not found:
            return 'elsewhere', None
        if len(found) > 1:
            return 'ambiguous', found
        return 'ok', found[0]


class Diff:
    """Upstream's change A to B per file: renames, deletions, and each hunk's old and new spans (-U0)."""

    def __init__(self, repo, a, b):
        self.renamed, self.deleted, self.added, self.hunks = {}, set(), set(), collections.defaultdict(list)
        for line in git(repo, 'diff', '-M', '--name-status', a, b).splitlines():
            parts = line.split('\t')
            if parts[0].startswith('R'):
                self.renamed[parts[1]] = parts[2]
            elif parts[0] == 'D':
                self.deleted.add(parts[1])
            elif parts[0] == 'A':
                self.added.add(parts[1])
        current = None
        for line in git(repo, 'diff', '-M', '-U0', a, b, '--', '*.java').splitlines():
            if line.startswith('--- '):
                current = line[6:] if line.startswith('--- a/') else None
            elif line.startswith('@@') and current:
                m = re.match(r'@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@', line)
                old_start, old_n = int(m[1]), int(m[2]) if m[2] is not None else 1
                new_start, new_n = int(m[3]), int(m[4]) if m[4] is not None else 1
                self.hunks[current].append((old_start, old_n, new_start, new_n))
        self.changed = set(self.hunks) | self.deleted | set(self.renamed)

    def follow(self, path, start, end):
        """(status, new path, new start, new end, overlapping hunks) for lines start..end of path at A."""
        if path in self.deleted:
            return 'deleted', None, None, None, []
        new_path = self.renamed.get(path, path)
        shift, hit = 0, []
        for old_start, old_n, new_start, new_n in self.hunks.get(path, []):
            if old_n == 0:
                # An insertion after old line old_start.
                if old_start < start:
                    shift += new_n
                elif old_start < end:
                    hit.append((old_start, old_n, new_start, new_n))
            else:
                old_end = old_start + old_n - 1
                if old_end < start:
                    shift += new_n - old_n
                elif old_start <= end:
                    hit.append((old_start, old_n, new_start, new_n))
        if hit:
            return 'changed', new_path, None, None, hit
        status = 'moved' if shift or new_path != path else 'same'
        return status, new_path, start + shift, end + shift, []


Citation = collections.namedtuple('Citation', 'file line col text cited start end status path')
REFERENCE = re.compile(r'[Rr]eference(?:\'s)? `?$')


def mirror(rel):
    """The upstream file a content-api or content file stands for, by its package path."""
    for root, up in (('content-api/src/main/java/fastrsc/content/api/', CORE_ROOT),
                     ('content-api/src/generated/java/fastrsc/content/api/', CORE_ROOT),
                     ('content/src/main/java/fastrsc/content/plugins/', PLUGIN_ROOT)):
        if rel.startswith(root):
            return up + rel[len(root):]
    return None


def tracked(root):
    out = subprocess.run(['git', '-C', root, 'ls-files'], check=True, capture_output=True, text=True).stdout
    return [p for p in out.splitlines() if p.endswith(SCANNED)]


def scan(root, tree):
    """Every citation in the fastrsc tree, resolved against upstream at A."""
    found = []
    for rel in tracked(root):
        try:
            text = open(os.path.join(root, rel), encoding='utf-8').read()
        except (UnicodeDecodeError, FileNotFoundError):
            continue
        java = rel.endswith('.java')
        own = mirror(rel)
        last = None
        for n, line in enumerate(text.split('\n'), 1):
            stripped = line.strip()
            if not stripped or (java and not (stripped.startswith(('*', '/*', '//')) or '//' in line)):
                last = None
            tokens = [(m.start(), m.group(0), m.group(1), m.group(2), m.group(3)) for m in CITE.finditer(line)]
            spans = [(s, s + len(t)) for s, t, *_ in tokens]
            if tokens or last:
                for m in BARE.finditer(line):
                    if not any(a <= m.start() < b for a, b in spans):
                        tokens.append((m.start(), m.group(0), None, m.group(2), m.group(3)))
            for col, whole, cited, s, e in sorted(tokens):
                if cited is None:
                    if last is None:
                        continue
                    cited = last
                last = cited
                start, end = int(s), int(e) if e else int(s)
                if REFERENCE.search(line[max(0, col - 12):col]):
                    found.append(Citation(rel, n, col, whole, cited, start, end, 'reference', None))
                    continue
                status, path = tree.resolve(cited, start, own)
                if status == 'ok' and (end > tree.length(path) or end < start):
                    status = 'invalid'
                found.append(Citation(rel, n, col, whole, cited, start, end, status, path))
    return found


def follow_all(citations, diff):
    out = []
    for c in citations:
        if c.status != 'ok':
            out.append((c, c.status, None, None, None, []))
            continue
        status, new_path, ns, ne, hit = diff.follow(c.path, c.start, c.end)
        out.append((c, status, new_path, ns, ne, hit))
    return out


def report(results, out):
    counts = collections.Counter(r[1] for r in results)
    print('citations: ' + ', '.join(f'{k} {counts[k]}' for k in
                                    ('same', 'moved', 'changed', 'deleted', 'invalid', 'ambiguous', 'reference', 'elsewhere')),
          file=out)
    by_file = collections.defaultdict(list)
    for r in results:
        if r[1] in ('changed', 'deleted'):
            by_file[r[0].file].append(r)
    print(f'\nfastrsc files to read again: {len(by_file)} (their citations into lines upstream changed)', file=out)
    for f in sorted(by_file):
        print(f'  {f}', file=out)
        for c, status, new_path, _, _, hit in by_file[f]:
            spans = ', '.join(f'-{a},{b} +{c2},{d}' for a, b, c2, d in hit) if hit else ''
            print(f'    {c.line}: {c.path}:{c.start}' + (f'-{c.end}' if c.end != c.start else '')
                  + f'  {status}' + (f'  hunks {spans}' if spans else ''), file=out)
    bad = [r for r in results if r[1] in ('invalid', 'ambiguous')]
    if bad:
        print(f'\nunresolved at A: {len(bad)}', file=out)
        for c, status, *_ in bad:
            print(f'  {c.file}:{c.line}: {c.text} ({c.cited})  {status}', file=out)


def files(root, results, diff, out):
    """Each upstream file changed A..B under server/, with what in fastrsc stands for it: the codemod's output of a
    plugin, a core file the codemod takes whole, the facade's hand-ported mirror, and every fastrsc file citing it (*
    where a cited range changed). A file nothing stands for is UNMAPPED."""
    ported = set()
    listed = os.path.join(root, 'content/src/main/ported.txt')
    if os.path.exists(listed):
        ported = {'server/plugins/' + l.strip() for l in open(listed) if l.strip()}
    citing = collections.defaultdict(dict)
    for c, status, *_ in results:
        if isinstance(c.path, str):
            citing[c.path][c.file] = citing[c.path].get(c.file, False) or status in ('changed', 'deleted')
    changed = sorted(p for p in diff.changed if p.endswith('.java') and p.startswith('server/'))
    unmapped = 0
    for p in changed:
        stands = []
        if p in ported:
            stands.append('codemod')
        if p.startswith(CORE_ROOT):
            rel = p[len(CORE_ROOT):]
            if os.path.exists(os.path.join(root, 'content-api/src/generated/java/fastrsc/content/api', rel)):
                stands.append('taken whole')
            if os.path.exists(os.path.join(root, 'content-api/src/main/java/fastrsc/content/api', rel)):
                stands.append('facade')
        cites = citing.get(p, {})
        if not stands and not cites:
            unmapped += 1
        tag = ', '.join(stands) if stands else ('cited' if cites else 'UNMAPPED')
        print(f'{p}  [{tag}]', file=out)
        for f in sorted(cites):
            print(f'    {"*" if cites[f] else " "} {f}', file=out)
    print(f'{len(changed)} upstream files changed, {unmapped} unmapped', file=out)
    added = collections.Counter(os.path.dirname(p) for p in diff.added if p.startswith('server/'))
    print(f'{sum(added.values())} files added under server/, by directory:', file=out)
    for d, n in sorted(added.items()):
        print(f'  {n:5} {d}', file=out)


ENTRY = re.compile(r'^(?:### |\| |\d+\. \*\*)(U\d+)\b')


def entries(root, results, out):
    """Which catalogued bugs and deviations cite lines upstream changed: candidates for "fixed upstream"."""
    hits = collections.defaultdict(set)
    for c, status, *_ in results:
        if status not in ('changed', 'deleted'):
            continue
        if c.file == 'docs/upstream-bugs.md' or c.file == 'docs/upstream-bugs-triage.md':
            lines = open(os.path.join(root, c.file), encoding='utf-8').read().split('\n')
            for n in range(c.line - 1, -1, -1):
                m = ENTRY.match(lines[n])
                if m:
                    hits[m[1]].add(f'{c.file}:{c.line} {c.path.rsplit("/", 1)[-1]}:{c.start}'
                                   + (f'-{c.end}' if c.end != c.start else ''))
                    break
                if lines[n].startswith('## '):
                    break
        elif c.file in ('docs/content-port.md', 'docs/2026-11-13-design.md'):
            line = open(os.path.join(root, c.file), encoding='utf-8').read().split('\n')[c.line - 1]
            for u in re.findall(r'\bU\d+\b', line) or ['(no U-number)']:
                hits[u].add(f'{c.file}:{c.line} {c.path.rsplit("/", 1)[-1]}:{c.start}'
                            + (f'-{c.end}' if c.end != c.start else ''))
    for u in sorted(hits, key=lambda k: (not k.startswith('U'), int(k[1:]) if k[1:].isdigit() else 0)):
        print(u, file=out)
        for h in sorted(hits[u]):
            print(f'  {h}', file=out)


def rewrite(root, results, out):
    """Moves each `moved` citation in place. One whose file upstream renamed is left, to be renamed by hand."""
    edits = collections.defaultdict(list)
    for c, status, new_path, ns, ne, _ in results:
        if status == 'moved' and new_path == c.path:
            nums = f'{ns}-{ne}' if c.end != c.start else f'{ns}'
            new_text = c.text[:c.text.rindex(':') + 1] + nums
            edits[c.file].append((c.line, c.col, c.text, new_text))
    for rel, es in sorted(edits.items()):
        p = os.path.join(root, rel)
        lines = open(p, encoding='utf-8').read().split('\n')
        for line, col, old, new in sorted(es, key=lambda e: (e[0], -e[1])):
            s = lines[line - 1]
            assert s[col:col + len(old)] == old, (rel, line, old)
            lines[line - 1] = s[:col] + new + s[col + len(old):]
        open(p, 'w', encoding='utf-8').write('\n'.join(lines))
        print(f'{rel}: {len(es)} moved', file=out)


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ap.add_argument('--upstream', required=True, help="upstream's git repository (read only)")
    ap.add_argument('--from', dest='a', required=True, help='the pin the citations are at')
    ap.add_argument('--to', dest='b', required=True, help='the new pin')
    ap.add_argument('--root', default='.', help='the fastrsc tree (default: here)')
    ap.add_argument('command', choices=('report', 'map', 'files', 'entries', 'rewrite'))
    ap.add_argument('paths', nargs='*')
    args = ap.parse_args()
    tree = Tree(args.upstream, args.a)
    diff = Diff(args.upstream, args.a, args.b)
    results = follow_all(scan(args.root, tree), diff)
    if args.command == 'report':
        report(results, sys.stdout)
    elif args.command == 'map':
        for want in args.paths:
            hits = [r for r in results if isinstance(r[0].path, str) and (r[0].path == want or r[0].path.endswith('/' + want))]
            print(f'{want}: {len(hits)} citations in {len({r[0].file for r in hits})} files')
            for c, status, *_ in hits:
                print(f'  {c.file}:{c.line}  :{c.start}' + (f'-{c.end}' if c.end != c.start else '') + f'  {status}')
    elif args.command == 'files':
        files(args.root, results, diff, sys.stdout)
    elif args.command == 'entries':
        entries(args.root, results, sys.stdout)
    else:
        rewrite(args.root, results, sys.stdout)


if __name__ == '__main__':
    main()

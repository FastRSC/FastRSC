"""classify.py <run dir> [--worktree <fastrsc tree>] [--slices N]: sorts every line of fastrsc's that no clean replay ran
(report.sh's proof tier), and the missed branches of the lines one did, into

  a           reachable by a player on a live conf (deploy/radium.conf, deploy/kimchi.conf)
  a-seasonal  Coleslaw's seasonal events, whose flags both live confs have off and an operator turns on for a season
  b           staff only
  c           unreachable or out of scope: an Unreachable guard or a refusal (docs/unbuilt.md), ops code outside the
              game, the harness, a condition false on both live confs (settings a live boot refuses among them), a
              trigger whose predicate is, a dated window long past, a method nothing names, legacy-protocol code whose
              twin in another family a clean replay runs

and sets each range of (a) and (b) beside the upstream lines it ports at 273e630b6 and whether the reference's coverage
union ran them:
  content     the codemod's output, line by line against upstream's plugin (a diff of the two texts); the range also
              lists the facade and engine members its bytecode calls, each with its own proof coverage
  facade      the same-named methods of the upstream file it mirrors, with the method's own citations
  the rest    the File.java:line citations in the enclosing method and its Javadoc (tools/upstream/citations.py), or none

The union is round eight's (docs/coverage.md: every custom-protocol corpus, at 11159a03b) with the translated corpora's
(round five, clients); upstream's lines are followed to 11159a03b through the reference's diff, and a line the
reference patched counts as neither.

Writes in the run dir: lines.tsv (every line and partly covered line, classified), ranges.tsv (every range),
worklist.tsv ((a) and (b) ranges, each with its slice), slices/NN.tsv and slices.txt, classify.txt (the totals).
Columns of worklist.tsv:
  slice area module file method lines kind uncovered missed_branches category why upstream upstream_from ref_covered
  upstream_ran calls notclean diff tests
ref_covered is k/n: of the counterpart's n code lines the union ran k; upstream_ran is "line:<n>" where the own
counterparts of n of a content range's lines ran, "method" where some line of a facade or engine counterpart did. notclean, diff and tests count the
range's lines (or, for a branch row, its lines with more branches) that the non-clean replays, the differential tests
and the unit and live tests run.
"""
import argparse
import bisect
import collections
import difflib
import json
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

# tools/upstream keeps a compiled citations module in git: importing it must not rewrite it.
sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import gates  # noqa: E402

sys.path.insert(0, os.path.join(HERE, "..", "upstream"))
import citations  # noqa: E402

HOME = os.path.expanduser("~")
UPSTREAM = os.path.join(HOME, "projects/openrsc/openrsc-upstream")
PIN = "273e630b6"
REFERENCE = os.path.join(HOME, "projects/openrsc/fastrsc-reference")
REF_REV = "11159a03b"
DATA = os.environ.get("FASTRSC_DATA", os.path.expanduser("~/projects/openrsc/fastrsc-data"))
UNION = os.path.join(HOME, "projects/openrsc/fastrsc-corpus/11159a03b-5e5c7a8b1-explorer8/coverage")
LEGACY = os.path.join(DATA, "scratch/explorer235/cov/out/after-ref/core.xml")
JAVAP = os.path.join(HOME, ".asdf/installs/java/temurin-27.0.1+0/bin/javap")
MODULES = ["content-api", "server", "net", "prelogin", "content", "world", "backbone"]
TIERS = ["proof", "replays", "diff", "tests"]
CONTENT = "fastrsc/content/plugins/"
FACADE = ("fastrsc/content/api/", "fastrsc/content/runtime/", "fastrsc/server/", "fastrsc/world/")
CONSTANTS = "fastrsc/content/api/constants/"

# (pattern on the class-file path, category, why); None passes the file on to the other rules. First match wins.
PATHS = [
    (r"^fastrsc/content/plugins/retro/npcs/Guide\.java$", None, None),
    (r"^fastrsc/content/plugins/retro/", "c", "other confs: 2001scape (retro)"),
    (r"/TestSetup\.java$", "c", "harness: the test fixtures (test_capability)"),
    (r"^fastrsc/content/plugins/authentic/commands/(Admins|Moderator|SuperModerator|PlayerModerator|Event|Development)"
     r"\.java$", "b", "staff commands"),
    (r"^fastrsc/content/plugins/custom/npcs/(PointsStore|AuburysRunesOpenPk|LundailOpenPk|PkBot|[A-Za-z]*OpenPk)\.java$",
     "c", "other confs: OpenPK"),
    (r"^fastrsc/content/plugins/custom/(minigames|itemactions)/pets/", "c", "other confs: pets (want_pets)"),
    (r"^fastrsc/content/plugins/custom/minigames/(micetomeetyou/|estersbunnies/|ABoneToPick|ArmyOfObscurity|"
     r"ALumbridgeCarol)", "s", "Coleslaw's seasonal events"),
    (r"^fastrsc/server/(embed|digest)/", "c", "harness: the embedding contract and the replay digest"),
    (r"^fastrsc/backbone/embed/", "c", "harness: the embedded deployment"),
    (r"^fastrsc/server/(ops|audit)/", "c", "ops: metrics, the audit log, event sinks"),
    (r"^fastrsc/server/(Main|DataRootTool|DataRootManifest|LiveCheck|ServerLog)\.java$", "c", "ops: the boot and its tools"),
    (r"^fastrsc/server/login/RsaKeyTool\.java$", "c", "ops: the boot and its tools"),
    (r"^fastrsc/backbone/(admin|importer)/", "c", "ops: the admin API and the importer"),
    (r"^fastrsc/backbone/(Main|ClientPointerTool|DeploymentConfig)\.java$", "c", "ops: the boot and its tools"),
    (r"^fastrsc/content/runtime/UnsupportedCommands\.java$", "c", "refusal: an unsupported staff command (docs/deploy.md)"),
    (r"^fastrsc/server/Countdown\.java$", "b", "staff: the stop countdown"),
    (r"^fastrsc/server/(social/StaffOrder|persist/StaffIndex)\.java$", "b", "staff: orders across worlds"),
]
SEASONAL = {"abonetopick", "alumbridgecarol", "armyofobscurity", "estersbunniesevent", "micetomeetyouevent",
            "wantmicetomeetyounorats"}
GROUPS = "game|client|retro|custom|party|discord|bank|kills|checks|events|database"
STAFF = re.compile(r"(?:[\w.()]*\.)?(isAdmin|isMod|isDev|isEvent|isSuperMod|isPlayerMod|hasElevatedPriveledges|"
                   r"hasElevatedPrivileges|isOwner|isDeveloper|isModerator|isStaff)\(\)")
HARNESS = re.compile(r"\b(lockstep|LOCKSTEP|testCapability)\b")


# ---------------------------------------------------------------- conditions

def atom(e, conf):
    """A flag's value on conf, or None: content's config().X, the engine's config.<group>().x() and its local aliases,
    and the lockstep and test-capability settings (both false on a live boot)."""
    m = re.fullmatch(r"(?:[\w.()\[\]]*?(?:config|getConfig|getServerConfig)\(\)\.)([A-Z][A-Z0-9_]+)", e)
    if not m:
        m = re.fullmatch(r"[\w.()]*?\b(?:%s)\(\)\.(\w+)\(\)" % GROUPS, e)
    if not m:
        m = re.fullmatch(r"(?:c|cfg|conf|config|%s)\.(\w+)\(\)" % GROUPS, e)
    if m:
        v = conf.get(m.group(1).replace("_", "").lower())
        return v if isinstance(v, bool) else None
    if re.fullmatch(r"(?:[\w.()]*\.)?(?:lockstep(?:\(\))?|LOCKSTEP)", e):
        return conf["__lockstep"]
    if re.fullmatch(r"(?:[\w.()]*\.)?testCapability(?:\(\))?", e):
        return conf["__test"]
    return None


TOKENS = re.compile(r"[()\[\]{}]|\|\||&&|\?")
PARENS = re.compile(r"[()]")


def split_top(s, op):
    """gates.split_top by a scan of the brackets and operators only."""
    parts, depth, start = [], 0, 0
    for m in TOKENS.finditer(s):
        t = m.group(0)
        if t in "([{":
            depth += 1
        elif t in ")]}":
            depth -= 1
        elif t == op and depth == 0:
            parts.append(s[start:m.start()])
            start = m.end()
    parts.append(s[start:])
    return parts


def closes_at_end(s):
    """Whether the parenthesis s opens with closes at its last character."""
    depth = 0
    for m in PARENS.finditer(s):
        depth += 1 if m.group(0) == "(" else -1
        if depth == 0:
            return m.start() == len(s) - 1
    return False


EV_MEMO = {}


def ev(s, conf, staff):
    """Kleene value of a Java condition on conf; staff False takes every rank test as false."""
    k = (s, id(conf), staff)
    if k not in EV_MEMO:
        EV_MEMO[k] = ev1(s.strip(), conf, staff)
    return EV_MEMO[k]


def ev1(s, conf, staff):
    if not s or ("?" in s and len(split_top(s, "?")) > 1):
        return None
    ors = split_top(s, "||")
    if len(ors) > 1:
        vals = [ev(p, conf, staff) for p in ors]
        return True if True in vals else (False if all(v is False for v in vals) else None)
    ands = split_top(s, "&&")
    if len(ands) > 1:
        vals = [ev(p, conf, staff) for p in ands]
        return False if False in vals else (True if all(v is True for v in vals) else None)
    if s.startswith("!") and not s.startswith("!="):
        v = ev(s[1:], conf, staff)
        return None if v is None else not v
    if s.startswith("(") and closes_at_end(s):
        return ev(s[1:-1], conf, staff)
    e = s.replace(" ", "")
    v = atom(e, conf)
    if v is not None:
        return v
    if staff is False and STAFF.fullmatch(e):
        return False
    return None


FALSE_MEMO = {}


def every_false(cond, confs, staff):
    if not cond:
        return False
    k = (cond, tuple(id(c) for c in confs), staff)
    if k not in FALSE_MEMO:
        FALSE_MEMO[k] = all(ev(cond, c, staff) is False for c in confs)
    return FALSE_MEMO[k]


def conj(heads):
    return " && ".join(f"({c})" for c in (gates.cond_of(h) for h in heads) if c)


def block_conds(src_lines, b, mname):
    """The condition under which the predicate mname can return anything but false: the OR of each return's enclosing
    conditions with its expression."""
    out = []
    for ln in range(1, len(src_lines) + 1):
        heads = b.get(ln, [])
        ms = [h for h in heads if h[1] == "method"]
        if not ms or not re.search(r"\b" + mname + r"\s*\(", ms[-1][0]):
            continue
        m = re.match(r"^\s*return\s+(.*?);\s*$", src_lines[ln - 1])
        if m:
            e = m.group(1)
            if e.strip() == "false":
                continue
            c = conj([h for h in heads if h[1] not in ("method", "other")])
            out.append(f"({c}) && ({e})" if c else e)
    return " || ".join(f"({x})" for x in out) if out else None


# ---------------------------------------------------------------- sources

def method_name(header):
    h = re.sub(r"@\w+(?:\.\w+)*(?:\([^()]*\))?", " ", header)
    m = re.search(r"\b([A-Za-z_$][\w$]*)\s*\(", h)
    return m.group(1) if m else "?"


class Source:
    """One Java file: its stripped lines, each line's open blocks (gates.blocks), and each line's innermost method."""

    def __init__(self, text):
        self.text = text
        self.raw = text.split("\n")
        self.lines = gates.strip(text).split("\n")
        self.b = gates.blocks(text)
        self.meth = {}
        for ln in range(1, len(self.lines) + 1):
            ms = [h for h in self.b.get(ln, []) if h[1] == "method"]
            self.meth[ln] = (method_name(ms[-1][0]), ms[-1][2]) if ms else None
        # A method's header line belongs to it.
        for ln in range(1, len(self.lines) + 1):
            nxt = self.meth.get(ln + 1)
            if nxt and nxt[1] == ln:
                self.meth[ln] = nxt
        self.spans = collections.defaultdict(list)
        for ln, m in self.meth.items():
            if m:
                self.spans[m].append(ln)

    def method(self, ln):
        return self.meth.get(ln) or ("(class body)", 0)

    def span(self, m):
        """The lines of method m, with the Javadoc, comments and annotations just above its header."""
        lines = self.spans.get(m, [])
        if not lines:
            return []
        start = min(lines)
        k = start - 1
        while k >= 1 and re.match(r"^\s*(\*|/\*|//|@)", self.raw[k - 1]):
            k -= 1
        return list(range(k + 1, max(lines) + 1))

    def methods_named(self, name):
        return [m for m in self.spans if m[0] == name]


def statement_lines(src, pattern):
    """The lines of every statement that starts where pattern matches, through its closing semicolon."""
    out = set()
    for i, line in enumerate(src.lines, 1):
        if not re.search(pattern, line):
            continue
        depth, j = 0, i
        while j <= len(src.lines):
            out.add(j)
            seg = src.lines[j - 1]
            done = False
            for ch in seg[re.search(pattern, seg).start() if j == i else 0:]:
                depth += ch == "("
                depth -= ch == ")"
                if ch == ";" and depth <= 0:
                    done = True
                    break
            if done:
                break
            j += 1
    return out


# ---------------------------------------------------------------- reports

def read_report(path):
    """({source key: {line: (mi, ci, mb, cb)}}, {class: [(method, desc, line, missed lines, covered lines)]})."""
    files, methods = {}, collections.defaultdict(list)
    if not os.path.exists(path):
        return None, None
    for pkg in ET.parse(path).getroot().iter("package"):
        for cls in pkg.findall("class"):
            for m in cls.findall("method"):
                c = {x.get("type"): (int(x.get("missed")), int(x.get("covered"))) for x in m.findall("counter")}
                methods[cls.get("name")].append((m.get("name"), m.get("desc"), int(m.get("line") or 0),
                                                 *c.get("LINE", (0, 0))))
        for sf in pkg.findall("sourcefile"):
            files[pkg.get("name") + "/" + sf.get("name")] = {
                int(l.get("nr")): (int(l.get("mi")), int(l.get("ci")), int(l.get("mb")), int(l.get("cb")))
                for l in sf.findall("line")}
    return files, methods


# ---------------------------------------------------------------- upstream and the reference's union

class Union:
    """The reference's coverage union at 11159a03b, read by upstream path and line at 273e630b6."""

    def __init__(self):
        self.code, self.unc, self.legacy = {}, {}, collections.defaultdict(set)
        for name in ("core", "content"):
            for k, v in json.load(open(os.path.join(UNION, f"union-{name}.json")))["files"].items():
                self.unc[k] = set(v["unc"])
        for xml in ("core.xml", "plugins.xml"):
            for k, lines in read_report(os.path.join(UNION, xml))[0].items():
                self.code[k] = set(lines)
        if os.path.exists(LEGACY):
            for k, lines in read_report(LEGACY)[0].items():
                self.legacy[k] = {n for n, v in lines.items() if v[1] > 0}
        self.diff = citations.Diff(REFERENCE, PIN, REF_REV)
        self.memo = {}

    @staticmethod
    def key(upath):
        for root in ("server/src/", "server/plugins/"):
            if upath.startswith(root):
                return upath[len(root):]
        return None

    def line(self, upath, n):
        """'cov', 'unc', 'patched' (the reference changed it), or None (no code there, or outside the server)."""
        k = (upath, n)
        if k not in self.memo:
            key = self.key(upath)
            if key is None or key not in self.code:
                self.memo[k] = None
            else:
                status, _, ns, _, _ = self.diff.follow(upath, n, n)
                if status in ("changed", "deleted"):
                    self.memo[k] = "patched"
                elif ns not in self.code[key]:
                    self.memo[k] = None
                else:
                    self.memo[k] = "cov" if ns not in self.unc.get(key, ()) or ns in self.legacy[key] else "unc"
        return self.memo[k]

    def count(self, spans):
        """(code lines, covered) over [(upstream path, line)...]."""
        n = k = 0
        for upath, ln in set(spans):
            s = self.line(upath, ln)
            if s in ("cov", "unc"):
                n += 1
                k += s == "cov"
        return n, k


def short(upath):
    for root, tag in ((citations.PLUGIN_ROOT, "P/"), (citations.CORE_ROOT, "S/")):
        if upath.startswith(root):
            return tag + upath[len(root):]
    return upath


def spans_text(spans):
    """'S/a/B.java:1-4,9; P/c/D.java:7' from [(path, line)...]."""
    by = collections.defaultdict(list)
    for p, n in spans:
        by[p].append(n)
    out = []
    for p in sorted(by):
        ns = sorted(set(by[p]))
        runs, s = [], ns[0]
        for a, b in zip(ns, ns[1:] + [None]):
            if b != a + 1:
                runs.append(f"{s}" if s == a else f"{s}-{a}")
                s = b
        out.append(short(p) + ":" + ",".join(runs))
    text = "; ".join(out)
    return text if len(text) <= 300 else text[:297] + "..."


class Upstream:
    def __init__(self):
        self.tree = citations.Tree(UPSTREAM, PIN)
        self.paths = set(self.tree.paths)
        self.src = {}

    def text(self, path):
        if path not in self.src:
            self.src[path] = citations.git(UPSTREAM, "cat-file", "-p", f"{PIN}:{path}")
        return self.src[path]

    def source(self, path):
        key = ("S", path)
        if key not in self.src:
            self.src[key] = Source(self.text(path))
        return self.src[key]


def normal(line):
    line = line.strip().replace("fastrsc.content.plugins.", "com.openrsc.server.plugins.")
    return re.sub(r"\s+", " ", line.replace("fastrsc.content.api.", "com.openrsc.server."))


def line_map(mine, theirs):
    """{fastrsc line: upstream line} for the codemod's output: equal runs, and replaced runs line by line."""
    sm = difflib.SequenceMatcher(None, [normal(x) for x in mine], [normal(x) for x in theirs], autojunk=False)
    out = {}
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag in ("equal", "replace"):
            for d in range(min(i2 - i1, j2 - j1)):
                out[i1 + d + 1] = j1 + d + 1
    return out


# ---------------------------------------------------------------- bytecode calls

def javap_calls(classes_dir):
    """{(source key, line): Counter of 'owner.name:desc'} of every invoke, by the LineNumberTable."""
    names = []
    for dp, _, fs in os.walk(classes_dir):
        for f in fs:
            if f.endswith(".class"):
                names.append(os.path.relpath(os.path.join(dp, f), classes_dir)[:-6].replace("/", "."))
    out = collections.defaultdict(collections.Counter)
    for i in range(0, len(names), 400):
        text = subprocess.run([JAVAP, "-J-Xmx512m", "-c", "-l", "-p", "-cp", classes_dir] + names[i:i + 400],
                              capture_output=True, text=True, errors="replace").stdout
        src, pkg, calls, table = None, None, [], []

        def flush():
            if src and calls:
                starts = [pc for pc, _ in table]
                for pc, call in calls:
                    k = bisect.bisect_right(starts, pc) - 1
                    if k >= 0:
                        out[(pkg + "/" + src, table[k][1])][call] += 1

        for line in text.split("\n"):
            m = re.match(r'^Compiled from "(.+)"', line)
            if m:
                flush()
                calls, table, src = [], [], m.group(1)
                continue
            m = re.match(r"^(?:public |protected |private |abstract |final |static |sealed |non-sealed |strictfp )*"
                         r"(?:class|interface|enum|record|@interface) ([\w.$]+)", line)
            if m:
                pkg = m.group(1).rsplit(".", 1)[0].replace(".", "/")
                continue
            m = re.match(r"^  \S.*\);$|^  \S.*;$", line)
            if m and not line.startswith("   "):
                flush()
                calls, table = [], []
                continue
            m = re.match(r"^\s+(\d+): invoke\w+\s+#\d+(?:,\s*\d+)?\s+// (?:Interface)?Method ([\w/$]+)\.([\w$<>\"]+):(\S+)", line)
            if m:
                calls.append((int(m.group(1)), f"{m.group(2)}.{m.group(3).strip(chr(34))}:{m.group(4)}"))
                continue
            m = re.match(r"^\s+line (\d+): (\d+)$", line)
            if m:
                table.append((int(m.group(2)), int(m.group(1))))
                table.sort()
        flush()
    return out


def supers(classes_dirs):
    """{class internal name: superclass internal name} of the facade's and the engine's classes."""
    out = {}
    for d in classes_dirs:
        names = []
        for dp, _, fs in os.walk(d):
            names += [os.path.relpath(os.path.join(dp, f), d)[:-6].replace("/", ".") for f in fs if f.endswith(".class")]
        for i in range(0, len(names), 600):
            text = subprocess.run([JAVAP, "-J-Xmx512m", "-cp", d] + names[i:i + 600], capture_output=True, text=True,
                                  errors="replace").stdout
            for m in re.finditer(r"(?:class|interface|enum|record) ([\w.$]+)(?:<[^{]*?>)? extends ([\w.$]+)", text):
                out[m.group(1).replace(".", "/")] = m.group(2).replace(".", "/")
    return out


# ---------------------------------------------------------------- slices

def partition(weights, k):
    """Cut points splitting weights, in order, into at most k contiguous groups, minimising the largest sum."""
    lo, hi = max(weights, default=0), sum(weights)

    def cuts(cap):
        out, s = [], 0
        for i, w in enumerate(weights):
            if s + w > cap and s > 0:
                out.append(i)
                s = 0
            s += w
        return out

    while lo < hi:
        mid = (lo + hi) // 2
        if len(cuts(mid)) + 1 <= k:
            hi = mid
        else:
            lo = mid + 1
    return cuts(lo)


# ---------------------------------------------------------------- main

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--worktree", default=os.path.normpath(os.path.join(HERE, "..", "..")))
    ap.add_argument("--slices", type=int, default=8)
    a = ap.parse_args()
    run = a.run
    commit = open(os.path.join(run, "commit.txt")).read().split()[0]
    if subprocess.run(["git", "-C", a.worktree, "diff", "--quiet", commit, "--"] + MODULES).returncode:
        sys.exit(f"{a.worktree}'s modules differ from {commit}, which the run built: its citations would not match")

    confs = json.load(open(os.path.join(run, "confs.json")))
    live = []
    for name in ("radium", "kimchi"):
        c = dict(confs[name])
        c["__lockstep"] = c["__test"] = False
        live.append(c)
    season = [dict(live[1], **{f: True for f in SEASONAL})]
    replayed = [dict(x, __lockstep=True, __test=True) for x in live]

    reps = {t: {} for t in TIERS}
    methods = {}
    for m in MODULES:
        for t in TIERS:
            f, ms = read_report(os.path.join(run, "reports", t, m + ".xml"))
            if f is not None:
                reps[t][m] = f
            if t == "proof" and ms is not None:
                methods.update(ms)
    proof = reps["proof"]

    # Every name a call or a method reference uses, over every module's sources: a method only its declaration names
    # is called by nothing.
    names = collections.Counter()
    sources = {}
    for m in MODULES:
        root = os.path.join(run, "src", m)
        for dp, _, fs in os.walk(root):
            for f in fs:
                if f.endswith(".java"):
                    key = os.path.relpath(os.path.join(dp, f), root)
                    text = open(os.path.join(dp, f), encoding="utf-8", errors="replace").read()
                    sources[(m, key)] = text
                    s = gates.strip(text)
                    for x in re.finditer(r"\b([A-Za-z_]\w*)\s*\(", s):
                        names[x.group(1)] += 1
                    for x in re.finditer(r"::\s*([A-Za-z_]\w*)", s):
                        names[x.group(1)] += 2

    up = Upstream()
    union = Union()
    cites = collections.defaultdict(lambda: collections.defaultdict(list))
    for c in citations.scan(a.worktree, up.tree):
        if c.status != "ok":
            continue
        for m in MODULES:
            for sub in ("src/main/java/", "src/generated/java/"):
                pre = m + "/" + sub
                if c.file.startswith(pre):
                    cites[(m, c.file[len(pre):])][c.line].append((c.path, c.start, c.end))

    parsed = {}

    def source(m, key):
        if (m, key) not in parsed:
            parsed[(m, key)] = Source(sources[(m, key)])
        return parsed[(m, key)]

    rows = []
    for m in MODULES:
        for key, lines in sorted(proof.get(m, {}).items()):
            todo = {n: v for n, v in lines.items() if v[1] == 0 or v[2] > 0}
            if not todo or (m, key) not in sources:
                continue
            src = source(m, key)
            rule = next(((g, w) for rx, g, w in PATHS if re.search(rx, key)), (None, None))
            guard = statement_lines(src, r"throw\s+new\s+(?:fastrsc\.server\.)?Unreachable\s*\(")
            refuse = set() if m == "content" else statement_lines(src, r"throw\s+new\s+UnsupportedOperationException\s*\(")
            private = set()
            for meth in src.spans:
                ln = meth[1]
                decl = " ".join(src.lines[max(0, ln - 3):ln])
                if re.search(r"\bprivate\b[^;{}]*\b" + re.escape(meth[0]) + r"\s*\(", decl):
                    private.add(meth[0])
            blockc = {}
            for meth in src.spans:
                mn = meth[0]
                if mn.startswith("on") and m == "content" and mn not in blockc:
                    bn = "block" + mn[2:]
                    blockc[mn] = block_conds(src.lines, src.b, bn) if src.methods_named(bn) else None
            dead = set()
            for meth, lns in src.spans.items():
                mn = meth[0]
                code = [lines[n] for n in lns if n in lines]
                if code and all(v[1] == 0 for v in code) and not re.match(r"^(on|block|lambda\$)", mn) \
                        and names.get(mn, 0) <= 1 and "@Override" not in "\n".join(src.raw[max(0, meth[1] - 4):meth[1]]):
                    dead.add(meth)
            reach_memo = {}

            def reach(mn, depth=0):
                """The condition under which a private method of this file is called: the OR of its call sites'."""
                if mn not in private or depth > 4:
                    return ""
                if mn in reach_memo:
                    return reach_memo[mn]
                reach_memo[mn] = ""
                sites = []
                call = re.compile(r"(?<![\w.])" + re.escape(mn) + r"\s*\(")
                for i, line in enumerate(src.lines, 1):
                    if call.search(line) and src.method(i)[0] != mn:
                        c = conj([h for h in src.b.get(i, []) if h[1] not in ("method", "other")])
                        outer = reach(src.method(i)[0], depth + 1)
                        full = " && ".join(x for x in (f"({c})" if c else "", f"({outer})" if outer else "") if x)
                        if not full:
                            return ""
                        sites.append(full)
                r = " || ".join(f"({x})" for x in sites)
                # A condition past this length is left unknown: the call sites' conditions multiply through the depth.
                reach_memo[mn] = r if len(r) <= 4000 else ""
                return reach_memo[mn]

            def classify(nr):
                meth = src.method(nr)
                c = conj([h for h in src.b.get(nr, []) if h[1] not in ("method", "other")])
                if rule[0] and rule[0] != "s":
                    return rule[0], rule[1], ""
                if nr in guard:
                    return "c", "an Unreachable guard", ""
                if nr in refuse:
                    return "c", "refusal: not built (docs/unbuilt.md)", ""
                rc = reach(meth[0])
                if rc:
                    c = f"({c}) && ({rc})" if c else rc
                if rule[0] == "s":
                    if every_false(c, season, None):
                        return "c", "other confs: flags off on both live confs", c
                    return "a-seasonal", rule[1], c
                w = re.search(r"currentTime\s*>=\s*1[0-9]{9}\s*&&\s*currentTime\s*<\s*(1[0-9]{9})", c) \
                    or re.search(r"(?<!!)\(\s*currentTime\s*<\s*(1[0-9]{9})\s*\)", c)
                if w and int(w.group(1)) < 1790000000:
                    return "c", "dated: a holiday window long past", c
                if every_false(c, live + season, None):
                    if HARNESS.search(c) and not every_false(c, replayed, None):
                        return "c", "harness: lockstep or the test capability only", c
                    return "c", "other confs: false on both live confs", c
                seasonal = every_false(c, live, None)
                bc = blockc.get(meth[0])
                if bc and every_false(bc, live + season, None):
                    return "c", "other confs: the trigger's predicate is false on both live confs", bc
                if bc and every_false(bc, live, None):
                    seasonal = True
                if seasonal:
                    return "a-seasonal", "Coleslaw's seasonal events", c
                if every_false(c, live, False):
                    return "b", "staff: a rank test", c
                if meth in dead:
                    return "c", "dead code: no main source names it", meth[0]
                return "a", "", c

            for nr, (mi, ci, mb, cb) in sorted(todo.items()):
                g, why, cond = classify(nr)
                rows.append({"module": m, "key": key, "line": nr, "kind": "line" if ci == 0 else "branch",
                             "mb": mb, "nb": mb + cb, "cat": g, "why": why, "method": src.method(nr),
                             "cond": " ".join(cond.split())})

    # Legacy protocol: a family's line whose method has a twin of the same text in another family, the twin's line run.
    def body(m, key, meth):
        src = source(m, key)
        lns = sorted(src.spans[meth])
        return lns, re.sub(r"rev\d+", "revN", " ".join(" ".join(src.lines[n - 1].split()) for n in lns))

    # A family's files are in whichever module's sources hold them (server, prelogin), not where the package says.
    home = {key: m for (m, key) in sources}
    fam = collections.defaultdict(list)
    for (m, key) in sources:
        x = re.match(r"^fastrsc/server/protocol/rev\d+/(\w+\.java)$", key)
        if x:
            fam[x.group(1)].append(key)
    for r in rows:
        x = re.match(r"^fastrsc/server/protocol/(rev\d+)/(\w+\.java)$", r["key"])
        if not x or r["cat"] != "a":
            continue
        lns, text = body(r["module"], r["key"], r["method"])
        off = lns.index(r["line"]) if r["line"] in lns else None
        for other in fam[x.group(2)]:
            if other == r["key"] or off is None:
                continue
            om = home[other]
            for meth in source(om, other).methods_named(r["method"][0]):
                olns, otext = body(om, other, meth)
                if otext == text and len(olns) == len(lns):
                    v = proof.get(om, {}).get(other, {}).get(olns[off])
                    if v and v[1] > 0 and (r["kind"] == "line" or v[3] >= r["nb"]):
                        r["cat"], r["why"] = "c", "legacy protocol: the same code runs in " + other.split("/")[3]
                        break
            if r["cat"] == "c":
                break

    # Ranges: consecutive code lines of one method with one kind, category and reason.
    pos = {(m, k): {n: i for i, n in enumerate(sorted(v))} for m in MODULES for k, v in proof.get(m, {}).items()}
    rows.sort(key=lambda r: (MODULES.index(r["module"]), r["key"], r["line"]))
    ranges = []
    for r in rows:
        cl = pos[(r["module"], r["key"])]
        last = ranges[-1] if ranges else None
        if (last and last["module"] == r["module"] and last["key"] == r["key"] and last["method"] == r["method"]
                and last["kind"] == r["kind"] and last["cat"] == r["cat"] and last["why"] == r["why"]
                and cl[r["line"]] == cl[last["lines"][-1]] + 1):
            last["lines"].append(r["line"])
            last["mb"] += r["mb"]
            last["nb"] += r["nb"]
            if len(last["cond"]) < 400 and r["cond"] and r["cond"] not in last["cond"]:
                last["cond"] = (last["cond"] + " | " + r["cond"]) if last["cond"] else r["cond"]
        else:
            ranges.append(dict(r, lines=[r["line"]]))

    # Upstream counterparts.
    maps = {}

    def content_map(key):
        if key not in maps:
            upath = citations.PLUGIN_ROOT + key[len(CONTENT):]
            maps[key] = (upath, line_map(sources[("content", key)].split("\n"), up.text(upath).split("\n"))) \
                if upath in up.paths else (None, {})
        return maps[key]

    def cited(m, key, lns):
        out = []
        for n in lns:
            for p, s, e in cites[(m, key)].get(n, []):
                out += [(p, x) for x in range(s, min(e, s + 400) + 1)]
        return out

    for rg in ranges:
        m, key = rg["module"], rg["key"]
        spans, frm = [], "none"
        if m == "content":
            upath, lm = content_map(key)
            if upath:
                spans = [(upath, lm[n]) for n in rg["lines"] if n in lm]
                frm = "codemod" if spans else "codemod: no matching line"
        else:
            src = source(m, key)
            if m == "content-api":
                mir = citations.mirror("content-api/src/main/java/" + key)
                if mir in up.paths:
                    for um in up.source(mir).methods_named(rg["method"][0]):
                        spans += [(mir, n) for n in up.source(mir).span(um)]
                    if spans:
                        frm = "facade: the same-named method"
            c = cited(m, key, src.span(rg["method"]))
            if c:
                spans += c
                frm = "citations" if frm == "none" else frm + " and citations"
        rg["upstream"] = spans_text(spans) if spans else ""
        rg["from"] = frm
        n, k = union.count(spans)
        rg["ref"] = f"{k}/{n}" if n else ""
        rg["ran"] = ("line" if m == "content" else "method") if k else ""
        # The lines whose counterpart ran: for the content each line's own, else every line of a range whose method's ran.
        if m == "content":
            rg["ran_n"] = sum(1 for p, x in spans if union.line(p, x) == "cov") if rg["kind"] == "line" else 0
        else:
            rg["ran_n"] = len(rg["lines"]) if k and rg["kind"] == "line" else 0

    # The calls content's ranges make, and each callee's own proof coverage.
    calls = {}
    parent = supers([os.path.join(run, "classes", x) for x in MODULES if x not in ("content", "backbone")])
    index = {}
    for cls, ms in methods.items():
        for name, desc, line, lm, lc in ms:
            index[(cls, name, desc)] = (lm, lc)

    def status(owner, name, desc):
        cls = owner
        while cls:
            v = index.get((cls, name, desc))
            if v:
                return "" if v[0] == 0 else (" [partly]" if v[1] else " [unrun]")
            cls = parent.get(cls)
        return ""

    if any(rg["module"] == "content" and rg["cat"] in ("a", "a-seasonal", "b") for rg in ranges):
        calls = javap_calls(os.path.join(run, "classes", "content"))
    for rg in ranges:
        rg["calls"], rg["primitive"] = "", ""
        if rg["module"] != "content" or rg["cat"] not in ("a", "a-seasonal", "b"):
            continue
        got = collections.Counter()
        for n in rg["lines"]:
            got.update(calls.get((rg["key"], n), {}))
        mine = collections.Counter()
        named = {}
        for call, cnt in got.items():
            owner_name, desc = call.rsplit(":", 1)
            owner, name = owner_name.rsplit(".", 1)
            # The ids and enums the codemod takes over whole are no primitive.
            if not owner.startswith(FACADE) or owner.startswith(CONSTANTS) or name in ("<init>", "<clinit>"):
                continue
            label = owner.rsplit("/", 1)[-1] + "." + name
            mine[label] += cnt
            named[label] = status(owner, name, desc)
        rg["calls"] = ", ".join(f"{l}{named[l]}" for l, _ in mine.most_common())
        # The primitive a range is filed under: the member it calls most that no clean replay ran, else the one it calls
        # most that one ran in part, else the one it calls most; by class, Functions' static helpers by name.
        pick = next((l for want in (" [unrun]", " [partly]", "") for l, _ in mine.most_common() if named[l] == want), None)
        rg["primitive"] = ("(no facade call)" if pick is None
                           else pick if pick.startswith("Functions.") else pick.split(".")[0])

    # The other tiers over each range's lines.
    for rg in ranges:
        for t, col in (("replays", "notclean"), ("diff", "diff"), ("tests", "tests")):
            r = reps[t].get(rg["module"], {}).get(rg["key"])
            if r is None:
                rg[col] = "" if not reps[t] else 0
                continue
            p = proof[rg["module"]][rg["key"]]
            if rg["kind"] == "line":
                rg[col] = sum(1 for n in rg["lines"] if r.get(n, (0, 0))[1] > 0)
            else:
                rg[col] = sum(1 for n in rg["lines"] if r.get(n, (0, 0, 0, 0))[3] > p[n][3])

    # Areas and slices.
    def area(rg):
        m, key = rg["module"], rg["key"]
        parts = key.split("/")
        if m == "content-api":
            return (0, "facade " + ("runtime" if parts[2] == "runtime" else "/".join(parts[3:-1][:2]) or "(root)"))
        if m == "content":
            return (3, "content " + rg["primitive"])
        if m == "backbone":
            return (2, "backbone " + ("/".join(parts[2:-1]) or "(root)"))
        if m == "world":
            return (1, "engine world")
        return (1, "engine " + ("/".join(parts[2:-1]) or "(root)"))

    work = [rg for rg in ranges if rg["cat"] in ("a", "a-seasonal", "b")]
    for rg in work:
        rg["area"] = area(rg)
        rg["weight"] = (len(rg["lines"]) if rg["kind"] == "line" else 0) + rg["mb"]
    work.sort(key=lambda rg: (rg["area"], rg["key"], rg["lines"][0]))
    units = []
    for rg in work:
        u = (rg["area"], rg["key"])
        if not units or units[-1][0] != u:
            units.append([u, 0, []])
        units[-1][1] += rg["weight"]
        units[-1][2].append(rg)
    cutp = partition([u[1] for u in units], a.slices)
    bounds = [0] + cutp + [len(units)]
    os.makedirs(os.path.join(run, "slices"), exist_ok=True)
    for f in os.listdir(os.path.join(run, "slices")):
        if re.fullmatch(r"\d\d\.tsv", f):
            os.remove(os.path.join(run, "slices", f))
    cols = ["slice", "area", "module", "file", "method", "lines", "kind", "uncovered", "missed_branches", "category",
            "why", "upstream", "upstream_from", "ref_covered", "upstream_ran", "calls", "notclean", "diff", "tests"]

    def row(rg, s):
        lns = rg["lines"]
        return [s, rg["area"][1] if "area" in rg else "", rg["module"], rg["key"], rg["method"][0],
                f"{lns[0]}" if len(lns) == 1 else f"{lns[0]}-{lns[-1]}", rg["kind"],
                len(lns) if rg["kind"] == "line" else 0, rg["mb"], rg["cat"],
                (rg["why"] + (": " if rg["why"] and rg["cond"] else "") + rg["cond"])[:300], rg["upstream"],
                rg["from"], rg["ref"], rg["ran"] + (f":{rg['ran_n']}" if rg["ran"] == "line" else ""), rg["calls"][:600],
                rg["notclean"], rg["diff"], rg["tests"]]

    summary = []
    with open(os.path.join(run, "worklist.tsv"), "w") as wl:
        wl.write("\t".join(cols) + "\n")
        for i in range(len(bounds) - 1):
            us = units[bounds[i]:bounds[i + 1]]
            if not us:
                continue
            s = f"{i + 1:02d}"
            with open(os.path.join(run, "slices", s + ".tsv"), "w") as o:
                o.write("\t".join(cols) + "\n")
                for u in us:
                    for rg in u[2]:
                        line = "\t".join(map(str, row(rg, s))) + "\n"
                        o.write(line)
                        wl.write(line)
            areas = collections.Counter()
            for u in us:
                areas[u[0][0][1]] += u[1]
            summary.append((s, sum(u[1] for u in us), sum(len(u[2]) for u in us), len(us),
                            ", ".join(f"{k} {v}" for k, v in areas.most_common(8))
                            + (f", and {len(areas) - 8} more areas" if len(areas) > 8 else "")))
    with open(os.path.join(run, "slices.txt"), "w") as o:
        o.write("slice\tweight (uncovered lines + missed branches)\tranges\tfiles\tareas (weight)\n")
        for x in summary:
            o.write("\t".join(map(str, x)) + "\n")
    with open(os.path.join(run, "ranges.tsv"), "w") as o:
        o.write("\t".join(cols) + "\n")
        for rg in ranges:
            o.write("\t".join(map(str, row(rg, ""))) + "\n")
    with open(os.path.join(run, "lines.tsv"), "w") as o:
        o.write("module\tfile\tline\tkind\tmissed_branches\tcategory\twhy\tmethod\tcondition\n")
        for r in rows:
            o.write("\t".join(map(str, [r["module"], r["key"], r["line"], r["kind"], r["mb"], r["cat"], r["why"],
                                        r["method"][0], r["cond"][:300]])) + "\n")

    # Totals.
    out = []
    tot = collections.defaultdict(lambda: [0, 0])
    for r in rows:
        tot[(r["module"], r["cat"])][0] += r["kind"] == "line"
        tot[(r["module"], r["cat"])][1] += r["mb"]
    cats = ["a", "a-seasonal", "b", "c"]
    out.append("uncovered lines / missed branches by module and category (proof tier)")
    out.append("module\t" + "\t".join(cats))
    for m in MODULES + ["all"]:
        cells = []
        for g in cats:
            x = [sum(tot[(mm, g)][i] for mm in MODULES) for i in (0, 1)] if m == "all" else tot[(m, g)]
            cells.append(f"{x[0]:,} / {x[1]:,}")
        out.append(m + "\t" + "\t".join(cells))
    out.append("")
    out.append("(c) by reason: lines / missed branches")
    why = collections.defaultdict(lambda: [0, 0])
    for r in rows:
        if r["cat"] == "c":
            why[re.sub(r" rev\d+$", " another family", r["why"])][0] += r["kind"] == "line"
            why[re.sub(r" rev\d+$", " another family", r["why"])][1] += r["mb"]
    for k, (n, b) in sorted(why.items(), key=lambda kv: -kv[1][0]):
        out.append(f"  {k}\t{n:,} / {b:,}")
    out.append("")
    out.append("(a) and (b) ranges: lines (or branches) beside their upstream counterpart; ran: the reference's union ran some")
    out.append("of the counterpart (content: the line's own; facade and engine: some line of the method's), all: every line of it")
    out.append("module\tranges\tlines\tmissed branches\tno counterpart: lines\tran: ranges\tran: lines\tran: branches\tall: lines")
    out.append("(ran: lines counts, for the content, each line whose own counterpart ran)")

    def n_lines(rs):
        return sum(len(rg["lines"]) for rg in rs if rg["kind"] == "line")

    for m in MODULES + ["all"]:
        rs = [rg for rg in work if m in ("all", rg["module"])]
        ran = [rg for rg in rs if rg["ran"]]
        full = [rg for rg in ran if rg["ref"].split("/")[0] == rg["ref"].split("/")[1]]
        out.append("\t".join(map(str, [m, f"{len(rs):,}", f"{n_lines(rs):,}", f"{sum(rg['mb'] for rg in rs):,}",
                                       f"{n_lines([rg for rg in rs if not rg['upstream']]):,}", f"{len(ran):,}",
                                       f"{sum(rg['ran_n'] for rg in ran):,}", f"{sum(rg['mb'] for rg in ran):,}",
                                       f"{n_lines(full):,}"])))
    out.append("")
    out.append("slices: " + "; ".join(f"{s} {w:,}" for s, w, *_ in summary))
    open(os.path.join(run, "classify.txt"), "w").write("\n".join(out) + "\n")
    print("\n".join(out))


if __name__ == "__main__":
    main()

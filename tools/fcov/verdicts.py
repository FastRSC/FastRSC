"""verdicts.py: the runner's bookkeeping over `rrec verify` reports.

    verdicts.py list <corpus dir>                       every .rrec under it, sorted, one per line
    verdicts.py split <files> <plain report> <clean> <rest>
                                                        <files> into those the plain report has CLEAN and the rest
                                                        (a file it lacks counts as CLEAN)
    verdicts.py clean <report> <files>                  of <files>, those the report has CLEAN; exit 1 if any is not
    verdicts.py table <corpus dir> <out.tsv> <report>...
                                                        every file's last verdict: file, verdict, tick, pass, proof
    verdicts.py compare <corpus dir> <table.tsv> <plain report>
                                                        each file whose verdict or divergence tick differs from the
                                                        plain report's; exit 1 if any does
"""
import os
import re
import sys

LINE = re.compile(r"^(CLEAN|DIVERGED|REFUSED|FAILED)\s+(\S.*?\.rrec)(?=\s|$)(?:\s+at tick (\d+))?")
# A replay on a build-pool builder names each file by the builder's copy, under its home (headless-bot-java's
# tools/build-pool/lib.sh, POOL_HOME), where this machine's has the file under its own.
POOL_HOME = "/home/builder/"
HOME = os.path.expanduser("~").rstrip("/") + "/"


def here(f):
    return HOME + f[len(POOL_HOME):] if f.startswith(POOL_HOME) else f


def report(path):
    """{absolute file: (verdict, tick)} of one verify report."""
    out = {}
    if not os.path.exists(path):
        return out
    for line in open(path, encoding="utf-8", errors="replace"):
        m = LINE.match(line)
        if m:
            out[here(m.group(2))] = (m.group(1), m.group(3) or "")
    return out


def rel(corpus, f):
    return os.path.relpath(f, corpus)


def main():
    cmd, a = sys.argv[1], sys.argv[2:]
    if cmd == "list":
        files = []
        for dp, _, fs in os.walk(a[0], followlinks=True):
            files += [os.path.join(dp, f) for f in fs if f.endswith(".rrec")]
        print("\n".join(sorted(files)))
    elif cmd == "split":
        files = [l.strip() for l in open(a[0]) if l.strip()]
        plain = report(a[1])
        with open(a[2], "w") as c, open(a[3], "w") as r:
            for f in files:
                (c if plain.get(f, ("CLEAN",))[0] == "CLEAN" else r).write(f + "\n")
    elif cmd == "clean":
        got = report(a[0])
        files = [l.strip() for l in open(a[1]) if l.strip()]
        bad = 0
        for f in files:
            v = got.get(f, ("MISSING", ""))
            if v[0] == "CLEAN":
                print(f)
            else:
                bad += 1
                print(f"{v[0]} {f}", file=sys.stderr)
        sys.exit(1 if bad else 0)
    elif cmd == "table":
        corpus, out = a[0], a[1]
        last = {}
        for p in a[2:]:
            name = os.path.basename(p)[:-4]
            for f, (v, t) in report(p).items():
                last[f] = (v, t, name)
        with open(out, "w") as o:
            o.write("file\tverdict\ttick\tpass\tproof\n")
            for f in sorted(last):
                v, t, name = last[f]
                # A pass whose every file came back CLEAN is a proof pass (run.sh keeps its .exec as such).
                proof = "yes" if v == "CLEAN" and not name.startswith("rest") and "-" not in name else "no"
                o.write(f"{rel(corpus, f)}\t{v}\t{t}\t{name}\t{proof}\n")
    elif cmd == "compare":
        corpus = a[0]
        rows = [l.rstrip("\n").split("\t") for l in open(a[1])][1:]
        plain = report(a[2])
        if not plain:
            print(f"no plain report at {a[2]}")
            sys.exit(2)
        mine = {}
        for f, v, t, *_ in rows:
            mine[f] = (v, t)
        theirs = {rel(corpus, f): vt for f, vt in plain.items()}
        diff = 0
        for f in sorted(set(mine) | set(theirs)):
            m, p = mine.get(f, ("MISSING", "")), theirs.get(f, ("MISSING", ""))
            if m != p:
                diff += 1
                print(f"{f}: plain {p[0]} {p[1]}, under the agent {m[0]} {m[1]}")
        n = sum(1 for v in mine.values() if v[0] == "CLEAN")
        pn = sum(1 for v in theirs.values() if v[0] == "CLEAN")
        print(f"CLEAN under the agent {n} of {len(mine)}, plain {pn} of {len(theirs)}; {diff} file(s) differ")
        sys.exit(1 if diff else 0)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()

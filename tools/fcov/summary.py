"""summary.py <run dir>: per module, the lines and branches each tier of report.sh covers, as TSV on stdout.

proof is the clean replays; +notclean what the files that do not replay CLEAN would add over it; diff the differential
tests alone; tests the unit and live tests alone; any the union of all four, line by line."""
import os
import sys
import xml.etree.ElementTree as ET

MODULES = ["content-api", "server", "net", "prelogin", "content", "world", "backbone"]
TIERS = ["proof", "replays", "diff", "tests"]


def lines(path):
    """{(source path, line): (covered instructions, missed branches, covered branches)} of a JaCoCo XML report."""
    out = {}
    if not os.path.exists(path):
        return None
    for pkg in ET.parse(path).getroot().iter("package"):
        for sf in pkg.findall("sourcefile"):
            f = pkg.get("name") + "/" + sf.get("name")
            for ln in sf.findall("line"):
                out[(f, int(ln.get("nr")))] = (int(ln.get("ci")), int(ln.get("mb")), int(ln.get("cb")))
    return out


def main():
    run = sys.argv[1]
    print("module\tlines\tbranches\tproof lines\tproof branches\t+notclean lines\tdiff lines\ttests lines\tany lines\tany branches")
    total = [0] * 9
    for m in MODULES:
        reps = {t: lines(os.path.join(run, "reports", t, m + ".xml")) for t in TIERS}
        base = reps["proof"]
        if base is None:
            continue
        nl = len(base)
        nb = sum(mb + cb for _, mb, cb in base.values())
        pl = sum(1 for ci, _, _ in base.values() if ci)
        pb = sum(cb for _, _, cb in base.values())

        def cov(t):
            r = reps[t]
            return None if r is None else sum(1 for k, v in r.items() if v[0])

        rl = cov("replays")
        add = None if rl is None else rl - pl
        dl, tl = cov("diff"), cov("tests")
        anyl = sum(1 for k in base if any(reps[t] and reps[t].get(k, (0,))[0] for t in TIERS))
        anyb = sum(max((reps[t].get(k, (0, 0, 0))[2] for t in TIERS if reps[t]), default=0) for k in base)

        def pc(x, n):
            return "-" if x is None else f"{100 * x / max(1, n):.1f}% ({x:,})"

        print("\t".join([m, f"{nl:,}", f"{nb:,}", pc(pl, nl), pc(pb, nb), "-" if add is None else f"+{add:,}",
                         pc(dl, nl), pc(tl, nl), pc(anyl, nl), pc(anyb, nb)]))
        for i, x in enumerate([nl, nb, pl, pb, add or 0, dl or 0, tl or 0, anyl, anyb]):
            total[i] += x
    nl, nb, pl, pb, add, dl, tl, anyl, anyb = total
    has = {t: os.path.exists(os.path.join(run, "reports", t + ".exec")) for t in TIERS}

    def pc(x, n, t="proof"):
        return f"{100 * x / max(1, n):.1f}% ({x:,})" if has[t] else "-"

    print("\t".join(["all", f"{nl:,}", f"{nb:,}", pc(pl, nl), pc(pb, nb), f"+{add:,}" if has["replays"] else "-",
                     pc(dl, nl, "diff"), pc(tl, nl, "tests"), pc(anyl, nl), pc(anyb, nb)]))


if __name__ == "__main__":
    main()

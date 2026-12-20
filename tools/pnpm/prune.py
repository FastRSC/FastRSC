#!/usr/bin/env python3
"""The repository's pnpm workspace (pnpm-workspace.yaml, pnpm-lock.yaml, package.json at the root) for a tree that holds
some of its packages, perhaps at other paths.

    python3 -I tools/pnpm/prune.py --git COMMIT [--map SRC=DEST]... [--exclude-from FILE] [--out DIR]

Each package of COMMIT's workspace is kept at its path under the first --map whose SRC holds it (SRC "" holds
everything; without --map every package stays where it is), unless no map holds it or FILE (one path a line, the
tree's paths) lists its package.json. The lock is pnpm's own for what is kept: the workspace's lock with the dropped
packages' importers gone and the rest renamed, settled by `pnpm install --lockfile-only` (offline where pnpm's store
has the metadata, else from the registry), no version moved. Writes the three files to DIR, or into the object store,
printing `<blob id> <file>` for each; prints nothing when the workspace stays as it is. tools/cut/cut.py makes each
cut's workspace with it, tools/publish-fastrsc the snapshot's.
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile

import yaml

FILES = ["pnpm-workspace.yaml", "pnpm-lock.yaml", "package.json"]
HEADER = """\
# One pnpm workspace: one lock file (pnpm-lock.yaml), one store, each package's own node_modules linked from it. The
# map renderer's viewer and live map are packages the pages import by name, compiled from their sources.
"""


def show(commit, path):
    return subprocess.run(["git", "show", f"{commit}:{path}"], capture_output=True, text=True, check=True).stdout


def packages(workspace):
    return [line.strip()[2:].strip().strip("'\"") for line in workspace.splitlines() if line.strip().startswith("- ")]


def mapped(path, maps):
    for src, dest in maps:
        if src == "" or path == src or path.startswith(src + "/"):
            rest = path[len(src):].lstrip("/") if src else path
            return "/".join(p for p in (dest, rest) if p)
    return None


def reachable(lock):
    """The lock with only the packages its importers reach (pnpm keeps an orphan when the importers are up to date)."""
    def key(name, version):
        return None if version.startswith("link:") else f"{name}@{version}"

    todo = [key(n, d["version"]) for imp in lock["importers"].values()
            for sec in ("dependencies", "devDependencies", "optionalDependencies")
            for n, d in (imp.get(sec) or {}).items()]
    seen = set()
    while todo:
        k = todo.pop()
        if k is None or k in seen:
            continue
        seen.add(k)
        snap = (lock.get("snapshots") or {}).get(k) or {}
        for sec in ("dependencies", "optionalDependencies"):
            todo.extend(key(n, v) for n, v in (snap.get(sec) or {}).items())
    bare = {k.split("(", 1)[0] for k in seen}
    lock["snapshots"] = {k: v for k, v in (lock.get("snapshots") or {}).items() if k in seen}
    lock["packages"] = {k: v for k, v in (lock.get("packages") or {}).items() if k in bare}
    return lock


def settle(commit, kept):
    """The three files for the kept packages, (old path, new path) each."""
    lock = yaml.safe_load(show(commit, "pnpm-lock.yaml"))
    importers = lock["importers"]
    lock["importers"] = {".": importers.get(".", {})}
    for old, new in kept:
        lock["importers"][new] = importers[old]
    lock = reachable(lock)
    root_manifest = show(commit, "package.json")
    version = json.loads(root_manifest)["packageManager"].split("@", 1)[1]
    workspace = HEADER + "packages:\n" + "".join(f"  - {new}\n" for _, new in kept)
    with tempfile.TemporaryDirectory(prefix="pnpm-prune.") as d:
        for old, new in kept:
            os.makedirs(os.path.join(d, new), exist_ok=True)
            open(os.path.join(d, new, "package.json"), "w").write(show(commit, f"{old}/package.json"))
        open(os.path.join(d, "package.json"), "w").write(root_manifest)
        open(os.path.join(d, "pnpm-workspace.yaml"), "w").write(workspace)
        yaml.safe_dump(lock, open(os.path.join(d, "pnpm-lock.yaml"), "w"), sort_keys=False, width=1000)
        env = {**os.environ, "ASDF_PNPM_VERSION": version, "npm_config_update_notifier": "false"}
        cmd = ["pnpm", "install", "--lockfile-only", "--ignore-scripts"]
        r = subprocess.run(cmd + ["--offline"], cwd=d, capture_output=True, text=True, env=env)
        if r.returncode:
            r = subprocess.run(cmd, cwd=d, capture_output=True, text=True, env=env)
        if r.returncode:
            sys.exit(f"prune: pnpm install --lockfile-only failed:\n{r.stdout}{r.stderr}")
        return {f: open(os.path.join(d, f)).read() for f in FILES}


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--git", required=True)
    ap.add_argument("--map", action="append", default=[])
    ap.add_argument("--exclude-from")
    ap.add_argument("--out")
    a = ap.parse_args(argv)
    maps = [tuple(m.split("=", 1)) for m in a.map] or [("", "")]
    dropped = set(open(a.exclude_from).read().splitlines()) if a.exclude_from else set()
    # A commit with no workspace at its root (GitHub's snapshots of the lab from before it had one): nothing to cut.
    if not a.out and subprocess.run(["git", "cat-file", "-e", f"{a.git}:pnpm-workspace.yaml"],
                                    capture_output=True).returncode:
        return
    every = packages(show(a.git, "pnpm-workspace.yaml"))
    kept = [(p, new) for p in every if (new := mapped(p, maps)) is not None and f"{new}/package.json" not in dropped]
    if [new for _, new in kept] == every and not a.out:
        return
    files = settle(a.git, kept)
    if a.out:
        os.makedirs(a.out, exist_ok=True)
        for f, text in files.items():
            open(os.path.join(a.out, f), "w").write(text)
        return
    for f, text in files.items():
        oid = subprocess.run(["git", "hash-object", "-w", "--stdin"], input=text, capture_output=True, text=True,
                             check=True).stdout.strip()
        print(oid, f)


if __name__ == "__main__":
    main(sys.argv[1:])

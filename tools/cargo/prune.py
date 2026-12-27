#!/usr/bin/env python3
"""The repository's cargo workspace (Cargo.toml, Cargo.lock at the root) cut down to some of its members.

    python3 -I tools/cargo/prune.py --keep MEMBER... [--git COMMIT] --out DIR
    python3 -I tools/cargo/prune.py --drop-excluded EXCLUDED --git COMMIT

Takes the workspace from the checkout (or from COMMIT) and keeps the members named (or, with --drop-excluded, every
member whose Cargo.toml is not among the paths EXCLUDED lists, one a line), with the crates its [patch] tables take
from a path. The lock is cargo's own for what is kept:
the workspace's lock with what no kept member reaches dropped (cargo metadata, offline, on a copy of the kept crates),
no version moved; the profiles' settings for a package it no longer has are dropped too.

A kept member's optional dependency on a member dropped goes too, with each feature that names it, each feature that
names one of those, and each target (`[[bin]]`, `[[example]]`, `[[test]]`, `[[bench]]`) that requires one or whose
file is left out: the engine keeps its open part, its features of the walker linked in dropped (bot-lang-rs/engine).
A kept member's dependency on a dropped one that is not optional fails.

Writes the workspace's two files to DIR, and each member manifest it changed at its path under DIR; with
--drop-excluded, writes them to the object store and prints each blob's id and path, a line each, or nothing when every
member is kept. tools/publish-fastrsc makes a snapshot's workspace with it (no walker), tools/launcher/kit the launcher
builds' (the launcher's two crates).
"""

import argparse
import glob
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile

ROOT_FILES = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml"]


def members_of(manifest):
    block = manifest.split("members = [", 1)[1].split("]", 1)[0]
    return re.findall(r'^\s*"([^"]+)",\s*$', block, re.M)


def patch_paths(manifest):
    """The directories the workspace's [patch.*] tables take a crate from, which a kept member builds with."""
    paths = []
    for block in re.findall(r'^\[patch\.[^\]\n]+\]\n((?:[^\[\n][^\n]*\n|\n)*)', manifest, re.M):
        paths += re.findall(r'\bpath\s*=\s*"([^"]+)"', block)
    return paths


def export(commit, paths, into):
    if commit is None:
        out = subprocess.run(["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *paths],
                             capture_output=True, check=True).stdout
        data = subprocess.run(["tar", "-cf", "-", "--null", "-T", "-"], input=out, capture_output=True,
                              check=True).stdout
    else:
        data = subprocess.run(["git", "archive", "--format=tar", commit, "--", *paths], capture_output=True,
                              check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(data)) as t:
        t.extractall(into, filter="data")


TARGETS = ("bin", "example", "test", "bench")


def prune_member(text, dropped, left_out, where):
    """Member manifest `text` (at directory `where` of the workspace) without its dependencies on the directories
    `dropped`, the features and targets that need them, and the targets whose file is in `left_out`; None when it needs
    no change."""
    lines = text.splitlines(keepends=True)
    section = None
    gone = set()
    out = []
    for line in lines:
        head = re.match(r"^\[\[?([^\]]+)\]\]?\s*$", line)
        if head:
            section = head.group(1)
        elif section and re.search(r"(^|\.)(dev-|build-)?dependencies$", section):
            dep = re.match(r'^([\w-]+)\s*=\s*\{.*\bpath\s*=\s*"([^"]+)"', line)
            if dep and os.path.normpath(os.path.join(where, dep.group(2))) in dropped:
                if "dev-" in section:
                    continue
                if not re.search(r"\boptional\s*=\s*true", line):
                    sys.exit(f"prune: {where}/Cargo.toml needs {dep.group(2)}, which is dropped, and not optionally")
                gone.add(dep.group(1))
                continue
        out.append(line)
    if not gone:
        return None
    # Features: one a line, `name = [...]`. One naming a crate gone, or a feature gone, goes; until none is left.
    names = set(gone)
    while True:
        more = set()
        section = None
        for line in out:
            head = re.match(r"^\[\[?([^\]]+)\]\]?\s*$", line)
            if head:
                section = head.group(1)
                continue
            f = re.match(r"^([\w-]+)\s*=\s*\[(.*)\]\s*$", line) if section == "features" else None
            if f and f.group(1) not in names:
                items = re.findall(r'"([^"]+)"', f.group(2))
                if any(i.removeprefix("dep:").split("/")[0].rstrip("?") in names for i in items):
                    more.add(f.group(1))
        if not more:
            break
        names |= more
    features = names - gone

    def needed(block):
        body = "".join(block)
        needs = re.search(r"^required-features\s*=\s*\[(.*)\]", body, re.M)
        path = re.search(r'^path\s*=\s*"([^"]+)"', body, re.M)
        file = path and os.path.normpath(os.path.join(where, path.group(1)))
        return not ((needs and set(re.findall(r'"([^"]+)"', needs.group(1))) & features) or file in left_out)

    kept = []
    section = None
    block = None
    for line in out + ["[end]\n"]:
        head = re.match(r"^(\[\[?)([^\]]+)\]\]?\s*$", line)
        if block is not None and (head or line.strip() == ""):
            if needed(block):
                kept.extend(block)
                if not head:
                    kept.append(line)
            block = None
            if not head:
                continue
        if head:
            section = head.group(2)
            if head.group(1) == "[[" and section in TARGETS:
                block = [line]
                continue
        elif block is not None:
            block.append(line)
            continue
        if section == "features":
            f = re.match(r"^([\w-]+)\s*=", line)
            if f and f.group(1) in features:
                # Its comment goes with it.
                while kept and kept[-1].startswith("#"):
                    kept.pop()
                continue
        kept.append(line)
    kept.pop()
    return "".join(kept)


def prune(commit, keep, left_out=()):
    with tempfile.TemporaryDirectory(prefix="cargo-prune.") as d:
        export(commit, ROOT_FILES + keep, d)
        manifest_path = os.path.join(d, "Cargo.toml")
        manifest = open(manifest_path).read()
        patched = patch_paths(manifest)
        if patched:
            export(commit, patched, d)
        unknown = sorted(set(keep) - set(members_of(manifest)))
        if unknown:
            sys.exit(f"prune: not members of the workspace: {unknown}")
        dropped = {os.path.normpath(m) for m in members_of(manifest) if m not in keep}
        for m in members_of(manifest):
            if m not in keep:
                manifest = re.sub(rf'^\s*"{re.escape(m)}",\n', "", manifest, flags=re.M)
        open(manifest_path, "w").write(manifest)
        members = {}
        for path in sorted(p for m in keep for p in glob.glob(os.path.join(d, m, "Cargo.toml"))):
            m = os.path.relpath(os.path.dirname(path), d)
            pruned = prune_member(open(path).read(), dropped, set(left_out), m)
            if pruned is not None:
                open(path, "w").write(pruned)
                members[f"{m}/Cargo.toml"] = pruned
        # Offline where cargo has the registry's index (this machine), else from the registry: either way the lock's
        # versions stay.
        r = subprocess.run(["cargo", "metadata", "--offline", "--format-version", "1"], cwd=d, capture_output=True,
                           text=True)
        if r.returncode:
            r = subprocess.run(["cargo", "metadata", "--format-version", "1"], cwd=d, capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"prune: cargo metadata failed:\n{r.stderr}")
        # A profile's settings for a package no longer built (cargo warns of each), with the comment above them.
        names = {p["name"] for p in json.loads(r.stdout)["packages"]}
        manifest = re.sub(r'^(?:#[^\n]*\n)*\[profile\.[\w-]+\.package\."?([\w-]+)"?\]\n(?:[^\[#\n][^\n]*\n)*\n?',
                          lambda m: m.group(0) if m.group(1) in names else "", manifest, flags=re.M)
        return {"Cargo.toml": manifest, "Cargo.lock": open(os.path.join(d, "Cargo.lock")).read(), **members}


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--keep", nargs="+")
    ap.add_argument("--drop-excluded")
    ap.add_argument("--git")
    ap.add_argument("--out")
    a = ap.parse_args(argv)
    if a.keep is not None:
        if a.drop_excluded or not a.out:
            sys.exit("prune: --keep MEMBER... --out DIR")
        for path, text in prune(a.git, a.keep).items():
            os.makedirs(os.path.dirname(os.path.join(a.out, path)), exist_ok=True)
            open(os.path.join(a.out, path), "w").write(text)
        return
    if not (a.drop_excluded and a.git) or a.out:
        sys.exit("prune: --drop-excluded EXCLUDED --git COMMIT")
    # A commit with no workspace at its root (GitHub's snapshots of the lab from before it had one): nothing to cut.
    if subprocess.run(["git", "cat-file", "-e", f"{a.git}:Cargo.toml"], capture_output=True).returncode:
        return
    excluded = set(open(a.drop_excluded).read().splitlines())
    members = members_of(subprocess.run(["git", "show", f"{a.git}:Cargo.toml"], capture_output=True, text=True,
                                         check=True).stdout)
    keep = [m for m in members if f"{m}/Cargo.toml" not in excluded]
    if keep == members:
        return
    left_out = {os.path.normpath(p) for p in excluded if p}
    for path, text in prune(a.git, keep, left_out).items():
        oid = subprocess.run(["git", "hash-object", "-w", "--stdin"], input=text, capture_output=True, text=True,
                             check=True).stdout.strip()
        print(oid, path)


if __name__ == "__main__":
    main(sys.argv[1:])

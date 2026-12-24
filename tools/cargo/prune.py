#!/usr/bin/env python3
"""The repository's cargo workspace (Cargo.toml, Cargo.lock at the root) cut down to some of its members.

    python3 -I tools/cargo/prune.py --keep MEMBER... [--git COMMIT] --out DIR
    python3 -I tools/cargo/prune.py --drop-excluded EXCLUDED --git COMMIT

Takes the workspace from the checkout (or from COMMIT) and keeps the members named (or, with --drop-excluded, every
member whose Cargo.toml is not among the paths EXCLUDED lists, one a line), with the crates its [patch] tables take
from a path. The lock is cargo's own for what is kept:
the workspace's lock with what no kept member reaches dropped (cargo metadata, offline, on a copy of the kept crates),
no version moved; the profiles' settings for a package it no longer has are dropped too. Writes the two files to DIR;
with --drop-excluded, writes them to the object store and prints their two blob ids, or nothing when every member is
kept. tools/publish-fastrsc makes a snapshot's workspace with it (no walker), tools/launcher/kit the launcher builds'
(the launcher's two crates).
"""

import argparse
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


def prune(commit, keep):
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
        for m in members_of(manifest):
            if m not in keep:
                manifest = re.sub(rf'^\s*"{re.escape(m)}",\n', "", manifest, flags=re.M)
        open(manifest_path, "w").write(manifest)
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
        return manifest, open(os.path.join(d, "Cargo.lock")).read()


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
        manifest, lock = prune(a.git, a.keep)
        os.makedirs(a.out, exist_ok=True)
        open(os.path.join(a.out, "Cargo.toml"), "w").write(manifest)
        open(os.path.join(a.out, "Cargo.lock"), "w").write(lock)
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
    for text in prune(a.git, keep):
        print(subprocess.run(["git", "hash-object", "-w", "--stdin"], input=text, capture_output=True, text=True,
                             check=True).stdout.strip())


if __name__ == "__main__":
    main(sys.argv[1:])

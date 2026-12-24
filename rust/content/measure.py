#!/usr/bin/env python3
"""What the plugin crates cost to compile: each crate's rustc time and peak memory, for `cargo check` and for a debug
build, from nothing.

    rust/content/measure.py [jobs]

It builds into the workspace's target/measure, which it empties first, with itself as cargo's rustc wrapper: the
wrapper runs rustc and notes the crate, the seconds and the peak resident memory of that one process. A crate that
fails to compile is in the table with its exit status, and the script exits 1.
"""
import json
import os
import resource
import shutil
import subprocess
import sys
import time

RUST = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGET = os.path.join(os.path.dirname(RUST), "target", "measure")
LOG = os.path.join(TARGET, "rustc.jsonl")


def wrap(argv):
    started = time.time()
    status = subprocess.run(argv).returncode
    if "--crate-name" in argv and "___" not in argv:
        name = argv[argv.index("--crate-name") + 1]
        test = "--test" in argv
        peak = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024
        with open(LOG, "a") as log:
            log.write(json.dumps({"crate": name + (" (test)" if test else ""), "seconds": time.time() - started,
                                  "mb": peak, "status": status}) + "\n")
    return status


def run(what, jobs):
    if os.path.exists(LOG):
        os.remove(LOG)
    env = dict(os.environ, RUSTC_WRAPPER=os.path.abspath(__file__), CARGO_TARGET_DIR=TARGET, FASTRSC_MEASURE="wrap")
    started = time.time()
    status = subprocess.run(["cargo", what, "--locked", "-j", jobs, "-p", "fastrsc-content"], cwd=RUST, env=env,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode
    rows = {}
    if os.path.exists(LOG):
        with open(LOG) as log:
            for line in log:
                row = json.loads(line)
                rows[row["crate"]] = row
    return time.time() - started, status, rows


def main():
    jobs = sys.argv[1] if len(sys.argv) > 1 else "4"
    shutil.rmtree(TARGET, ignore_errors=True)
    os.makedirs(TARGET)
    check_all, check_status, check = run("check", jobs)
    build_all, build_status, build = run("build", jobs)
    print("crate\tcheck s\tcheck MB\tbuild s\tbuild MB")
    failed = check_status != 0 or build_status != 0
    for name in sorted(set(check) | set(build)):
        cells = [name]
        for rows in (check, build):
            row = rows.get(name)
            if row is None:
                cells += ["-", "-"]
            elif row["status"] != 0:
                cells += ["failed (%d)" % row["status"], str(row["mb"])]
                failed = True
            else:
                cells += ["%.1f" % row["seconds"], str(row["mb"])]
        print("\t".join(cells))
    print("all, -j %s\t%.0f\t%d\t%.0f\t%d" % (jobs, check_all, max((r["mb"] for r in check.values()), default=0),
                                                build_all, max((r["mb"] for r in build.values()), default=0)))
    shutil.rmtree(TARGET, ignore_errors=True)
    return 1 if failed else 0


if __name__ == "__main__":
    if os.environ.get("FASTRSC_MEASURE") == "wrap":
        sys.exit(wrap(sys.argv[1:]))
    sys.exit(main())

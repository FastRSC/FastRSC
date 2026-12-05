# Replay checks

The maintainers' procedure for choosing which recorded sessions a change is replayed against, and running them on
GitHub's runners. It is kept with the development history and is not part of this snapshot.

`tools/replays/replays-needed.sh` names the tier a change needs; recording and replaying are described in `2026-11-13-record-replay.md`.

## On GitHub's runners

`.github/workflows/replays.yml` replays the recordings nightly and on demand. The recordings are private: they are
stored encrypted with age in a private repository, cloned with a read-only deploy key and decrypted on the runner, every
log that reads them is encrypted to the maintainers' age key, and the public log shows only counts, and for a recording
that is not CLEAN or not as expected, its number within its shard and its tick. The nightly run fails when any verdict
differs from the expected ones that the recordings repository carries; a run started by hand leaves that to the tool
that reads its encrypted logs, and fails only when its machinery did. The same workflow runs the rscplus archives' tests
(`docs/authentic-replays.md`) on the public archives, against the reference server's jar from the same private
repository, with contributors' handles and email addresses numbered in the log.

A run may also replay a branch that is not public: its tree is pushed encrypted to a second private repository, for a
run's own branches (`tools/replays/gh-replays run --branch`), and deleted once the run has been read; the run builds the
jar from it, with its build and test output encrypted like the replays' logs. Its code runs beside the recordings' keys,
so only the maintainers' own branches are sent.

Corpus files are recorded again on a reference server's jar the same way (`.github/workflows/rerecord.yml`, started
with `tools/rerecord/gh-rerecord`): the plan and any source the recordings repository does not hold go up encrypted,
and the new recordings, each replayed into the jar it was recorded on, come back encrypted in the run's artifacts.

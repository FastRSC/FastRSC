# Replay checks

The maintainers' procedure for choosing which recorded sessions a change is replayed against, and running them on
their build machines. It is kept with the development history and is not part of this snapshot.

`tools/replays/replays-needed.sh` names the tier a change needs; recording and replaying are described in `2026-11-13-record-replay.md`.

## On GitHub's runners

`.github/workflows/replays.yml` replays the recordings nightly and on demand. The recordings are private: they are
stored encrypted with age in a private repository, cloned with a read-only deploy key and decrypted on the runner, every
log that reads them is encrypted to the maintainers' age key, and the public log shows only counts, and for a recording
that is not CLEAN or not as expected, its number within its shard and its tick. A run fails when any verdict differs
from the expected ones that the recordings repository carries. The same workflow runs the rscplus archives' tests
(`docs/authentic-replays.md`) on the public archives, against the reference server's jar from the same private
repository, with contributors' handles numbered in the log.

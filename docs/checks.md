# Checks: a lab branch's build and tests on GitHub's runners

A branch's Gradle build and tests run on GitHub's free runners (`.github/workflows/checks.yml`), started and read from
the branch's checkout with `tools/checks/gh-check`. The branch is never public: its tree, the arguments and everything
the run prints are age-encrypted, as the replays' are (`.github/workflows/replays.yml`), and the run is as strict as a
local one: every input the tests read is on the runner (README.md, "Building"), so nothing skips.

## 1. Running one

From the checkout:

```sh
tools/checks/gh-check run                                  # the full check
tools/checks/gh-check run :server:test --tests '*LoginTest'
tools/checks/gh-check run --fetch backbone/build/libs/fastrsc-deployment.jar :backbone:fatJar
```

It takes what `./gradlew` takes; with no arguments the full check,
`--continue build :content-api:cabbageTest :server:differentialTest :world:differentialTest`. It sends the checkout as
it is, uncommitted changes and untracked files that are not ignored included (`--commit [REF]` sends a commit instead),
waits for the run, and then:

- puts the JUnit reports into the checkout's `build/test-results` directories, removing the ones there first, and each
  file asked for with `--fetch` at its path;
- prints each test task's counts across the shards, each failed test with the first line of its failure, and each shard
  whose Gradle failed;
- exits 1 on any of them, and when the run itself failed.

The run on GitHub fails only when its machinery did (the tree, the inputs, the JDK, a shard that wrote no results), so
that GitHub mails no one for a failed test: a failed build or test is in the encrypted results, which `gh-check` reads.

Each shard's whole Gradle log, HTML reports, `--profile` report and deal (`plan.txt`) are in
`$FASTRSC_DATA/gh-check/<run>/shard-<n>/`. `gh-check fetch [RUN]` fetches a run again, `gh-check list` lists the last
runs. `-Pfastrsc.public` is refused.

## 2. The shards

`--shards` runners share a run's work (default 16 for a run of `build`, `check` or `test`, 1 for one with `--tests`,
else 4). The full check takes about 4.5 minutes from start to end on 16 free runners and 6 on 10: past the first minute
of each (its tree, inputs, JDK and caches, Gradle's start), 2.5 to 4 minutes of Gradle, its compiling nearly all from
`ci.yml`'s build cache. The longest test classes and each shard's fixed start bound it: more shards gain little. Each runs the same Gradle command with `tools/checks/shard.init.gradle`, which deals the task graph's work out
the same way on each, largest first, each piece to the least loaded shard:

- a test task as one piece, or, when it weighs over a sixth of a shard's share, each of its test classes (a top-level
  class and its nested ones) as one;
- the test tasks that read the rscplus archives together, whole, so one runner fetches them;
- each project's other tasks that no test task needs (its jar, its checks, the website's pages, the clients' builds),
  together.

A class weighs its seconds in `tools/checks/test-times.tsv` (`gh-check times` rewrites it from a fetched full run),
else its task's median. A shard runs what it was dealt and what that needs; every other task is disabled, and the class
files of a split task's other classes are excluded, so each class runs on exactly one shard. A split task does not fail
on a shard for finding no test there; `gh-check` fails it when no shard ran one.

A shard runs up to 4 test JVMs a test task and 16 in all (`--max-workers`), on C1 and the serial collector
(`-Pfastrsc.testJvmArgs`), as the build pool's builders did. Gradle hands each test JVM whole classes, dealt out up front:
`gradle/long-test-classes.txt` still deals the long ones out first.

## 3. The inputs

`tools/checks/inputs.tsv` names where a runner gets each default path of buildSrc's `TestInputs`:

- the private ones (the data root, the two reference jars, the reference's database schema, the bot's sleep-word
  dictionary) from `enc/inputs` of the private recordings repository, deterministic tars of their files at their paths
  under the home directory, age-encrypted, with an `INDEX` of their plaintexts' SHA-256. `gh-check run` publishes them
  again first when they differ here (`gh-check inputs`, `--check` to only compare);
- the public ones (upstream's `server` directory, the archived sleep words, the two rscplus archives) from their own
  repositories, at pinned commits.

Once the init script has dealt the work out, before any task runs, `tools/checks/fetch-inputs` puts the inputs the
shard's test tasks read (the paths they name under the home directory) there, at the defaults, so the build needs no
`-P` paths. A path no row
serves fails the shard. `gh-check inputs` fails when `TestInputs` has a default that `inputs.tsv` does not serve.

## 4. What is public

The run's inputs are the `src/<id>` branch, the shard count and the encrypted arguments. The branch is the tree,
age-encrypted as the replays' lab branches are, on the private scratch repository `FastRSC/replay-scratch` (its id is
the commit's or tree's short sha, the branch's name and the run's tag), which the workflow clones with its own read-only
deploy key (`SCRATCH_DEPLOY_KEY`); `gh-check fetch` deletes it once the run has ended, and every `gh-check run` deletes
the scratch repository's `src/` and `sel/` branches older than a day (`replay-checks.md` §5, "Cleanup"). Each shard's
public log has its Gradle exit status, its time, peak memory and load, and its counts of tests, failures, errors and
skips: no class, test or task name, no output. Everything else is in its artifact, encrypted to `AGE_RECIPIENT`.

No cache is written from a lab branch. The shards restore what `ci.yml` saves after each published snapshot's build:
its dependencies, npm packages, compiled build scripts and Gradle build cache, all from the public tree. A compile task
whose inputs match the snapshot's comes from that cache; a test task never does (the strict run's inputs differ), so
every test runs.

## 5. Built files

`--fetch PATH` brings a file or directory of the tree back, built (a jar, or `clients/java/browser/build/site`, the
browser client), encrypted like the reports: from each shard that has it after its build, into the checkout at its path.
With `--shards 1` one runner builds everything asked for.

## 6. Coverage

`--coverage` runs every test task under JaCoCo's agent, for `tools/fcov` (`docs/coverage.md`): the workflow downloads
the agent's jar (0.8.16, pinned by its SHA-256), and the tree's `tools/fcov/fcov.init.gradle.kts` gives each test task
the agent, writing `<project>-<task>.exec` into the shard's results. They come back encrypted with the reports, in
`shard-<n>/fcov/`: a task split across shards has one `.exec` on each, which `tools/fcov/tests.sh` merges.

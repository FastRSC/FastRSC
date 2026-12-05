# Following upstream

How fastrsc moves from one upstream commit, A, to a later one, B, layer by layer, and what a dry run of it on four of
upstream's pending branches found. Today A is `273e630b6` (design §2 and §3; the reference's `main` is `b62470c93`).

User, 2026-11-16: *"keep in mind we will want to track content updates from upstream in the future, so we need a
strategy for that."* Their decisions that bound it: fixes in the translated plugins are fine as long as they are
tracked (`content-port.md` §5.6); the plugins may be edited freely so long as their structure stays upstream's, and
upstream's content changes are translated into them (2026-11-21, §3.4); and English server messages are frozen byte for
byte.

Tools, in `tools/upstream/` (§6):
- `citations.py`: every `File.java:line` in the tree, followed through upstream's diff A→B. It is also the map from
  upstream's files to fastrsc's (§3.5).
- `reference.sh`: the reference's rebase, its interdiff check and the determinism lint.
- `content.sh`: the codemod at a pin, and the three-way merge.
- `dataroot.py`: a jar's data roots.

The dry run's working scripts, clones, jars, recordings and logs are in `fastrsc-data/scratch/upstream-tracking/`
(§5).

## 1. Recommendations

| Question | Recommendation |
|---|---|
| What to follow | Upstream `develop`, at commits we choose. Tags stopped at `ORSC-5.30.0` (2024-01-31), and `stable` is 196 commits behind A. |
| When | When the user asks for one (§8). A bump costs a full re-recording whenever the plugin census changes (§3.3), so small frequent bumps would not be cheaper anyway. |
| Reference | Rebase its patches with `--rebase-merges`, rerere trained on its own merges. Gate the result on the interdiff check and the determinism lint (§3.2). |
| Plugins | Translate upstream's plugin changes into the committed plugins, which hold fastrsc's own edits; the codemod at A and at B and a three-way merge are a tool for the files where they help. §5.6 lists every behaviour change; `CheckResultTest` and `HandEditsTest` check the result (§3.4). |
| Hand-ported code | `citations.py report` and `files`: every fastrsc file citing a changed range is read again. Cited files and the facade's mirrors cover 428 of upstream's 642 core files; a committed table should cover the rest (§7). |
| Corpora | Replay every corpus against B's reference. A clean file stays valid at B, and a diverging one is re-recorded once its divergence is explained by A→B. Any change to the plugin census re-records everything, and a change to the login's server configs re-records every custom-client corpus (§5.3). |
| Deviations | `citations.py entries` lists the U-entries and §5.6 rows whose upstream lines changed. Upstream's own fix retires the deviation, which is proven by a B recording that fastrsc replays clean unchanged (§5.1). |
| i18n | Feasible, but it is a project, not a bump: 450 of the 471 plugin files change. See §4. Not yet: the user decides when (§8). |

## 2. The layers

| Layer | Where | How it came from upstream | What a bump does to it |
|---|---|---|---|
| Reference | `fastrsc-reference` `main` (and `upfixes`, `perf`) | upstream A plus 72 patches in 76 commits (4 merges) | rebased onto B (§3.2) |
| Corpora | `fastrsc-corpus/<ref>-<bot>-<name>` | recorded on the reference's jar | replayed on B's jar; the diverging files re-recorded (§3.3) |
| Plugins | `content/src/main/java/fastrsc/content/plugins` | the codemod (`tools/content-tools`), 471 files, since edited: the behaviour changes of §5.6, held results, comments | upstream's changes translated in (§3.4) |
| Taken whole | `content-api/src/generated/java` (50 files) | the codemod, unchanged code | replaced by the codemod's output at B |
| Facade | `content-api/src/main/java/fastrsc/content/api` (196 files) | stubs from the port tool, bodies by hand, upstream's paths | new stubs from the port tool; bodies by `files` (§3.5) |
| Core | `server`, `world`, `backbone` | hand-written, citing upstream | `citations.py report` (§3.5) |
| Data files | the data root: the reference jar's `data/` | taken unchanged, read at run time | a new data root from B's jar, plus the derived tables (§3.6) |
| Confs | `deploy/*.conf`, the bot's confs in recordings | upstream's, key for key | new keys, after `DeployExamplesTest` and `:world:differentialTest` (§3.6) |
| Protocol | `server/.../protocol/*` | hand-written per family | `files` plus `:server:differentialTest` (§3.7) |
| Database | `backbone/.../db/V*.sql`, the importer | fastrsc's own schema; the importer reads upstream's | `git diff A B -- server/database ...` (§3.8) |
| Citations | every `File.java:line` (18,962 found) | written by hand at A | `citations.py rewrite` for moved lines; changed ones are read again (§3.9) |
| Deviations | design §2, `upstream-bugs.md`, `content-port.md` §5.6 | decided per bug | `citations.py entries` (§3.10) |

## 3. The procedure, A to B

Run every step in clones under `fastrsc-data/scratch/<bump>/`. Never fetch into the user's checkouts. Run Gradle under
the build lock. Replays of the published set run on GitHub (`replay-checks.md`), into fastrsc's jar or into a
reference jar (§3.3); recordings, and replays of what is not published, run through `scratch-lead/slot.sh`, which
holds one of this machine's shared slots. The build pool replays nothing. The steps are in dependency order: the reference comes first because everything else is
measured against it.

### 3.1 Survey

1. **Read upstream's log** A..B, and list what it touches: `git diff --stat A B -- server`.
2. **Run `citations.py files`.** It prints every upstream `.java` file changed under `server/`, with what in fastrsc
   stands for it: `codemod` (a ported plugin), `taken whole`, `facade` (a hand-ported mirror), and every fastrsc file
   citing it. A `*` marks a citation into a changed range. It also counts the added files by directory. The output is
   the bump's work list.
3. **Run `citations.py report`.** It prints every citation's fate (same, moved, changed, deleted) and the fastrsc files
   whose citations fall into changed lines, each with its hunks.
4. **Run `citations.py entries`.** It lists the U-entries, §5.6 rows and design §2 lines whose upstream lines changed:
   the candidates for "fixed upstream".
5. **Run the determinism lint** (`reference.sh lint A B`). It lists upstream's added lines that read a clock or a
   generator, start a thread, or iterate a concurrent set. Git merges these lines without a conflict, but each one
   breaks the reference's lockstep until it is routed through `now()` or a keyed stream (design §3, patch 1).
6. **Check the plugin census.** List the plugin classes added, removed or renamed, and any class gaining or losing a
   trigger interface: `git diff --name-status A B -- server/plugins`. Each plugin class draws once from `plugin-order`
   at boot, in jar order (`PluginHandler.java`, reference `main`, the `Registered` entry), so any census change moves
   every later class's draw. The INIT digest then differs in every corpus (§3.3).

### 3.2 The reference

1. **Tag the old tip** (`pin/273e630b6` on `b62470c93`, and likewise for `upfixes` and `perf`). Corpora are named by
   reference commit, and a rebase rewrites every commit, so the tags keep the corpora's names resolvable.
2. **Train rerere and rebase:** `reference.sh rebase A B main`, in a clone with B fetched.
   - It redoes each merge in A..main and records the merge commit's tree as its resolution.
   - Then it runs `git rebase --rebase-merges --onto B A main` with `rerere.autoUpdate`. It commits each merge that
     rerere resolved, and stops only at a conflict rerere cannot resolve.
   - After resolving and `git add`, run `reference.sh continue`.
   - A plain `git rebase` flattens the four merges, and it conflicts even onto A itself: `01ba8f3f3` against
     `LockstepGate.java`, whose resolution lives in the merge `8c43f6f98`.
   - With rerere trained, `--rebase-merges` onto A reproduces `main`'s tree exactly. That is the check that the
     machinery is sound before B is tried.
3. **Resolve each stop**, commit by commit. A hunk that several patches touch stops once per patch. The patch's intent
   wins, and upstream's change is carried through it.
4. **Add the lint's fixes** (§3.1, step 5) as one new patch at the end of the series, named for the upstream change.
5. **Check the interdiff** (`reference.sh interdiff A old-main B new-main`). The new patch set, `git diff B
   new-main`, must equal the old one, `git diff A old-main`, line for line in every file except those the resolutions
   and the lint patch meant to change. The check prints the files where they differ. In the dry run it caught a
   resolution error, a method a later patch removes, kept, that compiled nowhere (§5). A `range-diff` cannot see this,
   since it compares commits, not the series' net effect.
6. **Build the embedded jar** with the bot's toolchain, Gradle 9.9.1 (the distribution fastrsc's wrapper unpacks) on
   Temurin 27, under the build lock:

   ```sh
   JAVA_HOME=~/.asdf/installs/java/temurin-27.0.1+100000004 flock /tmp/headless-bot-java-build.lock \
     ~/.gradle/wrapper/dists/gradle-9.9.1-bin/*/gradle-9.9.1/bin/gradle -p <reference> :server:embeddedJar
   ```

   That build of `b62470c93` is byte-identical to `fastrsc-corpus/jars/b62470c93.jar` (sha256 `893dc55e…`). The
   checkout's own wrapper (Gradle 9.7.1, needing a JDK of 26 or less) gives other bytes. Copy the jar to
   `fastrsc-corpus/jars/<sha>.jar` and add it to `SHA256SUMS`.
7. **Rebase `upfixes` onto the new `main`** (`reference.sh rebase old-main new-main upfixes`), then `perf`. Each
   takes the same checks. In the dry run `upfixes` went onto all three new mains with no stop.

The alternative is to merge B into the reference: one resolution per conflicting hunk, against the patches' final
state. Measured on the three small branches, a merge conflicted in 2, 1 and 0 files, and the rebase stopped 5, 2 and 0
times. The rebase is the better choice while the patch series has to stay reviewable as patches (design §3). If
review moves to the net diff, the merge is cheaper, and corpus names survive without tags.

### 3.3 Corpora

1. **Replay every corpus against B's jar**, in differential mode, on GitHub's runners (`replay-checks.md` §5), once
   B's jar is in `fastrsc-corpus/jars/` (§3.2, step 6):

   ```sh
   tools/replays/gh-replays run --reference <B>                     # the published set, every corpus of it
   tools/replays/gh-replays run --reference <B> --files <corpus>    # a corpus of the set
   tools/replays/gh-replays rerun --not-clean                       # again, into the same jar, what was not CLEAN
   ```

   - `--reference` takes B's commit (a prefix of a jar's name in `jars/`), a jar's path, or a `ref/<id>` already sent.
     The jar goes age-encrypted to `ref/<id>` of the private recordings repository, id the first 12 digits of the
     commit its `openrsc-reference.properties` names, deleted after 7 days as a lab branch's tree is. Each shard
     replays its recordings into it, each with a loader of its own (`--fresh-loaders`: the reference's statics clash
     across replays), with the harness built at the run's ref (GitHub's `main`, or a lab branch with `--branch`).
   - Every recording is expected CLEAN, whatever fastrsc's expected verdicts are: the run fails on any that is not,
     and `fetch` sorts it as step 2 does: the CLEAN ones (valid at B), those DIVERGED at INIT by corpus, those DIVERGED
     later each with its first finding (tick, connection, bytes or digest, RNG), and those not replayed to a verdict.
     The public log has only counts and numbers, as any run's.
   - The run replays the set GitHub has (`tools/replays/full-set.corpora`, every corpus of the current recording).
     A corpus outside it replays in the local slots: `slot.sh rrec verify --no-dump --fresh-loaders --jobs 2 --target
     <B jar> <corpus>`.
   - Each recording boots on the data root its META names, A's, which the set publishes. When only the jar changed,
     that root is the same bytes as B's (§5). When the data files changed (§3.6), B's root is needed, and the run
     cannot take one: replay in the local slots, each world's directory apart (`rrec verify --data-root` takes one
     root for all files), with B's root and `--no-data-check`.
   - The same run into the recordings' own reference jar is step 3's determinism check, every recording CLEAN. Into
     `d66c9ff28` (run 47522726610, 82 minutes: fresh loaders and the reference's own speed make shards of 47 to 80
     minutes, four times a fastrsc run's): 3,457 of the 3,458 CLEAN. `LegendsQuestV2IT#completes_from_scratch` on
     Uranium (97,000 ticks) diverges at tick 97082 on its own jar, a `252 SEND_OPTIONS_MENU_CLOSE` and the digest's
     `players.interaction`, the same again in a rerun (47530357620), where fastrsc replays it CLEAN: a lockstep gap of
     the reference's, not yet explained.
2. **Sort the files.**
   - **CLEAN:** still valid at B. It stays under its A name: a file is valid at B exactly when it replays clean on B's
     jar.
   - **DIVERGED:** read the report's first finding (tick, opcode, bytes). It is an *expected divergence* only when the
     A→B diff explains it: the changed code ran at that tick and produces that difference. The cheap test is whether
     the finding's packet or message is one the diff touches. The sure test is the reference's coverage of B's changed
     hunks up to that tick (a gap, §7). An unexplained divergence is a bug in the rebase, so stop and find it.
   - **INIT failures** (the digest at boot differs) mean the boot changed. Old-base corpora fail this way today:
     `a9a7d0607-*`, `d417c9da8-*` and `d5f42d084-*` diverge at INIT on the RNG streams, because they predate the keyed
     streams (`captcha-font`, `global`, `pid-shuffle`, `plugin-order`, `session-id`). An upstream bump causes the same
     failure whenever the plugin census changes (§3.1, step 6). It also happens when anything new draws at boot. Every
     corpus is then re-recorded.
3. **Re-record** each diverging file, or every file after an INIT change, on B's reference, under the name
   `<B ref>-<bot>-<name>`:
   - bot-IT corpora (shakeout, exit, full, explorer*, staff, facade) need a headless-bot-java worktree whose `openrsc`
     submodule is at B's reference. The bot must also speak B's protocol (§3.7);
   - `tools/rerecord` corpora (the rev38–235 translations, hostile) are re-run by `rerecord`, `batch.sh` and
     `Hostile` against B's jar. They take minutes, not hours, on GitHub's runners with `tools/rerecord/gh-rerecord`
     (`replay-checks.md` §8), which also replays each new file into B's jar.
   - Check each new recording's determinism by replaying it on its own jar (CLEAN): in the local slots, or once it is
     published into the set (`replay-checks.md` §6), `gh-replays run --reference <B>`.
4. **Retire** an A corpus once its B recording exists and fastrsc replays it clean. Keep the A files for history.

### 3.4 Plugins

The plugins began as the codemod's translation of upstream's at A, and have been fastrsc's own code since. They hold
edits the codemod never wrote: each behaviour change, a deviation with its marker and its `content-port.md` §5.6 row;
and edits that change no behaviour and need neither, chiefly a `var _ =` holding an item's result that cannot fail or
whose failure makes or loses nothing (`engine-skeleton.md`, Checked results). So codemod(A) no longer equals the
committed content, and a merge cannot be checked against it. The user's rule (2026-11-21): upstream's content changes
are rare and small; they are translated into the edited plugins, and the plugins keep upstream's structure closely
enough that they can be.

1. **List upstream's plugin changes:** `git diff A B -- server/plugins` in the clone, file by file. Each file is at the
   same path under `content/src/main/java/fastrsc/content/plugins`; `citations.py files` names every fastrsc file that
   cites it besides.
2. **Translate each hunk into the committed file**, by hand or with an LLM, and read the result. What the codemod would
   write: the packages renamed; `Script script` passed to every helper that waits, reads the plugin's context or draws,
   and taken by every plugin method that does (`content-port.md` §5.2); each draw on the plugin's stream
   (`random(script, …)`); each clock read named by `content-port.md` §5.3's rule. fastrsc's edits around the hunk stay:
   a `var _` is kept, and a §5.6 site whose lines the hunk touches is read again (step 4).
3. **The codemod, where it helps.** For a new file, or one upstream rewrote, run the port tool at A and at B with
   today's tool: `content.sh port <reference checkout at A or B> <out>`, about 3 minutes each in a 1.5 GB heap, over the
   rebased reference and never over upstream itself (codemod output over plain upstream at A differs in 205 files, for
   the reference's keyed draws).
   - A new file comes in as codemod(B) writes it (§3.11); a deleted one goes.
   - A changed file can be merged three ways, the committed file as ours:
     `content.sh merge <codemod(A)> <codemod(B)> content/src/main/java <out>`, that is
     `git merge-file -p <committed> <codemod(A)> <codemod(B)>`. Where fastrsc edited near upstream's change it
     conflicts, and the conflict is resolved by hand, keeping the edit; in the i18n dry run every conflict was a §5.6
     guard beside a rewritten line (§4). A hunk that merges cleanly is read as a translated one is.
4. **Check every §5.6 row.** For each row whose upstream lines changed (`citations.py entries` and the content files in
   `report`), read upstream's change:
   - if it fixes the bug, drop the edit and the row, and note the fix in `upstream-bugs.md`;
   - if it moves the bug, re-apply the edit and move the row's lines.
5. **Replace the taken-whole sources** (`content-api/src/generated`) by codemod(B)'s.
6. **Compile `:content`, then run `:deviations:test` and `:content:test`.** A signature the call graph changed shows up
   at compile time: a plugin method that now waits or draws takes `Script script`. `CheckResultTest` fails on a new line
   that drops an item's result: read it beside upstream's, then hold it in `var _` where it cannot fail or its failure
   makes or loses nothing, or fix it as a deviation where it makes, loses or duplicates an item. `HandEditsTest` keeps
   §5.6 and the markers in step.

### 3.5 content-api and the core: which files learn of the change

There is no hand-kept map. The map is the citations, plus the facade's mirror by path:
- `citations.py files` names, for each changed upstream file, the facade file mirroring it and every fastrsc file that
  cites it anywhere. This is the complete list.
- `citations.py report` names the subset whose cited ranges changed. This is the precise list.
- Read the complete list. A hand port can depend on uncited lines of a file it cites. In the dry run,
  `PlayerStatRestore` cites `StatRestorationEvent.java:59-99` and `:130-151`, but the duel branch's change is at
  `:100-112`. Only the file-level list names it.
- **The facade's new members** come from the port tool's stubs. Diff the API copy after the B run against the copy
  after the A run. The A run alone is not a no-op on `main` today: it adds `run()` stubs to `DiscordService` and
  `Server`. So subtract A's stubs from B's.
- **Coverage of the map:** of upstream's 642 core files, 353 are cited by fastrsc (319 of them from code) and 233 have
  a facade mirror, so 428 are cited or mirrored. The other 214 are mostly data classes: 101 protocol structs, 28
  database structs, 9 `external` definitions and 8 utilities. A change to one of those is invisible to the tool unless
  someone cites it, with one exception: the protocol's incoming structs are compared field by field with fastrsc's
  `Inbound` records by `:server:differentialTest` (§3.7). In the dry run the duel branch's three struct files were
  the only unmapped ones. The test caught the incoming one, and the corpora the two outgoing ones. §7 proposes a
  table for the rest.

### 3.6 Data files and confs

1. **Build B's data roots** from B's jar: `dataroot.py <B jar> <dir>`.
   - It makes them as the bot does (`EmbeddedServers.extractData` and `customData`): `<jar sha16>` and
     `<jar sha16>-custom-6fea6389`.
   - It adds the empty `ipbans.txt` and `ipmutes.txt` a first boot writes. With them, the digests equal the recorded
     roots' (`b62470c93`'s custom root: `a7246afb…`, as in the hostile corpus's META).
   - `git diff --stat A B -- server/conf server/database server/*.conf` says what changed.
2. **Regenerate the derived tables** from B's jar and diff them:
   - `:world:extractQuests` (`quest-plugins.tsv`);
   - `:world:extractDrops` (`npc-drops.tsv`);
   - `command-order.tsv`, by `:content-tools:slices` (`content-slices.md`).
3. **Run `:world:differentialTest -Pworld.referenceJar=<B jar> -Pworld.upstreamServer=<upstream B>/server`.** It
   compares every `ServerConfiguration` field upstream assigns with fastrsc's `ServerConfig`, and the world image with
   the reference's loaded world. A new conf key fails as "no fastrsc component".
4. **Update the realm confs.** Copy B's `uranium.conf` and `rsccoleslaw.conf` into
   `backbone/src/test/resources/fastrsc/backbone/upstream/`. `DeployExamplesTest` then fails until `deploy/*.conf` has
   the new keys, in upstream's order and with upstream's values.
5. **Update the recorded confs.** A recording carries its confs in META, and Coleslaw's comes from the bot's checkout.
   A new key is off in every recording until the bot's conf sets it, so decide its value on the live worlds (§8) and
   set it there before re-recording.
6. **Rebuild the deployment's data root** (`deploy.md`, "The data root") from B's jar, once the corpora are recorded on
   it. Move the pin first, `DataRootManifest.SOURCE` and `JAR`, to B's commit and B's jar's SHA-256: `DataRootTool`
   takes no other jar, and a live boot refuses a root assembled from A's. The backbone suites that boot the live Main
   (`StopCountdownEngineTest`, `SocialTwoJvmTest`, `EngineOnBackboneTest`, `WorldDeathTest`, `WorldDeathPathsTest`)
   then need a `-Pfastrsc.dataRoot` assembled from B's jar too (`docs/backbone.md`, Tests).

### 3.7 Protocol

- **What changed:** `files` lists the parser, generator, handler and struct files that changed. The structs are
  unmapped today (§3.5).
- **Families 38, 69, 177, 203 and 235:** `:server:differentialTest -Pserver.referenceJar=<B jar>` runs upstream's own
  parsers and generators for them against fastrsc's.
  - It also compares each incoming struct's fields with fastrsc's `Inbound` record, whatever the family.
  - On the duel branch it failed 23 of 143 tests in five classes (the 177, 203 and 235 parsers, the malformed
    packets, and the authentic 235 recordings' `PLAYER_DUEL`, `DUEL_FIRST_ACCEPTED` and `DUEL_SECOND_ACCEPTED`). Each
    failure says `disallowBoosts` and `disallowGodSpells` are "a struct field the record lacks", although only the
    custom family reads them.
  - Outgoing structs have no such check.
- **The custom family**, which the bot and the custom client speak, has no such test beyond `StatsDifferentialTest`.
  The corpora are its check, so a custom-protocol change re-records every custom-client file that reaches the changed
  packet.
- **New server configs** (`ActionSender.prepareServerConfigs`) change the login of every custom-client session, so
  every custom-client corpus re-records. The duel branch adds two (91, 92).
- **The bot is a client too.** Before re-recording, check that it parses B's packets: a longer config list or a new
  duel byte.
- `docs/protocol-layer-branches.tsv` cites every protocol branch by line, and `citations.py` moves it.

### 3.8 Database

- **What changed:** `git diff --stat A B -- server/database server/src/com/openrsc/server/database`. Upstream's
  schema is `database/{mysql,sqlite}/{core,retro}.*`, with `addons/`, `patches/` and `upgrades/`; its queries are in
  `database/impl` and its rows in `database/struct`.
- **The reference** takes its SQLite schema from its own jar (`data/database`, with the custom addons appended), so
  recordings at B use B's schema automatically.
- **fastrsc's store** is its own Postgres schema (`backbone/.../db/V*.sql`). A column the game now reads or writes
  needs a migration, numbered after the last one any branch uses (`V10`). Its row field goes in `CharacterRow`, and
  `SAVED` digests it.
- **The importer** reads a live upstream database at that server's own version, not at the pin. Keep reading the
  older schema beside the new one. A row the game migrates at load needs the same migration on import (§4, the
  language key).

None of the four branches touches the database schema.

### 3.9 Citations

1. Run `citations.py --upstream <repo> --from A --to B rewrite`. It moves every `moved` citation in place: same text,
   new numbers. On the duel branch it moved 1,034 citations in 121 files. A report of the rewritten tree against B
   then places every citation it placed before, with no new invalid ones.
2. Every `changed` citation is in `report`'s list, and fixing it is part of reading that file (§3.5).
3. Bump the pin in `CLAUDE.md`, design §2 and the docs' headers, as one commit with the rewrite.

Before the first bump, clean what the tool cannot place at A:
- 176 `invalid` citations: past the end of the file at A, or a bare `:N` taken for the wrong file in a long table
  row. Example: `Point.java:640-685`, where upstream's `Point.java` has 683 lines.
- 43 `ambiguous` ones: `Skills.java` without `model/` or `constants/`. Contrary to `upstream-bugs.md`'s note, file
  names are not unique in `server/`: `Skills.java` and `Quests.java` exist twice, as do several structs.
- 119 `reference` ones, preceded by "reference": they move with the reference's rebase, not with upstream. The tool
  skips them. Follow them by hand with the rebase's diff, or teach the tool to resolve them in the reference's tree
  (§7).

### 3.10 U-entries and §5.6 rows upstream fixed

1. `citations.py entries` lists the candidates. Read upstream's change against each entry's reproduction.
2. **Upstream fixed it:**
   - drop fastrsc's deviation code and its design §2 or §5.6 entry;
   - mark the U-entry "fixed upstream at B";
   - drop the reference's lockstep fix if `upfixes` carries one;
   - record the reproduction on B's reference, and replay it on fastrsc. fastrsc must replay it clean, and the
     deviation's old A recording must be retired.
3. **Upstream fixed part of it:** keep the rest as a deviation and say which part is upstream's now (§5.1).
4. **Upstream changed the code but not the bug:** move the citations and keep the deviation.

### 3.11 New content and coverage

1. **New plugin files and handlers:** port them (`-Pport.files=`), then measure: `:content-tools:slices` against B's
   corpus, and JaCoCo on the reference (`coverage.md`).
2. **New conf keys and options** need a recording with them on. The duel branch's options are off on every confs
   upstream ships except Cabbage and Coleslaw, so the dry run recorded a scenario with them set (§5.3).
3. **Changed behaviour** that no corpus reaches is listed as unverified in `content-port.md` §7.6, until a scenario
   reaches it.

### 3.12 fastrsc at B

Merge the content, the facade and the core changes. Then:
- the tests, with a data root (`scratch-lead/verify.sh`);
- every B recording replays clean;
- every A recording that is clean on B's reference replays clean on fastrsc;
- an A recording that diverges on B's reference diverges on fastrsc at the same tick (it is retired anyway).

## 4. i18n (`feature/i18n-translations`)

Assessed, not ported. Upstream at `90324e571`: 30 commits on A, 2,188 files, +337k lines.

**What it is.** Every line the server says moves into catalogs, `conf/server/languages/<topic>/<name>[_<lang>][_proper].properties`:
- 1,060 new files, 27,160 English lines and 32,624 Dutch ones, all ICU MessageFormat;
- 519 generated key classes, `server/src-generated/com/openrsc/server/i18n/text/*Text.java`;
- 26 new core classes, `com.openrsc.server.i18n`;
- the ICU4J 76.1 jar.

Plugins pass keys, not strings: `say`, `npcsay`, `mes`, `multi`, `message` and the generic-object helpers take
`Text...`, and the `String` forms are gone (`Functions.java`). A `Text` renders per reader, by language, by style
(`authentic`, the default, keeping RSC's mistakes; or `proper`) and by form of address.

New for players:
- `::setlanguage`, `::setstyle`, `::setaddress`, `::style` and `::address`;
- `::language` changes meaning;
- `default_language` and `want_translated_entity_names` in the confs;
- the player's choices go in the player cache (`language`, with a migration of the old `preferredLanguage` key at
  load, `PlayerService.java`).

English in the default style and address is meant to be byte-identical to A.

**Does the codemod run over it?**
- **As it stands, it runs and is wrong.** The port tool finishes over upstream's i18n tree, but `Sources` does not
  parse `server/src-generated`, so the key classes do not resolve. 15,999 calls do not resolve: `npcsay` 6,728, `say`
  3,648, `mes` 3,365, `multi` 1,447, `systemMessage` 412, `badSyntax` 292, and others. Those are the dialogue helpers
  that wait, so their callers are not marked as waiting. The output has 1,493 `Script script` parameters and 8,105
  calls passing the script, against 1,646 and 23,844 at A. It would not compile, and where it did, it would not wait.
- **With `src-generated` added to the symbol solver** (four lines in `Sources`): 1,637 parameters and 23,804 calls,
  which is A's shape less the code i18n removed.
- **The facade tool also has to learn the root.** It finds each core type under `server/src` only, and it fails
  sorting a key class it cannot place. Taking the key classes whole took 22 lines across `Sources`, `Facade` and
  `Codemod` in the dry run's clone (`dryrun`, `a726c43` and `cee2aa7`). Over A, which has no such root, the patched tool
  gives the same output, file for file.

**How many plugin files conflict in the merge?**
- **Upstream changes 450 of the 470 plugin files** it shares with fastrsc. 21 stay as they are.
- **Against the committed content, 8 files conflict, with 13 hunks.** All are among the 14 hand-edited files of
  §5.6: `Admins`, `Event`, `PlayerModerator` (3), `RegularPlayer` (2), `CommunityInstructor` (3), `MagicInstructor`,
  `DemonSlayer` and `ErnestTheChicken`.
  - The other 6 hand-edited files merge cleanly, and 436 files are taken as the codemod writes them.
  - Each conflict is a §5.6 guard beside a line i18n rewrote: a `menu == -1` return under a `multi` whose options
    became keys, or a `::command` argument test beside its usage line. The resolution is mechanical: take the keys,
    keep the guard, and change `String[]` to `Text[]`.
  - Of §5.6's 44 rows (as the table stands on `upfixes2`), 7 cite lines i18n changed, so they are read again. The other
    37 cite lines it only moved, and `rewrite` moves them. On the three small branches all 44 stay the same.
- **How the count was made.** There is no rebased reference to run the codemod over, so it was approximated:
  - upstream's i18n change was transplanted onto codemod(reference A), and its conflicts resolved toward i18n;
  - that was merged into `content/`.
  - The transplant itself conflicts in 105 files (261 hunks), wherever a line i18n rewrote also differs by the
    reference's keyed draws (`random(script, …)`). In the real procedure the codemod re-derives those parameters over
    the rebased reference, and they never conflict.

**What breaks, layer by layer:**
- **Reference:** merging the branch into the reference conflicts in 36 files (48 hunks):
  - 21 plugin files, where the reference's lockstep and test-command patches meet the catalog keys;
  - 14 core files (`Player`, `Server`, `CombatEvent`, `NpcBehavior`, six handlers, `CaptchaGenerator`, `I18NService`,
    `PlayerService`, `WildernessCycleEvent`);
  - `server/build.gradle`, which the reference replaced by `build.gradle.kts`. The new `src-generated` root, the key
    generator task and the catalogs as resources have to be ported there.
  - The determinism lint finds three lines:
    - two `System.currentTimeMillis()` reads in the mute messages that i18n rewrote (`RegularPlayer.java:689` and
      `Player`), where the reference reads `getWorld().now()`. The merge conflicts there, and the lint checks the
      resolution;
    - a `ConcurrentHashMap` of missing catalog lines, a log cache, which is benign.
- **Corpora:** if English is byte-identical as the branch says, every A corpus replays clean on an i18n reference, apart
  from files that run `::language` (U80's explorer files). That replay is the cheapest proof of the branch's own claim,
  and should come before any port.
- **Codemod:** as above. `Sources` resolves `server/src-generated`, and the port tool takes the generated key classes
  whole, as it takes `ItemId`, into `content-api/src/generated`.
- **Facade:** once the port tool knows the generated root, it gives the i18n surface.
  - 461 i18n files are taken whole: the key classes the plugins reach, and the enums `Style`, `Address` and
    `AddressForm`.
  - 13 new facade types are stubbed: `Text`, `TextKey` to `TextKey5`, `CatalogKey`, `I18NService`, `EntityName`,
    `Audience`, `Language` and `MessageSyntax`.
  - 42 new members are stubbed in 14 existing facade files: the `Text` forms of `say`, `npcsay`, `mes`, `multi`,
    `npcYell` and the generic-object helpers in `Functions`, `systemMessage` and `badSyntax`, and members of
    `Player`, `ActionSender`, `World`, `Server`, `SpellHandler`, `RuneScript`, `Option`, `ChatMessage`, `Task`,
    `HourlyNpcLootEvent`, `Gems`, `Metals` and `Durations`.
  - Each stub is a body to write by hand, rendering the English line through the catalogs.
  - The `String` forms the plugins no longer call stay, dead.
  - Two calls stay unresolved, both `groupName` in `Admins`.
- **Core:**
  - `citations.py`:
    - 2,467 citations change, in 204 fastrsc files: 78 in `server`, 44 in the facade, 23 docs;
    - 7,760 only move;
    - 11 point into deleted files;
    - `entries` flags 33 U-entries.
    - `files`: 572 upstream files changed (450 by the codemod, 56 facade mirrors, 65 cited core files, 1 taken
      whole), with none unmapped, and 1,601 added.
  - fastrsc's engine says its own lines too, in about 440 literal call sites in 35 files of `server`.
  - English only: those stay as they are, frozen.
  - Translations: each becomes a catalog key, and each send renders for its receiver. A group send (global chat
    notices, `::groupteleport`'s message) renders once per language.
- **Data:** the catalogs are data files under `conf/server`, so they arrive in the data root with B's jar (§3.6).
- **Persistence:** no schema change. The importer, or the load, must migrate `preferredLanguage` as upstream's load
  does.
- **Timing:** `calcDelay(Player, Text)` measures the rendered line, so a dialogue's pacing depends on the reader's
  language. For English it is unchanged. For a translated reader it differs, and a recording on the reference shows
  it.

**What fastrsc needs if the catalogs land:**
1. **English only** (the minimum, and enough for the user's decision that English is frozen):
   - the codemod and facade changes above;
   - a `Text` facade that renders the English catalog line;
   - ICU4J for `MessagePattern` and `PluralRules`, at upstream's version;
   - the corpora prove it.
   - Players who pick `proper` or another form of address get upstream's other English lines, and those need
     recordings.
2. **Translations as well:**
   - a language, style and address per player, read and saved in the player cache;
   - the engine's own lines moved to catalog keys;
   - recordings of a Dutch reader for each kind of line.

   Upstream's rendering (`Template`, `Style`, `Address`, `Language`) can be taken whole, like the key classes, if its
   code is free of the server's state.

**Estimate:**
- an English-only port: 3–5 days after the reference rebase, which itself takes a day or two for its 48 hunks;
- translations: 1–2 weeks more, mostly the engine's lines and the recordings.

## 5. The dry run

All in `fastrsc-data/scratch/upstream-tracking/`:
- `upstream.git`, a bare clone of upstream's checkout;
- `reference`, a clone of fastrsc-reference with upstream's branches fetched;
- `fastrsc`, a clone of `main` (`9cd57d6`) on branch `dryrun`;
- `trees/` (worktrees of those clones), `jars/`, `dataroots/`, `codemod/`, `merge/`, `recordings/`, `replays/` and
  `citations/`.

No branch of fastrsc-reference or of the user's checkouts changed.

| | `fix/double-login-phantom` | `perf/ground-item-crowds` | `feature/duel-no-boosts` |
|---|---|---|---|
| Upstream | 1 commit, 2 files | 3 commits, 3 files | 3 commits, 23 files (13 server `.java`, 7 confs, 3 client) |
| Reference rebase | 5 stops (`LoginExecutor` ×3, `LoginRequest` ×2); a merge conflicts in 2 files | 2 stops (`GroundItem` ×2); a merge conflicts in 1 | clean |
| `upfixes` onto it | clean | clean | clean |
| Determinism lint | 1, benign (`pendingLogins` is a `ConcurrentHashMap` set, never iterated) | 2 clock reads, fixed in a new patch | none |
| Interdiff | caught a bad resolution (`LoginExecutor.idle()` kept, which `01ba8f3f3` removes; it fails to compile), fixed; then no file differs | the two lint files only | no file differs |
| B's jar | `f6bc444e6.jar` | `c2cd8d08c.jar` | `24a0df5fb.jar` |
| Data root | same digest as A's | same digest as A's | differs (`uranium.conf`, `default.conf`) |
| Differential tests | not run (no conf, data or protocol change) | not run (same) | `:world:` 2 config fields lacking; `:server:` 23 of 143 failed on `PlayerDuelStruct`'s two fields |
| `DeployExamplesTest` with B's confs | unchanged confs | unchanged confs | fails on the two keys |
| Plugin files upstream changed | 0 | 0 | 0 |
| Codemod B against A | identical: content, taken-whole files, facade stubs | identical | identical |
| `citations.py` | 39 changed citations, 212 moved; 16 files to read | 25 changed, 748 moved; 16 | 110 changed, 1,034 moved; 16 |
| `files` | 2 upstream files, both mapped | 3, all mapped | 13, 3 unmapped (the duel structs) |
| `entries` | U1, U2, U3, U25, U31 | U75, and U160 once filed | none |
| A corpora on B's jar | hostile CLEAN 38/38 | hostile CLEAN 38/38; explorer6 CLEAN 11 of 11 run, stopped for the slots | hostile DIVERGED 38/38 and explorer6 73/77, every one at tick 0 on the server configs' two new bytes (the other 4 have no ticks): an expected divergence, so every custom-client corpus re-records |

The codemod's base check passed: codemod(`b62470c93`) equals the committed content in all but the 14 files of §5.6's
table, and the taken-whole sources are identical. Codemod output over plain upstream differs from it in 205 files,
because the call graph sees the reference's keyed draws. So the codemod must run over the rebased reference, never
over upstream itself.

### 5.1 `fix/double-login-phantom`: a deviation becomes upstream's

Upstream's fix:
- adds a set of logins accepted but not yet joined (`LoginExecutor`);
- `validateLogin` refuses a hash in that set with `ACCOUNT_LOGGEDIN` (`LoginRequest.java:244` at A, `:251` at B).

This is the first half of fastrsc's first deliberate deviation (design §2, U1). `Logins.java:1465-1469` already
refuses a pending login. Its second half, testing the account a former name leads to (U2), stays fastrsc's own:
upstream still tests the typed name's hash.

`entries` named U1 and U2, and also U3, U25 and U31, whose cited lines moved without their bugs changing.

The proof, with a scenario `double-login` (two logins of one account in one tick, then a third) recorded by `Hostile`
on Coleslaw and Uranium:

| Recorded on | Two logins in one tick answered | Replayed on its own jar | Replayed on fastrsc `main` (unchanged) |
|---|---|---|---|
| reference A (`b62470c93`) | 86 and 86: both let in, the second dropped at join (U1) | CLEAN, 2/2 | DIVERGED, 2/2: at the second connection's login response (Coleslaw tick 9, Uranium tick 7), where fastrsc answers 4 |
| reference B (`f6bc444e6`) | 86 and 4: the second refused | CLEAN, 4/4 (with `twice`) | CLEAN, 4/4 |

fastrsc already behaves as B does. The deviation's first half is upstream's now, with no change to fastrsc's code. A
third login once the first has joined is answered 4 on every server.

What the bump does in fastrsc:
- no engine change;
- the comment at `Logins.java:1466` keeps only the former-name half;
- design §2's entry is narrowed;
- U1 is marked fixed upstream at B;
- `upfixes` needs nothing, since U1 was never a lockstep patch.

### 5.2 `perf/ground-item-crowds`: a "perf" branch that changes behaviour

Two of its three commits are performance only:
- `31f5e7585` scans the regions' items in place, in the same region order as A's `getLocalGroundItems`
  (`RegionManager.java:102-112`);
- `d1cae389c` reads the clock once per update.

`d1cae389c` added two wall-clock reads (`GameStateUpdater`, the new `GroundItem.isInvisibleTo(player)`). Git merged
them without a conflict, and the lint found them. In lockstep they would make ground-item visibility depend on wall
time. The dry run's new reference patch reads `now()` instead.

The other commit, `dc246fad1`, fixes a bug. At A, `belongsTo` gives every item to any member of a loot-sharing party
(`GroundItem.java:107-117`), so such a member sees and can take everyone's private drops. It was uncatalogued, and is
filed now as U160. fastrsc reproduces A's behaviour (`model/GroundItem.belongsTo`), and `citations.py` flags it:
`GroundItem.java:107-130` changed. The user decided to fix it ahead of the bump, as `dc246fad1` does (§8), so this
bump retires that deviation.

`entries` named U75. Its `GroundItem.java:107-108` citation is a null player's `getParty()`, which still throws at B, so
U75 stands.

On B's jar, the A corpora replayed clean (§5's table): with the lint's patch, the in-place scan and the single clock
read change no byte. No corpus covers U160's case, a loot-sharing party beside another player's private drop, so the
corpora cannot tell A's rule from B's. The dry run added a `Hostile` scenario, `share-loot`, recorded on A's and B's
reference (Coleslaw):
- a leader makes a party and invites a second player, who accepts;
- the leader turns loot sharing on;
- a third player, in no party, drops 100 coins;
- the member takes them within the dropper's private minute.

| Replayed on | `share-loot` recorded on A | recorded on B (`c2cd8d08c`) |
|---|---|---|
| its own jar | CLEAN | CLEAN |
| B's jar | DIVERGED at tick 24, `SEND_GROUND_ITEM_HANDLER`, on both members' connections: A shows them the coins during the dropper's private minute, B does not | |

That divergence is the expected one: `dc246fad1`'s change to `belongsTo`, and nothing else in the bump, explains it.
On A the member took the coins (`inv hslb {10=100}` after the take); on B they stayed on the ground. Both halves of
U160 are recorded. The recording with the member on the drop's tile is `recordings/loot2-*/Hostile#share-loot.rrec`
in the scratch directory; the first, with the member off the tile, shows the visibility alone.

fastrsc cannot replay either recording past the join. It announces a joining member in party chat, a deliberate
deviation (design §2; upstream's test at `Party.java:41` compares strings by reference and never sends it). The
reference's `upfixes` branch does not carry it, so fastrsc diverges at tick 20 on the join, before the drop (§7).

### 5.3 `feature/duel-no-boosts`: confs, protocol and a gameplay change

Every layer the citation map named was right:
- `ServerConfiguration` (two keys), and the custom protocol: parser, generator and the server configs;
- `Duel` (six options), `PlayerDuelHandler`, `Skills.removeBoosts`;
- `StatRestorationEvent`: the "returned to normal" message moves out of the timer test, which changes nothing unless a
  stat is normalized from outside the timer;
- `SpellHandler` (no god spells), and `Functions.boostStat`, a facade body.

The checks that caught it mechanically:
- `:world:differentialTest` against B's jar and upstream's B tree: 319 config fields compared, 2 differ,
  `WANT_DUEL_NO_BOOSTS` and `WANT_DUEL_NO_GOD_SPELLS`, "no fastrsc component" (Uranium and Coleslaw, 29 s);
- `DeployExamplesTest` with B's `uranium.conf` and `rsccabbage.conf`: fails on `want_duel_no_boosts` and
  `want_duel_no_god_spells`;
- the server configs grow from 90 entries to 92 for every conf, so every custom-client session's login bytes change.

What the citation map misses:
- `PlayerStatRestore` cites `StatRestorationEvent.java` but not the changed lines (§3.5);
- the three duel structs are unmapped. `:server:differentialTest` caught the incoming one, `PlayerDuelStruct`: 23 of
  143 tests failed on the two fields `Inbound.PlayerDuel` lacks (§3.7). The outgoing two show only in the corpora.

The fastrsc side, as far as the dry run took it (`dryrun` branch, `b33cfd2`): the two keys (`ServerConfig.Custom`,
`ConfigParser`) and the two server config bytes (`ServerConfigs`). The duel options themselves (parser, generator,
`Duels`, `Skills`, `Magic`, the facade's `boostStat`) are left: an ordinary feature port of about a day, with the
recorded scenario as its test.

The scenarios `duel`, `duel-fight` and `duel-no-boosts` were recorded on B's reference:
- on Coleslaw with both keys on, which is how upstream's Coleslaw conf ships them;
- on Uranium with both keys off.

`duel-no-boosts` stakes nothing, sets both new options with the six-byte settings packet, and starts a duel with a
boosted attacker.

| Replayed on | Uranium (keys off) | Coleslaw (keys on) |
|---|---|---|
| reference B, its own jar | CLEAN 3/3 | CLEAN 3/3 |
| fastrsc `main` | DIVERGED 3/3 at tick 0: `SEND_SERVER_CONFIGS` | DIVERGED 3/3 at tick 0: `SEND_SERVER_CONFIGS` |
| fastrsc with step 1 (`b33cfd2`) | CLEAN 3/3 | DIVERGED 3/3 at the first duel packet that carries the new bytes: `SEND_DUEL_SETTINGS` (ticks 17, 17), `SEND_DUEL_CONFIRMWINDOW` (tick 18) |

Each divergence is where the remaining port begins. With the keys off, upstream's parser refuses the six-byte settings
packet as fastrsc does, and step 1 is the whole change.

### 5.4 What a bump costs

Measured in the dry run, on the shared box:
- **Survey:** `citations.py` takes 4 s per command.
- **Reference:** the rebase takes seconds, plus a few minutes per stop. The embedded jar takes 35–40 s.
- **Codemod:** each run takes about 3 minutes, so 6–7 minutes for A and B. The merge takes seconds.
- **Tests:** `:world:differentialTest` takes 29 s for two configs; `:server:differentialTest` a few minutes.
- **Replays:** about 5 minutes per jar for the 38 hostile files, once a slot is free.
  - Slots were the bottleneck: with four other agents queued, a replay waited over an hour for one.
  - A bump's full re-recording of the bot-IT corpora (the full suite, the explorers) is hours of slots, so plan it
    when the box is quiet.

## 6. Tools

Committed in `tools/upstream/`:

| Tool | Does |
|---|---|
| `citations.py report`, `files`, `map`, `entries`, `rewrite` | §3.1, §3.5, §3.9, §3.10. Reads git only, 4 s over the whole tree. |
| `reference.sh rebase`, `continue`, `interdiff`, `lint` | §3.2. Trains rerere on the reference's merges, rebases with them kept, checks the patch set and the new code. |
| `content.sh port`, `merge` | §3.4. The port tool into scratch roots from `ported.txt`, and the three-way merge of codemod trees. |
| `dataroot.py` | §3.6. B's data roots from B's jar, with the digests recordings carry. |

`reference.sh` was rerun after the dry run on a fresh branch for `perf/ground-item-crowds`. rerere remembered both of
the bump's resolutions, so it went through with no stop and gave the dry run's tree exactly. Keep the bump clone's
`rr-cache`: `upfixes` and `perf` rebase through the same hunks.

## 7. Gaps, with estimates

| Gap | Why it matters | Estimate |
|---|---|---|
| An upstream-to-fastrsc table for the 214 core files nothing cites or mirrors (101 protocol structs, 28 database structs, `external`, utilities), read by `citations.py files` | a change to one is invisible today, except an incoming struct's fields, which `:server:differentialTest` compares | half a day (the structs by pattern) |
| Clean the 176 invalid and 43 ambiguous citations at A | they cannot be followed; `Skills.java` is ambiguous in 43 places | half a day to a day, from `report`'s list |
| `rrec verify` with a data root per world, or one taken from the target jar | a corpus replayed on B's jar boots with A's data otherwise, and the GitHub run (§3.3) cannot take B's root | 2–3 hours, then the root published beside the jar |
| Classify divergences: the reference's coverage of B's changed hunks up to the first diverging tick | "expected divergence" is a judgement today | 1–2 days |
| A differential test of the custom family's parser and generator (as `rev235`'s) | the custom protocol is checked by corpora only; the duel bytes would fail there first | 1–2 days |
| Recording plumbing per bump: a headless-bot-java worktree whose submodule is B's reference, the bot taught B's protocol, the bot's confs given new keys | the bot-IT corpora are the bulk of the evidence | per bump: hours to a day; the full IT suite's re-recording is several hours of slots |
| A one-time flattening of the reference's four merges, or a move to merging upstream | rerere covers it today; a linear series rebases with no training | 2–4 hours, optional |
| A check that a plugin edit outside §5.6 changes no behaviour | `HandEditsTest` checks the marked edits only; an unmarked behaviour change is caught by review and the corpora alone | none built: each plugin diff is read, and the corpora replayed |
| `citations.py` following the 119 `reference` citations through the reference's own rebase (its tree and diff in place of upstream's) | they go stale at every rebase today | 1–2 hours |
| The port tool's `src-generated` support (the dry run's 22 lines in `Sources`, `Facade`, `Codemod`) with a test | needed by any upstream with generated sources, i18n first | 2 hours |
| `upfixes` carrying every deliberate deviation a scenario can cross, the party-join announcement first | a recording that crosses a deviation `upfixes` lacks diverges on fastrsc there and proves nothing after it; U160's proof stops at a party join (§5.2) | an hour per deviation, plus a sweep of design §2 for the rest: half a day |
| i18n | §4 | an English-only port 3–5 days after a 1–2 day reference rebase; translations 1–2 weeks more |

## 8. Decisions

Decided (the user and the lead, 2026-11-16):

1. **What to follow:** upstream `develop`, at commits we choose. Tags are not an option: the last is `ORSC-5.30.0`
   (2024-01-31), and `stable` is 196 commits behind A. (The user.)
2. **Cadence:** none. A bump happens when the user asks for one, when a change matters. (The user.)
3. **U160:** fixed in fastrsc now, as a listed deviation (design §2) that matches upstream's `dc246fad1`, so it retires
   itself when a bump brings that commit in (§3.10). (The user.)
4. **The reference:** its patch series is rebased onto B (§3.2), with the interdiff check gating the result. (The
   lead.)
5. **Corpora after a bump:** only the diverging files are re-recorded, A-named and B-named corpora side by side. A
   change to the plugin list or to the login's server configs re-records everything (§3.3). (The lead.)
6. **i18n:** not yet. fastrsc stays on a pre-i18n upstream until the user decides. (The user.)

Open:

1. **Which pending branches, in what order**, when the user asks for a bump. The dry run's order is
   `fix/double-login-phantom` (it shrinks fastrsc's deviations), then `perf/ground-item-crowds` (it retires U160's
   deviation), then `feature/duel-no-boosts` (its two keys on for Cabbage and Coleslaw as upstream ships them, and the
   bot's Coleslaw conf given the same).
2. **i18n's opt-in English:** `::setstyle proper` and `::setaddress` give English lines that differ from A's. Does
   "English is frozen" cover the default style and address only, so that fastrsc offers the options as upstream does,
   or should fastrsc refuse them?

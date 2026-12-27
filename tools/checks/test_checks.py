#!/usr/bin/env python3
"""checks.py place over a throwaway fetched run: a shard that skipped the task never overwrites the built file. The wait
for a run (tools/gh/lib.sh's await_run) and `gh-check fetch` against a stub gh: a watch that ends early, or a look GitHub
does not answer, never ends the wait while the run is still going, and a run not completed is never fetched. What a
change reaches (checks.py affected) over this tree, the weights of every project's test classes, the map renderer's and
the bot's among them (checks.py times), and what a failed run runs again (checks.py failed). The tree sent
is the checkout as it is (tools/gh/lib.sh's same_as_checkout).

    python3 -I tools/checks/test_checks.py
"""

import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, 'checks.py')
GH_CHECK = os.path.join(HERE, 'gh-check')
LIB = os.path.join(HERE, '..', 'gh', 'lib.sh')

# The stub gh: `run watch` exits with the next of watch.codes (0 once they are used up), `run view --json status` says
# the next of statuses (the last once they are used up; `-` for no answer), `--json conclusion` success, `api` (a run's
# jobs, as await_shards' query prints them: each job's shard, status, conclusion, and whether its results and its
# Gradle are done) the next of the files jobs.1, jobs.2, ... (the last once they are used up;
# one holding `-` for no answer), `run download` nothing. Logs each call.
STUB_GH = r'''#!/bin/bash
S=$STUB_STATE
echo "gh $*" >> "$S/calls"
next() {
  local f=$S/$1 line
  line=$(head -n 1 "$f")
  [ "$(wc -l < "$f")" -le 1 ] || sed -i 1d "$f"
  echo "$line"
}
case "$1 $2" in
  "run watch")
    [ -s "$S/watch.codes" ] || exit 0
    code=$(head -n 1 "$S/watch.codes"); sed -i 1d "$S/watch.codes"; exit "$code" ;;
  "api "*)
    n=$(($(cat "$S/jobs.n" 2> /dev/null || echo 0) + 1))
    [ -f "$S/jobs.$n" ] && echo "$n" > "$S/jobs.n" || n=$((n - 1))
    [ "$(cat "$S/jobs.$n")" != - ] || { echo "HTTP 502" >&2; exit 1; }
    cat "$S/jobs.$n" ;;
  "run download") ;;
  "run view")
    case "$*" in
      *"--json status"*) s=$(next statuses); [ "$s" != - ] || { echo "HTTP 502" >&2; exit 1; }; echo "$s" ;;
      *"--json conclusion"*) echo success ;;
      *) exit 1 ;;
    esac ;;
  *) exit 1 ;;
esac
'''
OLD, NEW = 1_700_000_000, 1_700_000_600


def write(path, text, mtime):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8') as f:
        f.write(text)
    os.utime(path, (mtime, mtime))


class PlaceTest(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.run_dir = os.path.join(self.tmp.name, 'run')
        self.top = os.path.join(self.tmp.name, 'checkout')
        write(os.path.join(self.top, 'docs/deviations.md'), 'old', OLD)

    def tearDown(self):
        self.tmp.cleanup()

    def shard(self, n, rel, text, mtime):
        write(os.path.join(self.run_dir, f'shard-{n}', 'fetched', rel), text, mtime)

    def place(self):
        out = subprocess.run([sys.executable, '-I', SCRIPT, 'place', self.run_dir, self.top],
                             check=True, capture_output=True, text=True).stdout
        return out

    def read(self, rel):
        with open(os.path.join(self.top, rel), encoding='utf-8') as f:
            return f.read()

    def test_a_skipped_shard_after_the_built_one_does_not_overwrite_it(self):
        self.shard(0, 'docs/deviations.md', 'rendered', NEW)
        for n in range(1, 12):
            self.shard(n, 'docs/deviations.md', 'old', OLD)
        out = self.place()
        self.assertEqual('rendered', self.read('docs/deviations.md'))
        self.assertEqual('fetched docs/deviations.md (shard-0)\n', out)

    def test_a_skipped_shard_before_the_built_one_does_not_win_either(self):
        self.shard(0, 'docs/deviations.md', 'old', OLD)
        self.shard(5, 'docs/deviations.md', 'rendered', NEW)
        self.shard(9, 'docs/deviations.md', 'old', OLD)
        self.place()
        self.assertEqual('rendered', self.read('docs/deviations.md'))

    def test_of_copies_equally_new_the_one_that_differs_from_the_checkout(self):
        self.shard(0, 'docs/deviations.md', 'rendered', OLD)
        self.shard(1, 'docs/deviations.md', 'old', OLD)
        self.place()
        self.assertEqual('rendered', self.read('docs/deviations.md'))

    def test_a_file_one_shard_built_comes_back_and_keeps_its_time(self):
        self.shard(3, 'backbone/build/libs/fastrsc-deployment.jar', 'jar', NEW)
        self.place()
        self.assertEqual('jar', self.read('backbone/build/libs/fastrsc-deployment.jar'))
        self.assertEqual(NEW, int(os.stat(os.path.join(self.top, 'backbone/build/libs/fastrsc-deployment.jar')).st_mtime))

    def test_no_fetched_files_places_nothing(self):
        os.makedirs(os.path.join(self.run_dir, 'shard-0'))
        self.assertEqual('', self.place())
        self.assertEqual('old', self.read('docs/deviations.md'))


class AwaitRunTest(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.state = os.path.join(self.tmp.name, 'state')
        self.bin = os.path.join(self.tmp.name, 'bin')
        os.makedirs(self.state)
        os.makedirs(self.bin)
        for name, text in (('gh', STUB_GH), ('sleep', '#!/bin/bash\necho "sleep $*" >> "$STUB_STATE/calls"\n')):
            path = os.path.join(self.bin, name)
            with open(path, 'w', encoding='utf-8') as f:
                f.write(text)
            os.chmod(path, 0o755)
        self.env = dict(os.environ, PATH=self.bin + os.pathsep + os.environ['PATH'], STUB_STATE=self.state,
                        GH_REPLAYS_REPO='Test/Repo', FASTRSC_REPLAYS_KEY=os.path.join(self.tmp.name, 'age.key'),
                        AWAIT_TRIES='3')

    def tearDown(self):
        self.tmp.cleanup()

    def given(self, name, *lines):
        with open(os.path.join(self.state, name), 'w', encoding='utf-8') as f:
            f.write(''.join(line + '\n' for line in lines))

    def calls(self, prefix):
        with open(os.path.join(self.state, 'calls'), encoding='utf-8') as f:
            return [line for line in f.read().splitlines() if line.startswith(prefix)]

    def await_run(self):
        return subprocess.run(['bash', '-c', 'set -euo pipefail; TOOL=gh-check WF=checks.yml; . "$0"; await_run 7 20; echo back',
                               LIB], env=self.env, capture_output=True, text=True, cwd=self.tmp.name)

    def test_a_watch_that_ends_early_is_started_again_until_the_run_has_completed(self):
        self.given('watch.codes', '1', '0')
        self.given('statuses', 'in_progress', 'queued', 'completed')
        out = self.await_run()
        self.assertEqual(0, out.returncode, out.stderr)
        self.assertEqual('back\n', out.stdout)
        self.assertEqual(3, len(self.calls('gh run watch 7 -R Test/Repo --interval 20')))
        self.assertIn('the watch of run 7 ended with the run in_progress: watching again', out.stderr)

    def test_a_look_github_does_not_answer_is_tried_again(self):
        self.given('statuses', '-', '-', 'in_progress', '-', '-', 'completed')
        out = self.await_run()
        self.assertEqual(0, out.returncode, out.stderr)
        self.assertEqual(6, len(self.calls('gh run watch')))

    def test_a_run_github_keeps_not_answering_for_fails_naming_the_way_back(self):
        self.given('statuses', '-')
        out = self.await_run()
        self.assertEqual(1, out.returncode)
        self.assertEqual('', out.stdout)
        self.assertIn('run 7: GitHub did not say its status 3 times in a row; gh-check watch 7, then gh-check fetch 7',
                      out.stderr)

    def test_watch_follows_the_run_past_an_early_end_and_says_how_it_ended(self):
        self.given('watch.codes', '1')
        self.given('statuses', 'in_progress', 'completed')
        out = subprocess.run([GH_CHECK, 'watch', '7'], env=self.env, capture_output=True, text=True, cwd=self.tmp.name)
        self.assertEqual(0, out.returncode, out.stderr)
        self.assertEqual(2, len(self.calls('gh run watch')))

    def await_shards(self, shards):
        return subprocess.run(['bash', '-c', 'set -euo pipefail; source <(sed "/^cmd=\\${1:-}/,\\$d" "$0"); '
                               f'await_shards 7 {shards} 2; wait; echo back', GH_CHECK],
                              env=self.env, capture_output=True, text=True, cwd=self.tmp.name)

    def test_each_shards_results_are_downloaded_once_uploaded_and_the_wait_ends_with_the_last_shard(self):
        self.given('jobs.1', 'plan in_progress - 0')
        self.given('jobs.2', 'plan completed success 0 0', '0 in_progress - 0 0', '1 in_progress - 1 1')
        self.given('jobs.3', 'plan completed success 0 0', '0 in_progress - 1 1', '1 completed success 1 1')
        self.given('jobs.4', 'plan completed success 0 0', '0 completed success 1 1', '1 completed success 1 1')
        out = self.await_shards(2)
        self.assertEqual(0, out.returncode, out.stderr)
        self.assertEqual('back\n', out.stdout)
        self.assertEqual(4, len(self.calls('gh api repos/Test/Repo/actions/runs/7/jobs')))
        # Every 2 s until a shard's Gradle has ended, then every second.
        self.assertEqual(['sleep 2', 'sleep 1', 'sleep 1'], self.calls('sleep'))
        self.assertEqual(sorted(f'-n checks-shard-{n}' for n in (0, 1)),
                         sorted(c.split(' -D ')[0].split('-R Test/Repo ')[1] for c in self.calls('gh run download 7')))

    def test_a_plan_that_failed_ends_the_wait_with_no_shard(self):
        self.given('jobs.1', 'plan completed failure 0')
        out = self.await_shards(3)
        self.assertEqual(0, out.returncode, out.stderr)
        self.assertEqual([], self.calls('gh run download'))

    def test_jobs_github_keeps_not_answering_for_fail_the_wait(self):
        self.given('jobs.1', '-')
        out = self.await_shards(1)
        self.assertEqual(1, out.returncode)
        self.assertIn('run 7: GitHub did not say its jobs 3 times in a row', out.stderr)

    def gh_check(self, *args):
        return subprocess.run([GH_CHECK, *args], env=self.env, capture_output=True, text=True, cwd=self.tmp.name)

    def no_calls(self):
        return not os.path.exists(os.path.join(self.state, 'calls'))

    def test_help_prints_the_usage_and_starts_nothing(self):
        for args in (['--help'], ['-h'], ['help'], ['full', '--help'], ['full', '-h'], ['full', '--shards', '2', '--help'],
                     ['quick', '--help'], ['fetch', '--help']):
            out = self.gh_check(*args)
            self.assertEqual(0, out.returncode, (args, out.stderr))
            self.assertIn('gh-check full [--shards N]', out.stdout, args)
        self.assertTrue(self.no_calls())

    def test_run_refuses_an_option_it_does_not_know_before_it_starts_anything(self):
        for args, why in ((['full', '--bogus', 'build'], 'unknown option --bogus'),
                          (['full', '--offline'], 'unknown option --offline'),
                          (['full', '--tests'], '--tests takes a value'),
                          (['quick', '--bogus', 'build'], 'unknown option --bogus'),
                          (['quick', '--shards', '2'], "--shards is not the quick check's"),
                          (['full', '--all'], 'unknown option --all'),
                          (['full', '--nightly'], 'unknown option --nightly'),
                          (['quick', '--main'], "--main is not the quick check's")):
            out = self.gh_check(*args)
            self.assertEqual(1, out.returncode, args)
            self.assertIn(why, out.stderr)
        self.assertTrue(self.no_calls())

    def test_fetch_refuses_a_run_still_going_before_it_downloads_anything(self):
        self.given('statuses', 'in_progress')
        out = subprocess.run([GH_CHECK, 'fetch', '7'], env=self.env, capture_output=True, text=True, cwd=self.tmp.name)
        self.assertEqual(1, out.returncode)
        self.assertIn('run 7 is in_progress, not completed: gh-check watch 7, then gh-check fetch 7', out.stderr)
        self.assertEqual([], self.calls('gh run download'))


TREE = os.path.abspath(os.path.join(HERE, '..', '..'))
sys.path.insert(0, HERE)
import checks  # noqa: E402


class AffectedTest(unittest.TestCase):
    def reach(self, *paths):
        return checks.affected(TREE, list(paths))

    def test_build_files_reach_everything(self):
        self.assertTrue(self.reach('buildSrc/src/main/java/fastrsc/gradle/TestInputs.java')[0])
        self.assertTrue(self.reach('gradle/test-reads.tsv')[0])

    def test_notes_reach_nothing(self):
        full, projects, tasks, _ = self.reach('CLAUDE.md', 'tools/checks/gh-check')
        self.assertFalse(full)
        self.assertEqual([], tasks)

    def test_main_source_reaches_its_users(self):
        _, projects, tasks, _ = self.reach('net/src/main/java/fastrsc/net/X.java')
        self.assertIn(':net', projects)
        self.assertIn(':server', projects)
        self.assertIn(':server:differentialTest', tasks)

    def test_a_test_reaches_its_project_alone(self):
        _, projects, _, _ = self.reach('content-api/src/test/java/fastrsc/X.java')
        self.assertEqual([':content-api'], projects)

    def test_declared_reads_reach_their_readers(self):
        _, projects, _, _ = self.reach('web/frontend/src/world/play/commands.golden.json')
        self.assertIn(':server', projects)
        self.assertIn(':content-api', projects)
        _, projects, _, _ = self.reach('docs/deviations.tsv')
        self.assertIn(':deviations', projects)
        self.assertNotIn(':server', projects)

    def test_a_note_no_test_reads_reaches_nothing(self):
        full, projects, _, _ = self.reach('docs/bot-lang-work.md')
        self.assertFalse(full)
        self.assertEqual([], projects)

    def test_the_map_renderer_reaches_the_website(self):
        _, projects, _, _ = self.reach('rsc-map-renderer/live-map/src/main/java/X.java')
        self.assertIn(':web', projects)

    def test_the_rust_server_is_reached_by_its_crates_and_the_java_that_writes_its_vectors(self):
        _, projects, tasks, _ = self.reach('rust/world/tests/golden.rs')
        self.assertEqual([':rust'], projects)
        self.assertEqual([':rust:cargoTestWorld', ':rust:cargoClippyWorld', ':rust:cargoFmtCheck'], tasks)
        # The Rust server's build file reaches all of it.
        self.assertIn(':rust:build', self.reach('rust/build.gradle.kts')[2])
        for java in ('prelogin/src/test/java/fastrsc/server/login/ServerVectorsTest.java',
                     'net/src/test/java/fastrsc/server/net/WireVectorsTest.java',
                     'harness/src/test/java/fastrsc/harness/replay/ControlTranscriptTest.java',
                     'world/src/test/java/fastrsc/world/golden/ImageDump.java'):
            _, projects, _, _ = self.reach(java)
            self.assertEqual([':' + java.split('/')[0], ':rust'], sorted(projects, key=lambda p: p == ':rust'))
        self.assertEqual([':rust'], self.reach('rust/java/tests/java/Vectors.java')[1])
        # The Java image the world crate is held to.
        self.assertIn(':rust', self.reach('world/src/main/java/fastrsc/world/WorldImage.java')[1])
        # Another Java test reaches no cargo test.
        self.assertNotIn(':rust', self.reach('net/src/test/java/fastrsc/server/net/X.java')[1])

    def test_a_crate_reaches_the_crates_that_build_on_it_or_include_it(self):
        _, projects, tasks, _ = self.reach('rust/realm-bake/src/lib.rs')
        self.assertEqual([':rust'], projects)
        self.assertEqual([':rust:cargoTestRealmBake', ':rust:cargoClippyRealmBake', ':rust:cargoFmtCheck'], tasks)
        # A plugin crate reaches the content crate that registers it and the daemon that runs it.
        tasks = self.reach('rust/content/crates/authentic-skills/src/lib.rs')[2]
        for crate in ('ContentAuthenticSkills', 'Content', 'Daemon'):
            self.assertIn(f':rust:cargoTest{crate}', tasks)
        self.assertNotIn(':rust:cargoTestServer', tasks)
        self.assertNotIn(':rust:wasmCheck', tasks)
        # The server's library reaches its users and the engine's WebAssembly build.
        tasks = self.reach('rust/server/src/lib.rs')[2]
        for crate in ('Server', 'Daemon', 'Web', 'ContentApi'):
            self.assertIn(f':rust:cargoTest{crate}', tasks)
        self.assertIn(':rust:wasmCheck', tasks)
        self.assertNotIn(':rust:cargoTestWorld', tasks)
        # A crate's test file reaches the crates whose tests include it (#[path]), not the crates that build on it.
        tasks = self.reach('rust/backbone/tests/common/mod.rs')[2]
        for crate in ('Backbone', 'Daemon', 'Web', 'Admin', 'Load', 'Importer'):
            self.assertIn(f':rust:cargoTest{crate}', tasks)
        self.assertNotIn(':rust:cargoTestContent', tasks)
        # The deployment's hosted process builds on the daemon: its own test task is reached, not the bot's build.
        _, projects, tasks, _ = self.reach('rust/daemon/src/main.rs')
        self.assertNotIn(':bot-lang-rs', projects)
        self.assertIn(':bot-lang-rs:deploymentHostedTest', tasks)
        self.assertNotIn(':bot-lang-rs:build', tasks)
        _, projects, tasks, _ = self.reach('bot-lang-rs/engine/deploy/src/lib.rs')
        self.assertEqual([':bot-lang-rs:deploymentHostedTest'], [t for t in tasks if t.startswith(':bot-lang-rs')])
        # The engine's library reaches the bot's build, which runs that task too.
        tasks = self.reach('bot-lang-rs/engine/src/serve/mod.rs')[2]
        self.assertIn(':bot-lang-rs:build', tasks)
        self.assertNotIn(':bot-lang-rs:deploymentHostedTest', tasks)

    def test_the_walker_reaches_its_binding_and_the_bots_tests(self):
        projects = self.reach('bot-lang-rs/walk/src/lib.rs')[1]
        for p in (':bot-lang-rs', ':nav-rust', ':integration-tests'):
            self.assertIn(p, projects)
        self.assertNotIn(':nav-rust', self.reach('bot-lang-rs/walk/tests/x.rs')[1])
        # The bot language's build names the whole of rust/: a crate of the server's does not reach it for that.
        self.assertNotIn(':bot-lang-rs', self.reach('rust/world/src/lib.rs')[1])

    def test_naming_the_toolchain_tasks_builds_on_nothing(self):
        projects = self.reach('launcher-rs/src/main.rs')[1]
        self.assertNotIn(':rust', projects)
        self.assertNotIn(':server', projects)

    def test_a_crate_the_launcher_shares_reaches_the_launcher(self):
        self.assertIn(':launcher-rs', self.reach('rust/net/src/lib.rs')[1])
        self.assertNotIn(':launcher-rs', self.reach('rust/net/tests/wire.rs')[1])
        self.assertIn(':launcher-rs', self.reach('rust/botlink/src/wire.rs')[1])
        self.assertNotIn(':launcher-rs', self.reach('rust/world/src/lib.rs')[1])

    def test_estimate(self):
        self.assertEqual(1, checks.estimate(TREE, [':server:test', '--tests', '*LoginTest'])[1])
        self.assertGreater(checks.estimate(TREE, ['build'])[1], checks.estimate(TREE, [':net:test'])[1])

    def test_a_task_of_one_jvm_counts_its_seconds_whole_and_no_build_runs_it(self):
        tests, others = checks.weights(os.path.join(TREE, 'tools/checks/test-times.tsv'))
        web = sum(s for t, s in others.items() if t.rpartition(':')[0] == ':web') / 4
        self.assertAlmostEqual(tests[':web:browserTest'] + web, checks.estimate(TREE, [':web:browserTest'])[0])
        self.assertAlmostEqual(tests[':web:test'] / 6 + web, checks.estimate(TREE, [':web:build'])[0])


class ItTierTest(unittest.TestCase):
    """The bot's integration tests a check runs (checks.py its), over this tree: the fast list, the change's own ITs,
    those naming a class it changes, and the sweeps its paths call for; and how the deal's estimate weighs them."""
    SCRIPT_CLASS = 'hbj/core/src/main/java/openrsc/bot/scripts/swarm/RuniteCycler.java'

    def pick(self, *paths):
        with contextlib.redirect_stderr(io.StringIO()):
            return checks.it_selection(TREE, list(paths))

    def test_the_fast_list_is_every_class_it_selects_and_each_is_an_it(self):
        its = checks.integration_tests(TREE)
        fast = checks.fast_list(TREE, its)
        with open(os.path.join(TREE, checks.IT_FAST_LIST), encoding='utf-8') as f:
            listed = f.read().split('@SelectClasses({', 1)[1].split('})', 1)[0].count('.class')
        self.assertEqual(listed, len(fast))
        self.assertEqual(len(fast), len(set(fast)))
        self.assertGreater(len(fast), 50)
        for c in fast:
            self.assertTrue(os.path.isfile(os.path.join(TREE, its[c])), c)
        self.assertIn('openrsc.bot.scripts.swarm.fleet.CasketFishingIT', fast)

    def test_the_sweeps_name_its_of_the_tree(self):
        its = checks.integration_tests(TREE)
        sweeps = checks.it_sweeps(TREE, its)
        self.assertTrue(sweeps)
        for prefix, names in sweeps:
            self.assertTrue(os.path.exists(os.path.join(TREE, prefix)), prefix)
            self.assertTrue(names)

    def test_every_it_runs_when_none_is_named(self):
        # The night's check and --all-its name no class: the task's own include runs every *IT of the tree.
        with open(os.path.join(TREE, 'hbj/integration-tests/build.gradle.kts'), encoding='utf-8') as f:
            build = f.read()
        self.assertIn('include("**/*IT.class")', build)
        self.assertGreater(len(checks.integration_tests(TREE)), 300)

    def test_a_change_to_no_bot_class_runs_the_fast_list(self):
        fast = checks.fast_list(TREE, checks.integration_tests(TREE))
        self.assertEqual((fast, {}), self.pick('docs/checks.md', 'hbj/core/src/main/resources/x.json'))

    def test_an_it_the_change_edits_runs(self):
        classes, why = self.pick('hbj/integration-tests/src/test/java/openrsc/it/RuniteCyclerIT.java')
        self.assertIn('openrsc.it.RuniteCyclerIT', classes)
        self.assertEqual('its own file', why['openrsc.it.RuniteCyclerIT'])
        # One of the fast list's runs once.
        classes, why = self.pick('hbj/integration-tests/src/test/java/openrsc/it/SleepIT.java')
        self.assertEqual(1, classes.count('openrsc.it.SleepIT'))
        self.assertNotIn('openrsc.it.SleepIT', why)

    def test_the_its_that_name_a_changed_script_run(self):
        classes, why = self.pick(self.SCRIPT_CLASS)
        self.assertIn('openrsc.it.RuniteCyclerIT', classes)
        self.assertEqual('names RuniteCycler', why['openrsc.it.RuniteCyclerIT'])
        self.assertNotIn('openrsc.it.TransportEntryIT', classes)

    def test_a_class_too_many_its_name_is_a_primitive(self):
        p = 'hbj/core/src/main/java/openrsc/bot/api/BotState.java'
        classes, why = self.pick(p)
        self.assertEqual(checks.fast_list(TREE, checks.integration_tests(TREE)), classes)
        self.assertIn('a primitive', why[p])

    def test_the_walker_and_the_verbs_run_their_sweeps(self):
        for p in ('rsc-map-renderer/nav/src/main/java/openrsc/nav/Pathfinder.java', 'bot-lang-rs/walk/src/lib.rs'):
            classes, why = self.pick(p)
            self.assertIn('openrsc.it.TransportEntryIT', classes, p)
            self.assertNotIn('openrsc.it.CombatCampSweepIT', classes, p)
            # The Coleslaw twin is the weekly check's.
            self.assertNotIn('openrsc.it.ColeslawTransportEntryIT', classes, p)
            self.assertIn('the weekly check runs it', why['openrsc.it.ColeslawTransportEntryIT'])
        classes, _ = self.pick('hbj/core/src/main/java/openrsc/bot/api/behavior/EngageOps.java')
        for c in ('TransportEntryIT', 'CombatCampSweepIT'):
            self.assertIn('openrsc.it.' + c, classes)
        for c in ('ColeslawTransportEntryIT', 'ColeslawCombatCampSweepIT'):
            self.assertNotIn('openrsc.it.' + c, classes)

    def test_a_weekly_it_runs_for_its_own_file(self):
        classes, why = self.pick('hbj/integration-tests/src/test/java/openrsc/it/ColeslawTransportEntryIT.java')
        self.assertIn('openrsc.it.ColeslawTransportEntryIT', classes)
        self.assertEqual('its own file', why['openrsc.it.ColeslawTransportEntryIT'])

    def test_the_weekly_table_names_tasks_and_its_of_the_tree(self):
        tasks, its = checks.weekly(TREE)
        self.assertIn(':bot-lang-rs:walkWorst', tasks)
        self.assertEqual(['bot-lang-rs/walk/'], tasks[':bot-lang-rs:walkWorst'])
        for t, prefixes in tasks.items():
            for g in prefixes:
                self.assertTrue(os.path.exists(os.path.join(TREE, g)), f'{t}: {g}')
        self.assertTrue(its <= set(checks.integration_tests(TREE)))
        # The fast list holds no weekly IT.
        self.assertFalse(its & set(checks.fast_list(TREE, checks.integration_tests(TREE))))

    def test_a_change_keeps_the_weekly_tasks_its_paths_reach(self):
        keep = lambda *p: subprocess.run([sys.executable, '-I', SCRIPT, 'weekly-keep', TREE], input='\n'.join(p) + '\n',
                                         capture_output=True, text=True, check=True).stdout.strip()
        self.assertEqual(':bot-lang-rs:straightWalk,:bot-lang-rs:walkWorst,:nav-rust:test,:web:frontend:worldTest',
                         keep('bot-lang-rs/walk/src/lib.rs'))
        self.assertEqual('', keep('server/src/main/java/fastrsc/server/X.java', 'docs/checks.md'))

    def test_the_estimate_leaves_out_the_weekly_tasks(self):
        args = ['--continue', ':bot-lang-rs:build']
        left, _ = checks.estimate(TREE, args)
        kept, _ = checks.estimate(TREE, args + ['-Pchecks.keep=:bot-lang-rs:walkWorst,:bot-lang-rs:cargoLongTest'])
        weekly, _ = checks.estimate(TREE, args + ['-Pchecks.weekly=true'])
        named, _ = checks.estimate(TREE, args + [':bot-lang-rs:walkWorst'])
        self.assertLess(left, kept)
        self.assertLess(kept, weekly)
        self.assertLess(left, named)

    def test_the_its_that_name_a_class_many_name_stop_at_their_budget(self):
        tree = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, tree)
        its_dir = os.path.join(tree, checks.IT_SOURCES, 'openrsc/it')
        os.makedirs(its_dir)
        os.makedirs(os.path.join(tree, 'tools/checks'))
        with open(os.path.join(its_dir, 'FastIntegrationTestList.java'), 'w') as f:
            f.write('package openrsc.it;\n@SelectClasses({FastIT.class})\nclass FastIntegrationTestList {}\n')
        names = [f'Wide{i}IT' for i in range(6)] + ['Fast']
        for n in names:
            with open(os.path.join(its_dir, (n if n.endswith('IT') else n + 'IT') + '.java'), 'w') as f:
                f.write('package openrsc.it;\nimport openrsc.bot.Shared;\nclass X { Shared s; }\n')
        os.makedirs(os.path.join(tree, 'hbj/core/src/main/java/openrsc/bot'))
        with open(os.path.join(tree, 'hbj/core/src/main/java/openrsc/bot/Shared.java'), 'w') as f:
            f.write('package openrsc.bot;\nclass Shared {}\n')
        with open(os.path.join(tree, 'tools/checks/test-times.tsv'), 'w') as f:
            for i in range(6):
                f.write(f'{checks.IT_TASK}\topenrsc.it.Wide{i}IT\t{checks.IT_NAMED_SECONDS / 4:.1f}\n')
        classes, why = checks.it_selection(tree, ['hbj/core/src/main/java/openrsc/bot/Shared.java'])
        picked = [c for c in classes if c.startswith('openrsc.it.Wide')]
        self.assertEqual([f'openrsc.it.Wide{i}IT' for i in range(4)], picked)
        self.assertIn('the weekly check runs it', why['openrsc.it.Wide5IT'])

    def test_affected_names_the_tier_after_the_task_when_the_its_are_reached(self):
        run = lambda p: subprocess.run([sys.executable, '-I', SCRIPT, 'affected', TREE], input=p + '\n',
                                       capture_output=True, text=True, check=True)
        out = run(self.SCRIPT_CLASS)
        args = out.stdout.split()
        self.assertIn(':integration-tests:build', args)
        at = args.index(checks.IT_TASK)
        self.assertEqual('--tests', args[at + 1])
        self.assertIn('openrsc.it.RuniteCyclerIT', args[at:])
        self.assertTrue(all(a == '--tests' for a in args[at + 1::2]))
        self.assertIn('# IT openrsc.it.RuniteCyclerIT: names RuniteCycler', out.stderr)
        # A change the ITs do not build on names none of them.
        self.assertNotIn(checks.IT_TASK, run('net/src/main/java/fastrsc/net/X.java').stdout)

    def test_the_quick_check_and_all_its_drop_the_tier(self):
        with open(GH_CHECK, encoding='utf-8') as f:
            text = f.read()
        body = text[text.index('without_its() {'):]
        body = body[:body.index('\n}\n') + 3]
        out = subprocess.run(['bash', '-c', 'IT_TASK=:integration-tests:integrationTest\n' + body +
                              'gradle=(--continue :core:build :integration-tests:integrationTest --tests a.AIT --tests '
                              'a.BIT -Pchecks.fresh=true)\nwithout_its\nprintf "%s\\n" "${gradle[@]}"'],
                             capture_output=True, text=True, check=True).stdout.split()
        self.assertEqual(['--continue', ':core:build', '-Pchecks.fresh=true'], out)

    def test_the_its_are_cpu_bound_and_their_estimate_is_their_run(self):
        with open(os.path.join(TREE, 'hbj/integration-tests/build.gradle.kts'), encoding='utf-8') as f:
            build = f.read()
        self.assertIn('extensions.extraProperties["checks.cpuBound"] = true', build)
        self.assertIn(f'itProp("parallelism", "{int(checks.IT_PARALLEL)}")', build)
        times = checks.class_times(os.path.join(TREE, 'tools/checks/test-times.tsv'))[checks.IT_TASK]
        a, b = 'openrsc.it.RuniteCyclerIT', 'openrsc.it.SleepIT'
        _, others = checks.weights(os.path.join(TREE, 'tools/checks/test-times.tsv'))
        own = sum(s for t, s in others.items() if t.rpartition(':')[0] == ':integration-tests') / 4
        work = checks.estimate(TREE, [checks.IT_TASK, '--tests', a, '--tests', b])[0]
        self.assertAlmostEqual(max((times[a][0] + times[b][0]) / checks.IT_PARALLEL, times[a][1], times[b][1]) + own,
                               work, places=3)
        # The whole task: its classes' seconds over the ten it runs at once, not over six.
        whole = checks.estimate(TREE, [checks.IT_TASK])[0] - own
        self.assertAlmostEqual(sum(s for s, _ in times.values()) / checks.IT_PARALLEL, whole, delta=1.0)
        # Left to another check, it weighs nothing.
        self.assertAlmostEqual(own, checks.estimate(TREE, [checks.IT_TASK, '--tests', a, '-x', checks.IT_TASK])[0],
                               places=3)

    def test_a_filter_selects_by_gradles_patterns(self):
        picks = checks.test_filter(['*LoginTest', 'a.b.FooIT', 'BarIT', 'a.c.BazIT.someMethod'])
        self.assertTrue(picks('x.y.LoginTest'))
        self.assertTrue(picks('a.b.FooIT'))
        self.assertFalse(picks('a.b.FooITs'))
        self.assertTrue(picks('q.BarIT'))
        self.assertTrue(picks('a.c.BazIT'))
        self.assertFalse(picks('a.c.Baz'))


class DriftTest(unittest.TestCase):
    """checks.py drift over this tree's rust-twins.tsv: a Java change to a tree the Rust port mirrors needs a change to
    one of its Rust trees, or a `Rust-port:` line."""

    def test_java_alone_is_flagged_with_its_files_and_rust_trees(self):
        found = checks.drift(TREE, ['backbone/src/main/java/fastrsc/backbone/admin/HostedBots.java'], 'API 12\n')
        self.assertEqual([('backbone', ['backbone/src/main/java/fastrsc/backbone/admin/HostedBots.java'])],
                         [(j, c) for j, c, _ in found])
        self.assertIn('rust/backbone', found[0][2])

    def test_a_change_to_one_of_its_rust_trees_mirrors_it(self):
        self.assertEqual([], checks.drift(TREE, ['rsc-map-renderer/nav/src/main/java/openrsc/nav/walkfile/WalkFile.java',
                                                 'rust/nav/src/walkfile/walk_file.rs'], ''))

    def test_another_rust_tree_does_not(self):
        found = checks.drift(TREE, ['rsc-map-renderer/nav/src/main/java/openrsc/nav/walkfile/WalkFile.java',
                                    'rust/web/src/lib.rs'], '')
        self.assertEqual(['rsc-map-renderer/nav'], [j for j, _, _ in found])

    def test_a_rust_port_line_says_rust_needs_nothing(self):
        paths = ['server/src/main/java/fastrsc/server/GameServer.java']
        self.assertEqual(1, len(checks.drift(TREE, paths, 'Lab reads\n')))
        self.assertEqual([], checks.drift(TREE, paths, 'Lab reads\n\nRust-port: the lab sandbox only\n'))
        self.assertEqual(1, len(checks.drift(TREE, paths, 'Rust-port:\n')), 'a line that says why')

    def test_resources_browser_tests_and_trees_not_ported_are_not_flagged(self):
        self.assertEqual([], checks.drift(TREE, [
            'server/src/main/resources/fastrsc/server/model/jagex-ground-item-respawns.tsv',
            'web/src/test/java/fastrsc/web/BotsAssignBrowserTest.java',
            'rsc-map-renderer/game-client/src/main/java/openrsc/bot/api/MutableGameState.java',
            'serverless/X.java',
        ], ''))


class TimesTest(unittest.TestCase):
    def test_the_map_renderers_and_the_bots_classes_get_their_seconds(self):
        # A report's project directory, its task and its class.
        reports = [
            ('server', ':server:test', 'fastrsc.server.LoginTest'),
            ('rsc-map-renderer/map-bake', ':map-bake:test', 'openrsc.mapbake.WorldBakeTest'),
            ('hbj/core', ':core:test', 'openrsc.bot.core.WalkTest'),
        ]
        with tempfile.TemporaryDirectory() as d:
            paths = os.path.join(d, 'paths')
            with open(paths, 'w') as listed:
                for project, _, cls in reports:
                    out = 'build' if project == 'server' else 'target'
                    p = os.path.join(d, 'shard-0', project, out, 'test-results', 'test', f'TEST-{cls}.xml')
                    os.makedirs(os.path.dirname(p))
                    with open(p, 'w') as f:
                        f.write(f'<testsuite name="{cls}" tests="1" failures="0" errors="0" skipped="0" time="12.5">'
                                '</testsuite>')
                    listed.write(f"{project}/src/test/java/{cls.replace('.', '/')}.java\n")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                checks.times(d, TREE, paths)
            rows = [line for line in out.getvalue().splitlines() if not line.startswith('#')]
            self.assertEqual(sorted(f'{task}\t{cls}\t12.5' for _, task, cls in reports), rows)


    def test_what_the_run_did_not_measure_keeps_its_old_weight(self):
        with tempfile.TemporaryDirectory() as d:
            shard = os.path.join(d, 'shard-0')
            os.makedirs(shard)
            with open(os.path.join(shard, 'tasks.tsv'), 'w') as f:
                f.write('jvm\t0\t0\tstart\n'
                        ':rust:cargoTest\t1000\t901000\tran\n'
                        ':bot-lang-rs:hostedEngine\t1000\t1000\tcache\n'
                        ':web:frontend:lint\t1000\t1400\tran\n'
                        ':server:compileJava\t1000\t61000\tfailed\n')
            paths = os.path.join(d, 'paths')
            open(paths, 'w').close()
            old = os.path.join(d, 'old.tsv')
            with open(old, 'w') as f:
                f.write('# header\n:rust:cargoTest\t+\t85.6\n:bot-lang-rs:hostedEngine\t+\t899.0\n'
                        ':web:browserTest\tfastrsc.web.ABrowserTest\t40.0\n:web:frontend:lint\t+\t51.5\n')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                checks.times(d, TREE, paths, old)
            rows = [line for line in out.getvalue().splitlines() if not line.startswith('#')]
            # Measured: the run's own seconds, a short one and a failed one too; came from the cache, or had no
            # report: the old line.
            self.assertEqual([':bot-lang-rs:hostedEngine\t+\t899.0', ':rust:cargoTest\t+\t900.0',
                              ':server:compileJava\t+\t60.0', ':web:browserTest\tfastrsc.web.ABrowserTest\t40.0',
                              ':web:frontend:lint\t+\t0.4'], rows)

    def test_a_class_a_lost_shard_held_keeps_its_old_weight_while_it_is_in_the_tree(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, 'shard-0', 'server', 'build', 'test-results', 'test', 'TEST-fastrsc.server.LoginTest.xml')
            os.makedirs(os.path.dirname(p))
            with open(p, 'w') as f:
                f.write('<testsuite name="fastrsc.server.LoginTest" tests="1" failures="0" errors="0" skipped="0" time="12.5">'
                        '</testsuite>')
            paths = os.path.join(d, 'paths')
            with open(paths, 'w') as f:
                f.write('server/src/test/java/fastrsc/server/LoginTest.java\nserver/src/test/java/fastrsc/server/BankTest.java\n')
            old = os.path.join(d, 'old.tsv')
            with open(old, 'w') as f:
                f.write(':server:test\tfastrsc.server.LoginTest\t3.0\n:server:test\tfastrsc.server.BankTest\t70.0\n'
                        ':server:test\tfastrsc.server.GoneTest\t50.0\n')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                checks.times(d, TREE, paths, old)
            rows = [line for line in out.getvalue().splitlines() if not line.startswith('#')]
            self.assertEqual([':server:test\tfastrsc.server.BankTest\t70.0', ':server:test\tfastrsc.server.LoginTest\t12.5'], rows)


class FailedTest(unittest.TestCase):
    def test_failed_classes_and_tasks(self):
        with tempfile.TemporaryDirectory() as d:
            shard = os.path.join(d, 'shard-0')
            res = os.path.join(shard, 'server', 'build', 'test-results', 'test')
            os.makedirs(res)
            with open(os.path.join(shard, 'projects.tsv'), 'w') as f:
                f.write('server\t:server\nweb/frontend\t:web:frontend\n')
            with open(os.path.join(res, 'TEST-a.BTest$Inner.xml'), 'w') as f:
                f.write('<testsuite name="a.BTest$Inner" tests="2" failures="1" errors="0" skipped="0">'
                        '<testcase classname="a.BTest$Inner" name="x"><failure message="no"/></testcase></testsuite>')
            with open(os.path.join(res, 'TEST-a.COk.xml'), 'w') as f:
                f.write('<testsuite name="a.COk" tests="1" failures="0" errors="0" skipped="0"></testsuite>')
            with open(os.path.join(shard, 'gradle.log'), 'w') as f:
                f.write("Execution failed for task ':web:frontend:lint'.\\nExecution failed for task ':server:test'.\\n")
            self.assertEqual([':server:test', '--tests', 'a.BTest', ':web:frontend:lint'], checks.failed(d))

    def test_a_failed_node_test_runs_its_whole_task_again(self):
        with tempfile.TemporaryDirectory() as d:
            shard = os.path.join(d, 'shard-0')
            res = os.path.join(shard, 'web', 'frontend', 'target', 'test-results', 'worldTest')
            os.makedirs(res)
            with open(os.path.join(shard, 'projects.tsv'), 'w') as f:
                f.write('web/frontend\t:web:frontend\n')
            with open(os.path.join(res, 'TEST-node.xml'), 'w') as f:
                f.write('<testsuite name="node" tests="2" failures="1" errors="0" skipped="0">'
                        '<testcase classname="node" name="x"><failure message="no"/></testcase></testsuite>')
            with open(os.path.join(shard, 'gradle.log'), 'w') as f:
                f.write("Execution failed for task ':web:frontend:worldTest'.\\n")
            self.assertEqual([':web:frontend:worldTest'], checks.failed(d))


class ArgsTest(unittest.TestCase):
    def test_the_deployments_paths_go_apart_from_the_fetched_ones(self):
        with tempfile.TemporaryDirectory() as d:
            p = lambda n: os.path.join(d, n)
            with open(p('args.json'), 'w') as f:
                f.write('{"gradle": [":web:mapBake", "-Px=1"], "fetch": ["a/b.jar"], "deploy": ["web/build/map-bakes"]}')
            checks.args(p('args.json'), p('gradle'), p('fetch'), p('deploy'))
            read = lambda n: open(p(n), encoding='utf-8').read()
            self.assertEqual(':web:mapBake\0-Px=1\0', read('gradle'))
            self.assertEqual('a/b.jar\0', read('fetch'))
            self.assertEqual('web/build/map-bakes\0', read('deploy'))
            with open(p('args.json'), 'w') as f:
                f.write('{"gradle": [], "deploy": ["../out"]}')
            with self.assertRaises(SystemExit):
                checks.args(p('args.json'), p('gradle'), p('fetch'), p('deploy'))

    def test_a_run_with_none_has_an_empty_list(self):
        with tempfile.TemporaryDirectory() as d:
            p = lambda n: os.path.join(d, n)
            with open(p('args.json'), 'w') as f:
                f.write('{"gradle": ["build"], "fetch": []}')
            checks.args(p('args.json'), p('gradle'), p('fetch'), p('deploy'))
            self.assertEqual('', open(p('deploy'), encoding='utf-8').read())


class BuiltTest(unittest.TestCase):
    def test_a_task_counts_once_a_shard_built_it_and_none_failed_it(self):
        with tempfile.TemporaryDirectory() as d:
            for n, rows in (('0', [':a:x\t1\t2\tran', ':a:y\t1\t2\tfailed', ':a:w\t1\t2\tskipped']),
                            ('1', [':a:z\t1\t2\tcache', ':a:y\t1\t2\tran', ':a:v\t1\t2\tup-to-date'])):
                os.makedirs(os.path.join(d, 'shard-' + n))
                with open(os.path.join(d, 'shard-' + n, 'tasks.tsv'), 'w') as f:
                    f.write('jvm\t0\t1\tstart\n' + ''.join(r + '\n' for r in rows))
            self.assertEqual([], checks.built(d, [':a:x', ':a:z', ':a:v']))
            self.assertEqual([':a:y: failed', ':a:w: not run', ':a:u: not run'], checks.built(d, [':a:y', ':a:w', ':a:u']))


class CargoKeepTest(unittest.TestCase):
    def test_only_the_registry_packages_builds_stay(self):
        h, g = '0123456789abcdef', 'fedcba9876543210'
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, 'Cargo.lock'), 'w') as f:
                f.write('version = 4\n\n[[package]]\nname = "fastrsc-bot-lang"\nversion = "0.0.0"\n\n'
                        '[[package]]\nname = "proc-macro2"\nversion = "1.0.0"\n'
                        'source = "registry+https://github.com/rust-lang/crates.io-index"\n\n'
                        '[[package]]\nname = "memory"\nversion = "0.1.0"\n'
                        'source = "registry+https://github.com/rust-lang/crates.io-index"\n')
            target = os.path.join(d, 'target')
            files = {
                'debug/.fingerprint/proc-macro2-' + h + '/lib-proc_macro2': True,
                'debug/.fingerprint/fastrsc-bot-lang-' + h + '/lib-bot_lang': False,
                'debug/build/proc-macro2-' + h + '/output': True,
                'debug/build/fastrsc-bot-lang-' + g + '/out/library.js': False,
                'debug/deps/libproc_macro2-' + h + '.rlib': True,
                'debug/deps/libproc_macro2-' + h + '.rmeta': True,
                'debug/deps/proc_macro2-' + h + '.d': True,
                'debug/deps/libbot_lang-' + h + '.rlib': False,
                'debug/deps/bot_lang-' + h + '.d': False,
                # A test binary named as a package is: no library beside it.
                'debug/deps/memory-' + g: False,
                'debug/deps/memory-' + g + '.d': False,
                'debug/incremental/bot_lang-' + h + '/x': False,
                'debug/examples/table': False,
                'debug/fastrsc-hosted': False,
                'wasm32-unknown-unknown/wasm/.fingerprint/proc-macro2-' + g + '/x': True,
                'wasm32-unknown-unknown/wasm/deps/libproc_macro2-' + g + '.rlib': True,
                'wasm32-unknown-unknown/wasm/bot_lang_compile.wasm': False,
                'wasm32-unknown-unknown/CACHEDIR.TAG': False,
                'CACHEDIR.TAG': False,
                'tmp/x': False,
            }
            for rel in files:
                p = os.path.join(target, rel)
                os.makedirs(os.path.dirname(p), exist_ok=True)
                open(p, 'w').close()
            with contextlib.redirect_stdout(io.StringIO()):
                checks.cargo_keep(target, d)
            left = {os.path.relpath(os.path.join(r, f), target) for r, _, fs in os.walk(target) for f in fs}
            self.assertEqual({rel for rel, kept in files.items() if kept}, left)


class ReportTest(unittest.TestCase):
    """Every project's results count: build/ and target/ (the map renderer's and the bot's), node's one JUnit file of
    many suites, and cargo's kept test output."""

    def test_every_kind_of_result_is_counted(self):
        with tempfile.TemporaryDirectory() as d:
            shard = os.path.join(d, 'shard-0')
            files = {
                'server/build/test-results/test/TEST-a.ATest.xml':
                    '<testsuite name="a.ATest" tests="3" failures="0" errors="0" skipped="1"></testsuite>',
                'hbj/core/target/test-results/test/TEST-b.BTest.xml':
                    '<testsuite name="b.BTest" tests="2" failures="1" errors="0" skipped="0">'
                    '<testcase classname="b.BTest" name="y"><failure message="no"/></testcase></testsuite>',
                'web/frontend/target/test-results/test/TEST-node.xml':
                    '<?xml version="1.0"?><testsuites><testcase name="a"/><testsuite name="s"><testcase name="b">'
                    '<skipped/></testcase><testcase name="c"><failure message="x"/></testcase></testsuite></testsuites>',
                'bot-lang-rs/build/cargo-test/cargoTest.log':
                    'test result: ok. 5 passed; 0 failed; 2 ignored; 0 measured\n'
                    'test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured\n',
                'projects.tsv': 'server\t:server\nhbj/core\t:core\nweb/frontend\t:web:frontend\nbot-lang-rs\t:bot-lang-rs\n',
                'gradle.rc': '0\n',
            }
            for rel, text in files.items():
                os.makedirs(os.path.dirname(os.path.join(shard, rel)), exist_ok=True)
                with open(os.path.join(shard, rel), 'w') as f:
                    f.write(text)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(1, checks.report(d))
            text = out.getvalue()
            self.assertRegex(text, r':server:test +3 +0 +0 +1')
            self.assertRegex(text, r':core:test +2 +1 +0 +0')
            self.assertRegex(text, r':web:frontend:test +3 +1 +0 +1')
            self.assertRegex(text, r':bot-lang-rs:cargoTest +9 +1 +0 +2')
            self.assertIn('total: tests 17, failures 3', text)


class DeltaTest(unittest.TestCase):
    """A change laid over its base's tree (checks.py delta, apply) makes the changed tree, file for file."""

    def test_the_change_over_the_base_is_the_tree(self):
        with tempfile.TemporaryDirectory() as d:
            repo = os.path.join(d, 'r')
            os.makedirs(os.path.join(repo, 'a', 'b'))
            os.makedirs(os.path.join(repo, 'gone'))
            os.makedirs(os.path.join(repo, 'skip'))
            for rel, text in (('a/b/f', '1'), ('x', '2'), ('gone/y', '3'), ('skip/z', '4')):
                with open(os.path.join(repo, rel), 'w') as f:
                    f.write(text)
            os.symlink('x', os.path.join(repo, 'lnk'))
            git = lambda *a: subprocess.run(['git', '-C', repo, *a], check=True, capture_output=True, text=True).stdout.strip()
            git('init', '-q')
            git('add', '-A')
            git('-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', 'base')
            base = git('rev-parse', 'HEAD')
            shutil.rmtree(os.path.join(repo, 'a', 'b'))
            shutil.rmtree(os.path.join(repo, 'gone'))
            os.unlink(os.path.join(repo, 'lnk'))
            for rel, text in (('a/b', 'now a file'), ('lnk', 'now a file'), ('x', 'changed'), ('skip/z', 'changed')):
                with open(os.path.join(repo, rel), 'w') as f:
                    f.write(text)
            os.chmod(os.path.join(repo, 'x'), 0o755)
            git('add', '-A')
            tree = git('write-tree')
            out = os.path.join(d, 'delta.tar')
            with contextlib.redirect_stdout(io.StringIO()):
                checks.delta(repo, base, tree, out, ['skip'])
            got, want, unpacked = (os.path.join(d, n) for n in ('got', 'want', 'unpacked'))
            for n, ref in ((got, base), (want, tree)):
                os.makedirs(n)
                subprocess.run(f'git -C {repo} archive {ref} | tar -xf - -C {n}', shell=True, check=True)
            os.makedirs(unpacked)
            subprocess.run(['tar', '-xf', out, '-C', unpacked], check=True)
            with contextlib.redirect_stdout(io.StringIO()):
                checks.apply(unpacked, got)
            # The skipped folder keeps the base's file: a run without it drops the folder (checks.yml).
            with open(os.path.join(got, 'skip', 'z')) as f:
                self.assertEqual('4', f.read())
            shutil.rmtree(os.path.join(got, 'skip'))
            shutil.rmtree(os.path.join(want, 'skip'))
            self.assertEqual(0, subprocess.run(['diff', '-r', '--no-dereference', got, want]).returncode)
            self.assertTrue(os.access(os.path.join(got, 'x'), os.X_OK))


class DealtApartTest(unittest.TestCase):
    def shards(self, d, *deals):
        out = []
        for n, deal in enumerate(deals):
            shard = os.path.join(d, f'shard-{n}')
            os.makedirs(shard)
            with open(os.path.join(shard, 'deal.tsv'), 'w') as f:
                f.write(''.join(f'{s}\t{unit}\t1.0\t0.5\n' for s, unit in deal))
            out.append(shard)
        return out

    def test_shards_that_dealt_alike_pass(self):
        with tempfile.TemporaryDirectory() as d:
            deal = [(0, ':a:test x/ATest'), (1, ':a:test x/BTest')]
            self.assertEqual([], checks.dealt_apart(self.shards(d, deal, deal)))

    def test_shards_that_dealt_apart_name_what_ran_nowhere_and_twice(self):
        with tempfile.TemporaryDirectory() as d:
            lines = checks.dealt_apart(self.shards(
                d, [(0, ':a:test x/ATest'), (1, ':a:test x/BTest'), (1, ':b -')],
                [(1, ':a:test x/ATest'), (0, ':a:test x/BTest'), (1, ':b -')]))
            self.assertEqual(['the shards dealt the work 2 ways: each ran what its own deal gave it',
                              ':a:test x/ATest: run by shards 0, 1', ':a:test x/BTest: run by no shard'], lines)


class SameAsCheckoutTest(unittest.TestCase):
    def test_a_lost_change_is_refused(self):
        with tempfile.TemporaryDirectory() as d, tempfile.TemporaryDirectory() as scratch:
            run = lambda *a: subprocess.run(['git', '-C', d, *a], check=True, capture_output=True, text=True).stdout
            run('init', '-q')
            with open(os.path.join(d, 'a'), 'w') as f:
                f.write('one\n')
            run('add', 'a')
            run('-c', 'user.name=t', '-c', 'user.email=t@t', 'commit', '-qm', 'a')
            with open(os.path.join(d, 'a'), 'w') as f:
                f.write('two\n')
            with open(os.path.join(d, 'new'), 'w') as f:
                f.write('new\n')
            check = lambda tree: subprocess.run(
                ['bash', '-c', 'TOOL=t; WF=x; . "$1"; same_as_checkout "$2" "$3"', '-', LIB, d, tree],
                capture_output=True, text=True, cwd=d)
            stale = check(run('rev-parse', 'HEAD^{tree}').strip())
            self.assertNotEqual(0, stale.returncode)
            self.assertIn('differs from the checkout: a, new', stale.stderr)
            env = dict(os.environ, GIT_INDEX_FILE=os.path.join(scratch, 'idx'))
            subprocess.run(['git', '-C', d, 'add', '-A'], check=True, env=env)
            tree = subprocess.run(['git', '-C', d, 'write-tree'], check=True, env=env, capture_output=True,
                                  text=True).stdout.strip()
            self.assertEqual(0, check(tree).returncode, check(tree).stderr)


if __name__ == '__main__':
    unittest.main()

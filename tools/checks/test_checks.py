#!/usr/bin/env python3
"""checks.py place over a throwaway fetched run: a shard that skipped the task never overwrites the built file. The wait
for a run (tools/gh/lib.sh's await_run) and `gh-check fetch` against a stub gh: a watch that ends early, or a look GitHub
does not answer, never ends the wait while the run is still going, and a run not completed is never fetched.

    python3 -I tools/checks/test_checks.py
"""

import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, 'checks.py')
GH_CHECK = os.path.join(HERE, 'gh-check')
LIB = os.path.join(HERE, '..', 'gh', 'lib.sh')

# The stub gh: `run watch` exits with the next of watch.codes (0 once they are used up), `run view --json status` says
# the next of statuses (the last once they are used up; `-` for no answer), `--json conclusion` success. Logs each call.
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

    def test_fetch_refuses_a_run_still_going_before_it_downloads_anything(self):
        self.given('statuses', 'in_progress')
        out = subprocess.run([GH_CHECK, 'fetch', '7'], env=self.env, capture_output=True, text=True, cwd=self.tmp.name)
        self.assertEqual(1, out.returncode)
        self.assertIn('run 7 is in_progress, not completed: gh-check watch 7, then gh-check fetch 7', out.stderr)
        self.assertEqual([], self.calls('gh run download'))


if __name__ == '__main__':
    unittest.main()

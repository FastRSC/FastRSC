#!/usr/bin/env python3
"""checks.py place over a throwaway fetched run: a shard that skipped the task never overwrites the built file.

    python3 -I tools/checks/test_checks.py
"""

import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, 'checks.py')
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


if __name__ == '__main__':
    unittest.main()

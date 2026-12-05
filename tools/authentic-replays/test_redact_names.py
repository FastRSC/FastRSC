#!/usr/bin/env python3
"""redact-names.py over a throwaway archive: handles numbered, players dropped, email addresses numbered.

    python3 -I tools/authentic-replays/test_redact_names.py
"""

import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, 'redact-names.py')


def recording(root, *parts):
    d = os.path.join(root, *parts)
    os.makedirs(d)
    open(os.path.join(d, 'keys.bin'), 'wb').close()


class RedactNamesTest(unittest.TestCase):

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = self.tmp.name
        top = os.path.join(root, 'rscplus-replays')
        # Qzhandle: three recordings, one player folder and two address folders, one with a digit after the domain.
        recording(top, 'Qzhandle', 'Wyplayer', '06-13-2018 20.09.59')
        recording(top, 'Qzhandle', 'misc', 'qz.one@example.com', '06-14-2018 10.00.00')
        recording(top, 'Qzhandle', 'misc', 'qz.one@example.com', '06-15-2018 10.00.00')
        recording(top, 'Qzhandle', 'misc', 'Qz_Two@example.net1', '06-16-2018 10.00.00')
        # Vxother: one recording.
        recording(os.path.join(root, 'rscplus-supplemental-replays'), 'Vxother', '07-01-2018 10.00.00')

    def tearDown(self):
        self.tmp.cleanup()

    def redact(self, text):
        return subprocess.run([sys.executable, '-I', SCRIPT, self.tmp.name], input=text, capture_output=True,
                              text=True, check=True).stdout

    def test_handles_are_numbered_by_their_recordings(self):
        self.assertEqual(self.redact('Qzhandle and vxother\n'), 'contributor 1 and contributor 2\n')

    def test_players_are_dropped(self):
        self.assertEqual(self.redact('Wy player, Wyplayer\n'), 'Wy player, <player>\n')

    def test_archive_addresses_are_numbered_by_their_recordings(self):
        out = self.redact('a/misc/qz.one@example.com/06-14 b/QZ_TWO@EXAMPLE.NET1/x QZ.ONE@example.com\n')
        self.assertEqual(out, 'a/misc/email 1/06-14 b/email 2/x email 1\n')

    def test_other_addresses_take_the_next_numbers_as_they_appear(self):
        out = self.redact('first other@example.org\n'
                          'then qz.one@example.com, again other@example.org, a.n@mail.example.org\n')
        self.assertEqual(out, 'first email 3\nthen email 1, again email 3, email 4\n')

    def test_an_address_part_that_is_a_handle_goes_with_the_address(self):
        self.assertEqual(self.redact('qzhandle@example.com qzhandle\n'), 'email 3 contributor 1\n')

    def test_chat_colours_and_near_misses_are_kept(self):
        line = '@whi@R.Spear icon@2x a@b no@tld at@@twice.com\n'
        self.assertEqual(self.redact(line), line)


if __name__ == '__main__':
    unittest.main()

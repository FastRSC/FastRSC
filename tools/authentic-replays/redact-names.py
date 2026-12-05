#!/usr/bin/env python3
"""redact-names.py ROOT: stdin to stdout, line by line, with the rscplus archives' names under ROOT replaced.

A contributor's handle (an archive's top-level directory) becomes `contributor <n>`, numbered as Inventory numbers them
(docs/authentic-replays.md §2.1: one number for a folder of one name, ignoring case, in both archives) but by their
recordings' count rather than their hours, most first: this log's numbers, not the docs'. A player's name (a directory
that holds an account's dated recordings) becomes `<player>`. An email address, as some players' folders are named
(`name@host.example`, some with a digit after it), becomes `email <n>`: the archives' addresses numbered as the
handles are, by their recordings' count, any other address the log holds the next number when it first appears. For a
log that goes public: the replay workflow's.
"""
import os
import re
import sys

ARCHIVES = ('rscplus-replays', 'rscplus-supplemental-replays')
# As tools/publish/check.py reads the players' names from the archives.
DATED = re.compile(r'^\d\d-\d\d-\d{4} ')
ACCOUNT = re.compile(r'^[A-Za-z0-9 ]{3,12}$')
NOT_PLAYERS = {'biohazard', 'clock tower', 'fight arena', 'plague city', 'rsc 2018', 'downloaded', 'carol'}
# Not after `@`: RSC's chat colours (`@whi@R.Spear`) are not addresses. The archives' folders put a digit after some.
EMAIL = re.compile(r'(?<![\w.+@-])[A-Za-z0-9._%+-]+@[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9-]+)*'
                   r'\.[A-Za-z]{2,}[0-9]*(?![A-Za-z0-9])')


def names(root):
    counts, players, emails = {}, set(), {}
    for archive in ARCHIVES:
        top = os.path.join(root, archive)
        if not os.path.isdir(top):
            continue
        for handle in os.listdir(top):
            d = os.path.join(top, handle)
            if handle.startswith('.') or not os.path.isdir(d):
                continue
            n = 0
            for dirpath, dirnames, filenames in os.walk(d):
                n += 'keys.bin' in filenames
                for part in os.path.relpath(dirpath, top).split(os.sep):
                    if EMAIL.fullmatch(part):
                        emails[part.lower()] = emails.get(part.lower(), 0) + ('keys.bin' in filenames)
                name = os.path.basename(dirpath)
                if (any(DATED.match(x) for x in dirnames) and ACCOUNT.match(name) and not name.isdigit()
                        and name.lower() not in NOT_PLAYERS):
                    players.add(name)
            counts[handle.lower()] = counts.get(handle.lower(), 0) + n
    numbered = {h: i for i, h in enumerate(sorted(counts, key=lambda h: (-counts[h], h)), 1)}
    addresses = {e: i for i, e in enumerate(sorted(emails, key=lambda e: (-emails[e], e)), 1)}
    return numbered, {p for p in players if p.lower() not in numbered}, addresses


def pattern(words):
    alts = sorted((re.escape(w).replace(r'\ ', '[ _-]') for w in words), key=len, reverse=True)
    return re.compile(r'(?<![A-Za-z0-9])(?:' + '|'.join(alts) + r')(?![A-Za-z0-9])', re.I) if alts else None


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    numbered, players, addresses = names(sys.argv[1])
    handle_re, player_re = pattern(numbered), pattern(players)
    number = {re.sub(r'[ _-]', ' ', h): n for h, n in numbered.items()}

    def email(m):
        return f'email {addresses.setdefault(m.group(0).lower(), len(addresses) + 1)}'

    for line in sys.stdin:
        # Before the handles: an address's name part may be one.
        line = EMAIL.sub(email, line)
        if handle_re:
            line = handle_re.sub(lambda m: f'contributor {number.get(re.sub(r"[ _-]", " ", m.group(0).lower()), "?")}', line)
        if player_re:
            line = player_re.sub('<player>', line)
        sys.stdout.write(line)
        sys.stdout.flush()


if __name__ == '__main__':
    main()

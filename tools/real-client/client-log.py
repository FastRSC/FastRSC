"""What an rscplus client logged (docs/real-client.md): the exceptions the Jagex client caught, grouped by the method
that caught them, before and after the first login; the game's own error reports; and its logins, logouts and
disconnections.

    python3 -I client-log.py <stdout.log>...

rscplus's exception handler (config exception_handler=true) prints every exception at the catch sites it patches,
"EXCEPTION" then "Caller: <class.method(descriptor)>". The client's packet handler is client.b(IBI)V: an exception there
is a packet the client could not read, which makes it report the packet and log out. A packet longer than the client's
5,000-byte buffer fails earlier, in the socket read, and the game reports it ("Error: ... buffer length == 5000") and
stops: error_game_crash.
"""
import re
import sys
from collections import Counter

PACKET_HANDLER = 'client.b(IBI)V'


def main():
    for path in sys.argv[1:]:
        before, after = Counter(), Counter()
        messages = Counter()
        events = []
        logged_in = False
        lines = open(path, encoding='utf-8', errors='replace').read().splitlines()
        for i, line in enumerate(lines):
            if 'login response:' in line:
                logged_in = True
                events.append(line.strip())
            elif re.search(r'Replay recording (started|stopped)|Error game reported|disconnect|Lost connection|logged out', line,
                           re.IGNORECASE):
                events.append(line.strip())
            crash = re.search(r'^\[\s*GAME\]\[([0-9:]+)\] Error: .*?(java\.\S+Exception): (.*)$', line)
            if crash:
                events.append(f'[{crash.group(1)}] client error: {crash.group(2)}: {crash.group(3)}')
            if line.endswith('] EXCEPTION'):
                caller = next((l[len('Caller: '):] for l in lines[i + 1:i + 4] if l.startswith('Caller: ')), '?')
                message = next((l[len('Message: '):] for l in lines[i + 1:i + 3] if l.startswith('Message: ')), '')
                (after if logged_in else before)[caller] += 1
                if message:
                    messages[(caller, message[:120])] += 1
        print(f'# {path}')
        print(f'exceptions before the first login: {dict(before)}')
        print(f'exceptions after it: {dict(after)}')
        for (caller, message), n in messages.most_common():
            print(f'  {n} x {caller}: {message}')
        print(f'in the packet handler ({PACKET_HANDLER}): {before[PACKET_HANDLER] + after[PACKET_HANDLER]}')
        for e in events:
            print(f'  {e}')
        print()


main()

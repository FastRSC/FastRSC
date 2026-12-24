#!/usr/bin/env python3
"""Writes the save scripts SaveVectors.java runs: `save_scripts.py <dir>` writes every saves-*.script there.

Each is a world of up to eight players and steps on it: saves asked for (a trade's or a bank's durable one, the
autosave interval's, a logout's), saves put together, items handed over with their links, the store's answer to a
player's next save (refused, out of reach), ticks passing, the pass between ticks, and the stop's saves."""
import random
import sys

NAMES = ["alice", "bob", "carol", "dave", "erin", "frank", "grace", "heidi"]


def head(n):
    return ["world default.conf"] + [f"player {k} {NAMES[k]}" for k in range(n)]


def plain():
    s = head(3)
    s += ["save 0", "run", "periodic 1", "run", "save 2", "periodic 2", "run", "periodic 0", "save 0", "run"]
    s += ["save 0", "save 0", "run", "run", "move 1 300", "periodic 1", "periodic 0", "save 2", "run", "run"]
    return s


def joints():
    s = head(5)
    # Both ask; one asks; neither asks; a chain of three; one of a pair saved before the other is put with it.
    s += ["together 0 1", "save 0", "save 1", "run", "run"]
    s += ["together 0 1", "save 0", "run", "run", "run"]
    s += ["together 2 3", "run", "periodic 2", "run", "run"]
    s += ["together 0 1", "together 1 2", "save 2", "run", "run", "run"]
    s += ["save 3", "together 3 4", "run", "run"]
    # Two joints merged by a third; the same pair put together twice.
    s += ["together 0 1", "together 2 3", "together 1 2", "together 0 3", "together 0 1", "save 0", "run", "run"]
    # A joint beside a save alone, and two joints in a pass.
    s += ["together 0 1", "together 2 3", "save 0", "save 1", "save 2", "save 3", "save 4", "run", "run"]
    return s


def links():
    s = head(5)
    s += ["pass 0 1 10 5", "run", "run"]
    # A link's save writes the row and leaves the player's cache as it is.
    s += ["move 2 310", "pass 2 3 10 7", "run", "run"]
    # Duplicate links, the same hand-over told twice, and a link back.
    s += ["pass 0 1 10 1", "pass 0 1 10 1", "link 0 1", "link 1 0", "pass 1 0 11 2", "run", "run"]
    # A chain; a link onto a joint a trade made; a link beside a save asked for.
    s += ["pass 0 1 10 1", "pass 1 2 10 1", "pass 2 3 10 1", "run", "run"]
    s += ["together 0 1", "save 0", "save 1", "pass 1 2 20 3", "run", "run"]
    s += ["save 4", "pass 3 4 10 1", "run", "run", "run"]
    # A row with no link rides the taker's next save, whenever that is.
    s += ["hand 0 1 10 9", "run", "periodic 1", "run", "hand 0 1 10 9", "save 1", "run"]
    # A link while the taker's save is being asked again.
    s += ["periodic 4", "pass 0 4 10 2", "run", "run"]
    return s


def refused():
    s = head(4)
    # A save alone refused, asked again after ten seconds.
    s += ["save 0", "fail 0 refused", "run", "run", "ticks 20", "run", "run"]
    # One of a pair refused: its rows ride again, the pair together again.
    s += ["pass 0 1 10 5", "fail 1 refused", "run", "run", "ticks 20", "run", "run"]
    # The giver's refused and the taker's written: the crash between the halves the store would not make.
    s += ["pass 0 1 10 5", "fail 0 refused", "run", "run", "pass 0 1 11 1", "ticks 20", "run", "run", "run"]
    # Both refused, then one again.
    s += ["together 2 3", "save 2", "save 3", "hand 2 3 12 4", "fail 2 refused", "fail 3 refused", "run", "ticks 20"]
    s += ["fail 3 refused", "run", "run", "ticks 20", "run", "run"]
    # A refused save's player asked to save meanwhile, and linked meanwhile.
    s += ["save 0", "fail 0 refused", "run", "save 0", "pass 0 1 10 1", "run", "ticks 20", "run", "run", "run"]
    return s


def outages():
    s = head(4)
    s += ["save 0", "fail 0 unreachable", "run", "run", "ticks 10", "run", "run"]
    s += ["pass 0 1 10 5", "fail 0 unreachable", "fail 1 unreachable", "run", "run", "ticks 10", "run", "run"]
    # A long outage, reminded of; a save asked meanwhile.
    s += ["together 2 3", "save 2", "save 3", "fail 2 unreachable", "fail 3 unreachable", "run"]
    for _ in range(8):
        s += ["ticks 10", "fail 2 unreachable", "fail 3 unreachable", "save 0", "run"]
    s += ["ticks 10", "run", "run"]
    # One of a pair out of reach and the other written.
    s += ["pass 1 2 10 5", "fail 2 unreachable", "run", "ticks 10", "run", "run"]
    return s


def logouts():
    s = head(6)
    s += ["logout 0", "run", "run"]
    # A logout beside its own save; a logout refused, asked again with the row it left with.
    s += ["save 1", "logout 1", "move 1 400", "run", "run"]
    s += ["logout 2", "fail 2 refused", "run", "ticks 20", "run", "run"]
    # A logout out of reach.
    s += ["logout 3", "fail 3 unreachable", "run", "ticks 10", "run", "run"]
    # The giver logs out as it hands over: the taker's save waits for the giver's final.
    s += ["pass 4 5 10 5", "logout 4", "run", "run", "run"]
    return s


def logouts_2():
    s = head(6)
    # The taker logs out; the giver's final refused with the taker's save beside it.
    s += ["pass 0 1 10 5", "logout 1", "run", "run"]
    s += ["pass 2 3 10 5", "logout 2", "fail 2 refused", "run", "run", "ticks 20", "run", "run", "run"]
    # A member already departing when the other's save comes.
    s += ["logout 4", "fail 4 refused", "run", "together 4 5", "save 5", "run", "ticks 20", "run", "run", "run"]
    return s


def stops():
    s = head(6)
    s += ["pass 0 1 10 5", "together 2 3", "hand 2 3 11 2", "move 4 500", "savenow all 0 1 2 3 4 5"]
    s += ["pass 0 1 10 5", "fail 1 refused", "savenow all 0 1 2 3 4 5", "savenow all 0 1"]
    s += ["logout 5", "fail 5 refused", "run", "savenow all 0 1 2 3 4 5"]
    return s


def storm(seed):
    r = random.Random(seed)
    n = 8
    s = head(n)
    gone = set()
    for _ in range(700):
        live = [k for k in range(n) if k not in gone]
        if len(live) < 2:
            break
        a, b = r.sample(live, 2)
        c = r.random()
        if c < 0.16:
            s.append(f"save {a}")
        elif c < 0.26:
            s.append(f"periodic {a}")
        elif c < 0.36:
            s.append(f"together {a} {b}")
        elif c < 0.50:
            s.append(f"pass {a} {b} {r.choice([10, 11, 20])} {r.randrange(1, 9)}")
            if r.random() < 0.8:
                s.append(f"link {a} {b}")
        elif c < 0.54:
            s.append(f"hand {a} {b} 10 {r.randrange(1, 9)}")
        elif c < 0.57:
            s.append(f"link {a} {b}")
        elif c < 0.65:
            s.append(f"fail {a} {r.choice(['refused', 'refused', 'unreachable'])}")
        elif c < 0.67 and len(live) > 3:
            s.append(f"logout {a}")
            gone.add(a)
        elif c < 0.72:
            s.append(f"move {a} {r.randrange(100, 600)}")
        elif c < 0.80:
            s.append(f"ticks {r.choice([1, 5, 10, 20])}")
        else:
            s.append("run")
    s += ["ticks 20", "run", "ticks 20", "run", "run", "savenow all " + " ".join(str(k) for k in range(n) if k not in gone)]
    return s


def linked(steps):
    """Each `pass` followed by its link, as the callers of `GameWorld.passed` link what they pass."""
    out = []
    for step in steps:
        out.append(step)
        if step.startswith("pass "):
            a = step.split(" ")
            out.append(f"link {a[1]} {a[2]}")
    return out


SCRIPTS = {
    "plain": plain,
    "joints": joints,
    "links": lambda: linked(links()),
    "refused": lambda: linked(refused()),
    "outages": lambda: linked(outages()),
    "logouts": lambda: linked(logouts()),
    "takers": lambda: linked(logouts_2()),
    "stops": lambda: linked(stops()),
    "storm-1": lambda: storm(1),
    "storm-2": lambda: storm(2),
    "storm-3": lambda: storm(3),
}

if __name__ == "__main__":
    for name, make in SCRIPTS.items():
        with open(f"{sys.argv[1]}/saves-{name}.script", "w") as f:
            f.write("\n".join(make()) + "\n")

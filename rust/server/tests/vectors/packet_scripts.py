#!/usr/bin/env python3
"""Writes the packet scripts PacketVectors.java runs and tests/packets.rs replays: for each handler group, worlds of
players at Lumbridge given runs of packets drawn from its own pool, the well-formed ones beside the ones a handler
refuses (a slot nobody has, an index out of range, an item not carried, a busy player, an object out of view), with
ticks between them for the walks and the queued defaults.

    python3 packet_scripts.py <directory>

Every script is seeded by its name, so a run writes the same files."""

import random
import sys
import zlib

TRIGGERS = (
    "TALK_NPC OP_NPC OP_LOC OP_BOUND USE_LOC USE_BOUND USE_NPC USE_PLAYER TAKE_OBJ ATTACK_NPC ATTACK_PLAYER KILL_NPC "
    "ESCAPE_NPC COMMAND WEAR_OBJ REMOVE_OBJ TIMED_EVENT PLAYER_RANGE_NPC PLAYER_RANGE_PLAYER SPELL_NPC OP_INV DROP_OBJ "
    "SPELL_INV SPELL_PLAYER SPELL_LOC USE_OBJ USE_INV CAT_GROWTH WINE_FERMENT"
).split()
# The triggers whose defaults are the items': content blocks them or not, as the script draws.
DEFAULTS = ["WEAR_OBJ", "REMOVE_OBJ", "TAKE_OBJ", "DROP_OBJ"]

# Client versions: the custom client, 235, 203 and 177.
VERSIONS = [10009, 235, 10009, 203, 10009, 177, 235, 10009]
# Lumbridge's yard: open ground, scenery and doorframes in reach.
SPOTS = [(122, 650), (123, 652), (125, 653), (121, 654), (126, 651), (124, 655), (122, 648), (127, 656)]
SCENERY = [(117, 650), (124, 652), (118, 655), (128, 658), (123, 650), (120, 652), (131, 646), (125, 646)]
BOUNDARIES = [(120, 655, 1), (132, 641, 2), (132, 659, 0)]
# The men, the imp and the unattackable ones a populated world has there.
NPCS = [1361, 1365, 1366, 1367, 1368, 3639, 3640, 3641, 3651]
# Coins, arrows, weapons, shields, helmets, bodies, legs, gloves, boots, amulets, a two-hander, a rune sword (40
# attack), a woman's top, food, bones, logs, a tinderbox and a gnome ball.
ITEMS = [10, 11, 0, 1, 28, 4, 2, 5, 6, 7, 8, 9, 15, 16, 17, 24, 45, 77, 75, 64, 308, 312, 18, 20, 14, 166, 981, 31, 13]
STACKS = {10, 11, 31}


def native(r, out, free):
    """Content blocks every trigger but those of `free` it draws."""
    blocked = [t for t in TRIGGERS if t not in free or r.random() < 0.25]
    out.append("native " + " ".join(blocked))


# The wilderness, level 1 and up, where players may be attacked.
WILD = [(120, 420), (121, 420), (120, 419), (122, 418), (119, 421)]


def start(r, out, conf, populate, free, spots):
    out.append(f"world {conf} {populate}")
    native(r, out, free)
    n = r.randint(3, 5)
    for k in range(n):
        x, y = spots[k]
        out.append(f"player {k} {x} {y} {VERSIONS[k]}")
        for skill in range(7):
            if r.random() < 0.6:
                level = r.choice([1, 5, 20, 40, 60])
                out.append(f"stat {k} {skill} {r.randint(0, level)} {level}")
        for _ in range(r.randint(0, 12)):
            give(r, out, k)
    for x, y in spots[:n]:
        out.append(f"watch {x} {y}")
    out.append("dump")
    return n


def give(r, out, k):
    item = r.choice(ITEMS)
    amount = r.choice([1, 2, 5, 1000]) if item in STACKS else 1
    noted = 1 if r.random() < 0.08 else 0
    out.append(f"inv {k} {item} {amount} {noted} 0")


def slot(r):
    if r.random() < 0.75:
        return r.randint(0, 7)
    return r.choice([8, 11, 14, 29, 30, 31, 35, -1, -2, 200])


def ticks(r, out, most=3):
    if r.random() < 0.7:
        out.append(f"tick {r.randint(1, most)}")


def trouble(r, out, n):
    """Now and then a player busy, or free again."""
    if r.random() < 0.06:
        out.append(f"set {r.randrange(n)} busy {r.randint(0, 1)}")


def items(r, out, n):
    k = r.randrange(n)
    kind = r.random()
    if kind < 0.3:
        out.append(f"in {k} Equip ITEM_EQUIP_FROM_INVENTORY {slot(r)}")
    elif kind < 0.5:
        op = r.choice(["ITEM_UNEQUIP_FROM_INVENTORY", "ITEM_UNEQUIP_FROM_EQUIPMENT"])
        out.append(f"in {k} Equip {op} {slot(r)}")
    elif kind < 0.7:
        amount = r.choice([1, 1, 2, 5, 1000, 0, -1, 100000])
        out.append(f"in {k} ItemCommand ITEM_DROP {slot(r)} {amount} {r.choice(ITEMS + [-1, 5000])} 0")
    elif kind < 0.8:
        out.append(f"in {k} ItemCommand ITEM_COMMAND {slot(r)} {r.choice([1, 1, 5])} 0 {r.choice([0, 0, 1])}")
    elif kind < 0.9:
        out.append(f"in {k} ItemOnItem ITEM_USE_ITEM {slot(r)} {slot(r)}")
    elif kind < 0.95:
        give(r, out, k)
    else:
        x, y = SPOTS[r.randrange(n)]
        out.append(f"in {k} TargetPosition GROUND_ITEM_TAKE {x} {y} {r.choice(ITEMS)}")


DROPPED = []


def takes(r, out, n):
    k = r.randrange(n)
    x, y = r.choice(SPOTS[:n])
    item = r.choice(ITEMS)
    kind = r.random()
    if kind >= 0.3 and DROPPED and r.random() < 0.8:
        # One the script dropped, which may be there still.
        x, y, item = r.choice(DROPPED[-6:])
    elif kind >= 0.3 and r.random() < 0.3:
        x, y = r.choice([(-1, 5), (9000, 9000), (124, 652)])
        item = r.choice(ITEMS + [-1, 99999])
    if kind < 0.3:
        amount = r.choice([1, 3, 500]) if item in STACKS else 1
        owner = r.choice(["-"] + [str(i) for i in range(n)])
        out.append(f"drop {item} {amount} {1 if r.random() < 0.1 else 0} {x} {y} {owner}")
        DROPPED.append((x, y, item))
    elif kind < 0.7:
        out.append(f"in {k} TargetPosition GROUND_ITEM_TAKE {x} {y} {item}")
    elif kind < 0.9:
        out.append(f"in {k} ItemOnGroundItem GROUND_ITEM_USE_ITEM {x} {y} {slot(r)} {item}")
    elif kind < 0.95:
        out.append(f"set {k} iron {r.choice([0, 0, 1, 2])}")
    else:
        out.append(f"cache {k} cert_optout b 1")


def mobs(r, out, n):
    k = r.randrange(n)
    npc = r.choice(NPCS + [0, 3999, -1, 4000, 70000])
    other = r.choice(list(range(n)) * 3 + [7, -1, 2000, 1999])
    kind = r.random()
    if kind < 0.2:
        out.append(f"in {k} TargetMob NPC_TALK_TO {npc}")
    elif kind < 0.35:
        out.append(f"in {k} TargetMob {r.choice(['NPC_COMMAND', 'NPC_COMMAND2'])} {npc}")
    elif kind < 0.5:
        out.append(f"in {k} TargetMob NPC_ATTACK {npc}")
    elif kind < 0.6:
        out.append(f"in {k} TargetMob PLAYER_ATTACK {other}")
    elif kind < 0.7:
        out.append(f"in {k} TargetMob PLAYER_FOLLOW {other}")
    elif kind < 0.82:
        out.append(f"in {k} ItemOnMob NPC_USE_ITEM {npc} {slot(r)}")
    elif kind < 0.92:
        out.append(f"in {k} ItemOnMob PLAYER_USE_ITEM {other} {slot(r)}")
    elif kind < 0.95:
        out.append(f"npcset {r.choice(NPCS[:5])} {r.choice(['busy 1', 'busy 0', 'ctimer 0', 'ctimer -100000', 'ranaway 2'])}")
    elif kind < 0.97:
        out.append(f"set {r.randrange(n)} {r.choice(['ranaway 3', 'ranaway -100', 'ctimer -100000'])}")
    else:
        # Lumbridge again, beside a man, or the wilderness, where players may be attacked.
        x, y = r.choice(SPOTS + [(125, 654), (128, 649)] + WILD)
        out.append(f"place {k} {x} {y}")


def objects(r, out, n):
    k = r.randrange(n)
    kind = r.random()
    if kind < 0.35:
        x, y = r.choice(SCENERY + [(-1, 3), (300, 300), (122, 651)])
        out.append(f"in {k} TargetObject {r.choice(['OBJECT_COMMAND', 'OBJECT_COMMAND2'])} {x} {y} 0")
    elif kind < 0.55:
        x, y, d = r.choice(BOUNDARIES + [(120, 655, 0), (5, -1, 1), (120, 655, -1)])
        op = r.choice(["INTERACT_WITH_BOUNDARY", "INTERACT_WITH_BOUNDARY2"])
        out.append(f"in {k} TargetObject {op} {x} {y} {d}")
    elif kind < 0.72:
        x, y = r.choice(SCENERY + [(300, 300)])
        out.append(f"in {k} ItemOnObject USE_ITEM_ON_SCENERY {x} {y} 0 {slot(r)} 0")
    elif kind < 0.88:
        x, y, d = r.choice(BOUNDARIES + [(120, 655, 0)])
        out.append(f"in {k} ItemOnObject USE_WITH_BOUNDARY {x} {y} {d} {slot(r)} {r.choice(ITEMS)}")
    else:
        # Beside the well, the fountain, the ladder, the doors and the doorframes.
        x, y = r.choice(SPOTS + [(119, 655), (125, 652), (118, 651), (120, 655), (121, 655), (128, 657), (132, 660)])
        out.append(f"place {k} {x} {y}")


def prayers(r, out, n):
    k = r.randrange(n)
    kind = r.random()
    prayer = r.choice(list(range(14)) * 3 + [-1, 14, 200])
    if kind < 0.55:
        out.append(f"in {k} Prayer PRAYER_ACTIVATED {prayer}")
    elif kind < 0.8:
        out.append(f"in {k} Prayer PRAYER_DEACTIVATED {prayer}")
    elif kind < 0.9:
        level = r.choice([1, 10, 31, 45, 70])
        out.append(f"stat {k} 5 {r.randint(0, level)} {level}")
    elif kind < 0.95:
        out.append(f"set {k} iron {r.choice([0, 2, 1])}")
    else:
        out.append(f"in {k} CombatStyle COMBAT_STYLE_CHANGED {r.choice([0, 1, 2, 3, 4, -1])}")


def new_players(r, out, n):
    k = r.randrange(n)
    kind = r.random()
    if kind < 0.25:
        out.append(f"set {k} changing {r.choice([1, 1, 0])}")
    elif kind < 0.75:
        head = r.choice([0, 3, 5, 6, 7, 2, -1])
        body = r.choice([1, 4, 4, 0, 9])
        skin = r.choice([0, 1, 2, 3, 4, 5, 9, 42, 43, -1])
        fields = [
            r.choice([1, 2, 0]), head, body, r.choice([2, 2, 2, 1]), r.choice([0, 3, 9, 10, -1]),
            r.choice([0, 7, 14, 15]), r.choice([0, 7, 14, 15]), skin, 0, 0, r.choice([0, 0, 1, 2, 3]),
            r.choice([0, 1]),
        ]
        out.append(f"in {k} PlayerAppearance PLAYER_APPEARANCE_CHANGE " + " ".join(map(str, fields)))
    elif kind < 0.8:
        out.append(f"set {k} lastlogin {r.choice([0, 1700000000000])}")
    elif kind < 0.85:
        out.append(f"cache {k} {r.choice(['tutorial_appearance b 1', 'onexp_mode b 1', 'tutorial i 10'])}")
    elif kind < 0.9:
        out.append(f"set {k} skins {r.choice([0, 20, 43])} {r.randint(0, 1)}")
    else:
        out.append(f"in {k} NoPayload SKIP_TUTORIAL")


def skips(r, out, n):
    """A world's end, the event a skip leaves not yet due: each player on the island or off it, busy or not."""
    for k in range(n):
        x, y = r.choice([(200, 730), (215, 745), (215, 745), (122, 650)])
        out.append(f"place {k} {x} {y}")
        out.append(f"set {k} busy {1 if r.random() < 0.2 else 0}")
        out.append(f"in {k} NoPayload SKIP_TUTORIAL")
        out.append(f"in {k} NoPayload SKIP_TUTORIAL")


def commands(r, out, n):
    k = r.randrange(n)
    text = r.choice(["", " ", "g hello there", "ONLINE", "  stats  7  ", "tele 122 650", "a  b   c", "x" * 90, "Kick p1"])
    out.append(f"in {k} Command COMMAND {text.encode().hex() or '00'}")


# The desert's tiles: in it, in the pass, by the north-west edge, in the camps, on the dunes, and Lumbridge.
DESERT = [(100, 760), (120, 780), (70, 740), (150, 800), (49, 815), (59, 733)]
NOT_DESERT = [(62, 725), (75, 722), (85, 805), (170, 790), (189, 815), (122, 650)]
# Water skins from full to empty, jugs, bowls and buckets of water and empty, the desert shirt, robe and boots.
WATER = [1016, 1082, 1083, 1084, 1085, 141, 140, 342, 341, 50, 21]
DESERT_CLOTHES = [1020, 1019, 990]


def heat_kit(r, out, k):
    """Water and clothes for the desert, some of them worn, and armour."""
    for _ in range(r.randint(0, 6)):
        out.append(f"inv {k} {r.choice(WATER)} 1 0 0")
    for item in DESERT_CLOTHES + ITEMS[3:12]:
        if r.random() < 0.2:
            if r.random() < 0.5:
                out.append(f"inv {k} {item} 1 0 1")
            else:
                out.append(f"eq {k} {r.choice([0, 1, 2, 5, 6, 7, 8, 9])} {item} 1")


def desert_start(r, out, n):
    """Each player kitted, some carrying a counter from the save, one now and then staff, and the join's events. The
    hits stay high: the vectors' world has no deaths."""
    for k in range(n):
        out.append(f"stat {k} 3 99 99")
        heat_kit(r, out, k)
        if r.random() < 0.3:
            out.append(f"cache {k} desert_heat_counter l {r.choice([0, 1, 5, 139, -3])}")
        if r.random() < 0.1:
            out.append(f"set {k} group {r.choice([0, 1, 2])}")
        out.append(f"joined {k}")


def desert(r, out, n):
    k = r.randrange(n)
    kind = r.random()
    if kind < 0.45:
        x, y = r.choice(DESERT if r.random() < 0.75 else NOT_DESERT)
        out.append(f"place {k} {x} {y}")
    elif kind < 0.6:
        out.append(f"inv {k} {r.choice(WATER)} 1 0 0")
    elif kind < 0.7:
        out.append(f"in {k} Equip ITEM_EQUIP_FROM_INVENTORY {slot(r)}")
    elif kind < 0.8:
        out.append(f"stat {k} 3 {r.randint(60, 99)} 99")
    out.append(f"tick {r.randint(1, 60)}")


# Names with an account, the players' own among them, and those given to reports.
ACCOUNTS = ["p0", "p1", "p3", "Zed", "bob_y", "Al%ce"]
REPORTED = ["p1", "P1", "p3", "p9", "", "zed", "ZED", "bob_y", "bobby", "bob", "%", "p_", "al%", "nobody", "Al%ce"]
# The rules a report needs no recent line for, and three that do.
REASONS = [4, 6, 72, 70, 36, 37, 38, 39, 44, 1, 2, 12]


def reports_start(r, out, n):
    for i, name in enumerate(ACCOUNTS):
        if r.random() < 0.85:
            out.append(f"account {10 + i} {name.encode().hex()}")
    for k in range(n):
        if r.random() < 0.15:
            out.append(f"set {k} group {r.choice([1, 2, 3])}")


def reports(r, out, n):
    k = r.randrange(n)
    name = f"p{k}" if r.random() < 0.08 else r.choice(REPORTED)
    mutes = 1 if r.random() < 0.05 else 0
    out.append(f"in {k} Report REPORT_ABUSE {name.encode().hex() or '-'} {r.choice(REASONS)} {mutes}")
    if r.random() < 0.3:
        out.append(f"tick {r.choice([1, 50, 94, 100])}")


GROUPS = {
    "items": (items, DEFAULTS, 0),
    "takes": (takes, DEFAULTS, 0),
    "mobs": (mobs, DEFAULTS, 1),
    "objects": (objects, DEFAULTS, 1),
    "prayers": (prayers, [], 0),
    "newplayers": (new_players, DEFAULTS, 0),
    "commands": (commands, [], 0),
    "desert": (desert, [], 0),
    "reports": (reports, [], 0),
}
STARTS = {"desert": desert_start, "reports": reports_start}
CONFS = {"cabbage": "rsccabbage.conf", "uranium": "uranium.conf"}


def script(group, conf, worlds, ops):
    name = f"packets-{group}-{conf}"
    r = random.Random(zlib.crc32(name.encode()))
    op, free, populate = GROUPS[group]
    out = []
    for world in range(worlds):
        DROPPED.clear()
        wild = group == "mobs" and world % 2 == 1
        n = start(r, out, CONFS[conf], populate, free, WILD if wild else DESERT if group == "desert" else SPOTS)
        if group in STARTS:
            STARTS[group](r, out, n)
        if group == "newplayers":
            for k in range(n):
                out.append(f"set {k} changing 1")
        for _ in range(ops):
            if r.random() < 0.05:
                native(r, out, free)
            if group not in STARTS:
                trouble(r, out, n)
            op(r, out, n)
            ticks(r, out, 6 if group in ("mobs", "objects", "takes") else 2)
        if group == "newplayers":
            skips(r, out, n)
        out.append("tick 4")
    return name, out


def main():
    directory = sys.argv[1]
    sizes = {"items": (6, 160), "takes": (5, 160), "mobs": (5, 220), "objects": (5, 220), "prayers": (3, 150),
             "newplayers": (4, 120), "commands": (1, 30), "desert": (4, 60), "reports": (3, 50)}
    for group, (worlds, ops) in sizes.items():
        for conf in CONFS:
            name, lines = script(group, conf, worlds, ops)
            with open(f"{directory}/{name}.script", "w") as f:
                f.write("\n".join(lines) + "\n")
            print(name, len(lines))


if __name__ == "__main__":
    main()

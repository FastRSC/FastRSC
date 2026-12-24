#!/usr/bin/env python3
"""Writes the magic, ranged and death scripts MagicVectors.java runs and tests/magic.rs replays: worlds of players
built directly, in the wilderness, at Lumbridge, in the Mage Arena, on Karamja and on tutorial island, given runs of
spell and attack packets against fitting and unfitting targets, with and without the runes, staffs, levels and
ammunition, and killed by NPCs, by each other and by nothing, with ticks between for the walks, the projectiles and
the events.

    python3 magic_scripts.py <directory> <data root>

Every script is seeded by its name, so a run writes the same files."""

import random
import re
import sys
import zlib

TRIGGERS = (
    "TALK_NPC OP_NPC OP_LOC OP_BOUND USE_LOC USE_BOUND USE_NPC USE_PLAYER TAKE_OBJ ATTACK_NPC ATTACK_PLAYER KILL_NPC "
    "ESCAPE_NPC COMMAND WEAR_OBJ REMOVE_OBJ TIMED_EVENT PLAYER_RANGE_NPC PLAYER_RANGE_PLAYER SPELL_NPC OP_INV DROP_OBJ "
    "SPELL_INV SPELL_PLAYER SPELL_LOC USE_OBJ USE_INV CAT_GROWTH WINE_FERMENT"
).split()
# What the engine's own defaults answer when content does not block.
FREE = [
    "SPELL_NPC", "SPELL_INV", "SPELL_PLAYER", "SPELL_LOC", "PLAYER_RANGE_NPC", "PLAYER_RANGE_PLAYER", "KILL_NPC",
    "ATTACK_NPC", "ATTACK_PLAYER", "WEAR_OBJ", "REMOVE_OBJ", "TAKE_OBJ", "DROP_OBJ",
]

CONFS = {
    "uranium": "uranium.conf",
    "cabbage": "rsccabbage.conf",
    "retro": "uranium.conf rapid_cast_spells=true block_use_magic_in_combat=true ranged_gives_xp_hit=true "
    "uses_pk_mode=true spell_range_distance=3",
    "feed": "rsccabbage.conf want_kill_feed=true",
}
# Client versions: the custom client mostly, 235 and 203 for the spell checks' other order.
VERSIONS = [10009, 10009, 235, 10009, 203, 10009, 10009, 10009]

# Open ground: the wilderness at levels 1 to 3, deep wilderness, Lumbridge's yard, the Mage Arena, Karamja,
# tutorial island.
WILD = [(120, 420), (121, 420), (120, 419), (122, 418), (119, 421), (123, 420), (121, 422), (118, 419)]
DEEP = [(120, 250), (121, 250), (120, 249), (122, 251), (119, 251), (123, 250), (121, 252), (118, 249)]
SAFE = [(122, 650), (123, 652), (125, 653), (121, 654), (126, 651), (124, 655), (122, 648), (127, 656)]
ARENA = [(228, 130), (229, 130), (228, 129), (230, 131), (227, 131), (231, 130), (229, 132), (226, 129)]
KARAMJA = [(370, 700), (371, 700), (370, 699), (372, 701), (369, 701), (373, 700), (371, 702), (368, 699)]
TUTORIAL = [(216, 744), (217, 744), (216, 743), (218, 745), (215, 745), (219, 744), (217, 746), (214, 743)]
# Beside the obelisks of air, water, earth and fire.
OBELISKS = [(231, 394), (414, 509), (230, 3248), (421, 3336)]
PLACES = {"obelisks": [(x - 1, y + 1) for x, y in OBELISKS], "wild": WILD, "deep": DEEP, "safe": SAFE, "arena": ARENA, "karamja": KARAMJA, "tutorial": TUTORIAL}

RUNES = [31, 32, 33, 34, 35, 36, 38, 40, 41, 42, 46, 619, 825]
STAVES = [197, 615, 682, 102, 616, 683, 101, 617, 684, 103, 618, 685, 1216, 1217, 1218, 1000]
# The magic and smithing capes, the god capes, the chaos gauntlets, the pendant of Armadyl, the ring of avarice, the
# ranged cape and the crown of mimicry.
WORN = [1382, 1383, 1213, 1214, 1215, 701, 726, 1319, 1524, 1510]
# What the item spells are cast on: jewellery, talismans, ores and bars, coins, Ana, bones, rum, a plague sample,
# and plain goods.
CASTABLE = [
    302, 303, 304, 305, 610, 543, 1504, 1505, 1506, 1507, 284, 285, 286, 287, 1321, 1300, 1301, 1305, 1311, 150, 151,
    202, 155, 152, 153, 154, 409, 149, 169, 170, 10, 1039, 20, 318, 812, 1, 28, 77, 75, 4, 166, 400, 401, 11, 190,
]
STACKS = {10, 11, 190, 31, 32, 33, 34, 35, 36, 38, 40, 41, 42, 46, 619, 825, 638, 640, 642, 644, 646, 723, 1449,
          1450, 786, 592, 1451, 1452, 574, 639, 641, 643, 645, 647, 1013, 1015, 1024, 1068, 1069, 1070, 1122, 1123,
          1124, 1125, 1126, 1127}
BOWS = [189, 188, 649, 648, 651, 650, 653, 652, 655, 654, 657, 656, 1454, 60, 59, 1453]
ARROWS = [1450, 1449, 723, 647, 646, 645, 644, 643, 642, 641, 640, 639, 638, 574, 11]
BOLTS = [786, 592, 190, 1451, 1452]
THROWN = [1075, 1076, 1077, 1078, 1079, 1080, 1081, 1013, 1015, 1122, 1123, 1124, 1125, 1126, 1127, 1128, 1129,
          1130, 1131, 1132, 1133, 1134, 1070, 1069, 1068, 1024, 827, 1088, 1089, 1090, 1091, 1092, 1135, 1136, 1137,
          1138, 1139, 1140]
# Rats, a man, skeletons, zombies, a ghost, Delrith, Lucien, Salarin, both Kolodions, Chronozon, the dragons, a
# unicorn, a chicken and Peter Skippin.
NPCS = [19, 29, 11, 46, 40, 52, 41, 53, 35, 364, 567, 713, 757, 315, 196, 202, 201, 291, 0, 3, 822, 15]
# What dies with a player: armour and weapons of every price, stacks, untradables and quest items.
CARRIED = [
    10, 11, 0, 1, 28, 4, 2, 5, 6, 7, 8, 9, 15, 16, 17, 24, 45, 77, 75, 64, 308, 312, 18, 20, 14, 166, 981, 31, 13,
    81, 93, 401, 400, 402, 594, 593, 795, 1278, 698, 699, 700, 701, 1288, 575, 576, 577, 578, 579, 580, 581, 1263,
    422, 677, 828, 831, 832, 1156, 316, 317, 522, 597, 1213, 1216, 189, 60, 638, 190, 1013, 1075, 373, 546,
]

SELF = ["CAST_ON_SELF", "CAST_ON_LAND"]
OPS = [
    "CAST_ON_SELF", "CAST_ON_LAND", "PLAYER_CAST_PVP", "CAST_ON_NPC", "CAST_ON_INVENTORY_ITEM", "CAST_ON_BOUNDARY",
    "CAST_ON_SCENERY", "CAST_ON_GROUND_ITEM",
]
TELEPORTS = [12, 15, 18, 22, 26, 31]
INVENTORY_SPELLS = [3, 13, 24, 30, 42, 10, 28, 21, 9, 44]
MOB_SPELLS = [0, 2, 4, 6, 8, 11, 14, 17, 20, 23, 27, 32, 37, 39, 43, 45, 1, 5, 9, 41, 44, 46, 19, 25, 33, 34, 35]
GOD_NAMES = ["Claws of Guthix", "Saradomin strike", "Flames of Zamorak", "Iban blast"]
BAD_SPELLS = [-1, 48, 49, 200, 65536, 65537, 65540, 65545, 65546, 70000]


class Script:
    def __init__(self, name, spells):
        self.r = random.Random(zlib.crc32(name.encode()))
        self.out = []
        self.spells = spells
        self.n = 0
        self.npcs = []
        self.spots = []
        self.tab = False

    def say(self, line):
        self.out.append(line)

    def native(self, chance=0.1):
        """Content blocks every trigger but the engine's own, and of those the few it draws."""
        blocked = [t for t in TRIGGERS if t not in FREE or self.r.random() < chance]
        self.say("native " + " ".join(blocked))

    def start(self, conf, place, players=None, populate=0, block=0.1):
        r = self.r
        free = " member_world=false" if r.random() < 0.08 else ""
        self.say(f"world {CONFS[conf]}{free}".replace(".conf", f".conf {populate}", 1))
        self.tab = conf in ("cabbage", "feed")
        self.native(block)
        self.n = players or r.randint(3, 5)
        self.spots = list(PLACES[place])
        self.npcs = []
        self.bag = {k: [] for k in range(8)}
        for k in range(self.n):
            x, y = self.spots[k]
            self.say(f"player {k} {x} {y} {VERSIONS[k]}")
            self.say(f"stat {k} 3 {r.choice([10, 30, 99])} 99")
        for x, y in self.spots:
            self.say(f"watch {x} {y}")
        self.say("watch 120 648")
        self.say("dump")

    def npc(self, npc_id, near=None, radius=0, by=None):
        k = self.r.randrange(len(self.spots)) if near is None else near
        x, y = self.spots[k]
        dx, dy = by or self.r.choice([(0, 0), (1, 0), (0, 1), (2, 1), (-1, 0), (3, 3), (-2, 2)])
        self.say(f"npc {npc_id} {x + dx} {y + dy} {radius}")
        self.npcs.append(len(self.npcs))

    def ticks(self, most=4):
        n = self.r.randint(1, most)
        self.say(f"tick {n}" if n > 1 else "tick")

    def give(self, k, item, amount=None, noted=0):
        if amount is None:
            amount = self.r.choice([1, 2, 5, 30, 1000]) if item in STACKS else 1
        self.say(f"inv {k} {item} {amount} {noted} 0")
        self.bag[k].append(item)

    def wear(self, k, item, slot=None, amount=1):
        """Worn as the world wears it: in the equipment on a tab world, wielded in the inventory elsewhere."""
        if self.tab:
            self.say(f"eq {k} {self.r.randrange(11) if slot is None else slot} {item} {amount}")
        else:
            self.say(f"inv {k} {item} {amount} 0 1")
            self.bag[k].append(item)

    def runes(self, k, spell, short=False):
        for rune, count in self.spells[spell]:
            amount = count * self.r.randint(1, 4)
            if short and self.r.random() < 0.5:
                amount = count - 1
            if amount > 0:
                self.give(k, rune, amount)

    def magic(self, k, level=None):
        level = self.r.choice([1, 45, 59, 60, 80, 99, 99, 99, 99, 99, 99]) if level is None else level
        self.say(f"stat {k} 6 {level} {level}")

    def rich(self, k):
        """Every rune by the thousand and the level for every spell."""
        self.magic(k, 99)
        for rune in RUNES:
            self.give(k, rune, 1000)

    def ready(self, k):
        if self.r.random() < 0.85:
            self.say(f"set {k} lastcast -100000")

    def spell(self, k, op, spell, target=0, coord=None):
        x, y = coord if coord else ("-", "-")
        self.say(f"in {k} Spell {op} {spell} {target} {x} {y}")

    def other(self, k):
        return self.r.choice([j for j in range(self.n) if j != k])

    def index(self, limit):
        if self.r.random() < 0.9 and limit:
            return self.r.randrange(limit)
        return self.r.choice([-1, 7, 500, 1999, 2000, 5000])


def spell_defs(data_root):
    text = open(f"{data_root}/conf/server/defs/SpellDef.xml").read()
    spells = []
    for block in re.findall(r"<SpellDef>(.*?)</SpellDef>", text, re.S):
        runes = re.findall(r"<entry>\s*<int>(\d+)</int>\s*<int>(\d+)</int>\s*</entry>", block)
        spells.append([(int(a), int(b)) for a, b in runes])
    assert len(spells) == 48
    return spells


def kit(s, k):
    """A caster's random kit: a level, runes for a few spells, perhaps a staff and a cape."""
    r = s.r
    if r.random() < 0.6:
        s.rich(k)
    else:
        s.magic(k)
        for _ in range(r.randint(0, 4)):
            s.runes(k, r.randrange(48), short=r.random() < 0.2)
    if r.random() < 0.5:
        s.wear(k, r.choice(STAVES), slot=4)
    if r.random() < 0.5:
        s.wear(k, r.choice(WORN), slot=r.choice([5, 6, 7, 8]))
    for _ in range(r.randint(0, 5)):
        s.give(k, r.choice(CASTABLE))


def self_casts(s, conf, rounds):
    """The teleports and their blocks, Bones to Bananas, Charge, and every spell cast on oneself and on the land."""
    r = s.r
    for _ in range(rounds):
        place = r.choice(["safe", "safe", "wild", "deep", "arena", "karamja"])
        s.start(conf, place)
        for k in range(s.n):
            kit(s, k)
            if r.random() < 0.5:
                s.say(f"cache {k} ardougne_scroll b 1")
            if r.random() < 0.5:
                s.say(f"cache {k} watchtower_scroll b 1")
            for god in GOD_NAMES[:3]:
                if r.random() < 0.4:
                    s.say(f"cache {k} {god.replace(' ', '+')}_casts i {r.choice([1, 50, 99, 100, 150])}")
        s.say("dump")
        for _ in range(r.randint(25, 45)):
            k = r.randrange(s.n)
            roll = r.random()
            s.ready(k)
            if roll < 0.3:
                spell = r.choice(TELEPORTS)
                if r.random() < 0.8:
                    s.runes(k, spell)
                if r.random() < 0.15:
                    s.give(k, r.choice([1039, 318, 812]))
                s.spell(k, "CAST_ON_SELF", spell)
            elif roll < 0.45:
                if r.random() < 0.8:
                    s.runes(k, 7)
                for _ in range(r.randint(0, 4)):
                    s.give(k, 20, 1, 1 if r.random() < 0.15 else 0)
                s.spell(k, r.choice(SELF), 7)
            elif roll < 0.6:
                if r.random() < 0.8:
                    s.runes(k, 47)
                s.spell(k, r.choice(SELF), 47)
            elif roll < 0.68:
                s.spell(k, r.choice(OPS), r.choice(BAD_SPELLS), s.index(s.n), r.choice([None, s.spots[0]]))
            elif roll < 0.74:
                s.say(f"set {k} busy {r.randint(0, 1)}")
            elif roll < 0.8:
                x, y = r.choice(PLACES[r.choice(list(PLACES))])
                s.say(f"place {k} {x} {y}")
            elif roll < 0.85:
                s.magic(k)
            elif roll < 0.88:
                s.say(f"duel {k} {s.other(k)} {r.choice([0, 0, 1])} {r.choice(['0000', '0100', '1111'])}")
            else:
                spell = r.randrange(48)
                if r.random() < 0.7:
                    s.runes(k, spell)
                s.spell(k, r.choice(SELF), spell)
            s.ticks()


ENCHANTS = {302: 3, 1504: 3, 284: 3, 1321: 3, 303: 13, 1505: 13, 285: 13, 304: 24, 1506: 24, 286: 24, 305: 30,
            1507: 30, 287: 30, 610: 42, 543: 42}
ORES = [150, 151, 202, 152, 153, 154, 409, 149]


def fitting(s, k, item):
    """The spell an item takes, and for an ore what smelts with it."""
    r = s.r
    if item in ENCHANTS:
        return ENCHANTS[item]
    if item in ORES:
        if r.random() < 0.8:
            other = {150: 202, 202: 150}.get(item, 155)
            for _ in range(r.choice([1, 2, 4, 8])):
                s.give(k, other)
        return 21
    if item is not None and 1300 <= item <= 1311:
        return r.choice([9, 44])
    return r.choice([10, 28])


def item_casts(s, conf, rounds):
    """The enchantments, the talismans' curses, alchemy and Superheat on every kind of item and slot."""
    r = s.r
    for _ in range(rounds):
        s.start(conf, r.choice(["safe", "wild"]), block=r.choice([0.0, 0.1]))
        for k in range(s.n):
            if r.random() < 0.7:
                s.rich(k)
            else:
                s.magic(k, r.choice([1, 30, 60, 99]))
            s.say(f"stat {k} 13 {r.choice([1, 20, 50, 99, 99, 99])} 99")
            for _ in range(r.randint(4, 12)):
                item = r.choice(CASTABLE)
                s.give(k, item, noted=1 if r.random() < 0.08 else 0)
            if r.random() < 0.5:
                s.wear(k, r.choice(STAVES + WORN), slot=4)
            if r.random() < 0.5:
                s.wear(k, 1383, slot=8)
            if r.random() < 0.3:
                s.wear(k, r.choice([302, 303, 284, 1504, 1300]), slot=6)
        s.say("dump")
        for _ in range(r.randint(30, 50)):
            k = r.randrange(s.n)
            roll = r.random()
            s.ready(k)
            bag = s.bag[k]
            if roll < 0.45 and bag:
                at = r.randrange(len(bag))
                special = [i for i, item in enumerate(bag) if item in ENCHANTS or item in ORES or 1300 <= (item or 0) <= 1311]
                if special and r.random() < 0.8:
                    at = r.choice(special)
                spell = fitting(s, k, bag[at])
                if r.random() < 0.9:
                    s.runes(k, spell)
                    bag.pop(at)
                    bag.append(None)
                s.spell(k, "CAST_ON_INVENTORY_ITEM", spell, at)
            elif roll < 0.75:
                spell = r.choice(INVENTORY_SPELLS) if r.random() < 0.9 else r.randrange(48)
                if r.random() < 0.85:
                    s.runes(k, spell, short=r.random() < 0.1)
                slot = r.randrange(30) if r.random() < 0.9 else r.choice([-1, 29, 30, 31, 200])
                s.spell(k, "CAST_ON_INVENTORY_ITEM", spell, slot)
            elif roll < 0.88:
                for _ in range(r.randint(1, 4)):
                    s.give(k, r.choice(CASTABLE + [155, 155, 155, 151, 153, 154]))
            elif roll < 0.9:
                other = s.other(k)
                s.say(f"duel {k} {other} {r.choice([0, 0, 1])} 0000")
            elif roll < 0.95:
                s.say(f"stat {k} 13 {r.choice([1, 20, 50, 99])} 99")
            else:
                s.native(0.3)
            s.ticks(2)


def mob_casts(s, conf, rounds):
    """Every combat spell, curse and god spell at NPCs and players: in and out of range, with and without the
    runes, staffs and levels, in the wilderness, the safe zones and the Mage Arena, in duels and in fights."""
    r = s.r
    for _ in range(rounds):
        place = r.choice(["wild", "wild", "safe", "arena", "deep"])
        s.start(conf, place, block=r.choice([0.0, 0.05]))
        for _ in range(r.randint(3, 6)):
            s.npc(r.choice(NPCS))
        for k in range(s.n):
            kit(s, k)
            s.say(f"stat {k} 1 {r.choice([1, 40, 99])} 99")
            if r.random() < 0.5:
                s.say(f"quest {k} 41 -1")
            if r.random() < 0.3:
                s.say(f"quest {k} 27 {r.choice([-1, -2, 3])}")
            for god in GOD_NAMES:
                if r.random() < 0.5:
                    s.say(f"cache {k} {god.replace(' ', '+')}_casts i {r.choice([0, 1, 50, 99, 100, 150])}")
            if r.random() < 0.3:
                s.say(f"cache {k} famcrest_gauntlets i {r.choice([0, 2, 2, 3])}")
            if r.random() < 0.3:
                s.say(f"set {k} charge 360000")
            if r.random() < 0.2:
                s.say(f"pray {k} {r.choice([8, 12, 13])} 1")
        s.say("dump")
        if r.random() < 0.5:
            every(s)
        for _ in range(r.randint(30, 55)):
            k = r.randrange(s.n)
            roll = r.random()
            s.ready(k)
            if roll < 0.45:
                spell = r.choice(MOB_SPELLS) if r.random() < 0.93 else r.randrange(48)
                if r.random() < 0.85:
                    s.runes(k, spell, short=r.random() < 0.08)
                if spell in (33, 34, 35, 25) and r.random() < 0.7:
                    s.wear(k, {33: 1217, 34: 1218, 35: 1216, 25: 1000}[spell], slot=4)
                s.spell(k, "CAST_ON_NPC", spell, s.index(len(s.npcs)))
            elif roll < 0.75:
                spell = r.choice(MOB_SPELLS) if r.random() < 0.93 else r.randrange(48)
                if r.random() < 0.85:
                    s.runes(k, spell, short=r.random() < 0.08)
                if spell in (33, 34, 35, 25) and r.random() < 0.7:
                    s.wear(k, {33: 1217, 34: 1218, 35: 1216, 25: 1000}[spell], slot=4)
                target = s.other(k) if r.random() < 0.92 else s.index(0)
                s.spell(k, "PLAYER_CAST_PVP", spell, target)
            elif roll < 0.79:
                x, y = r.choice(s.spots if r.random() < 0.7 else PLACES[r.choice(list(PLACES))])
                s.say(f"place {k} {x + r.choice([0, 0, 6, -9])} {y}")
            elif roll < 0.82:
                other = s.other(k)
                options = r.choice(["0000", "0100", "0100", "1111"])
                active = r.choice([0, 0, 1])
                s.say(f"duel {k} {other} {active} {options}")
                s.say(f"duel {other} {k} {active} {options}")
            elif roll < 0.84:
                target = f"n{r.randrange(len(s.npcs))}" if r.random() < 0.5 else f"p{s.other(k)}"
                s.say(f"fight p{k} {target}")
            elif roll < 0.9:
                s.say(f"set {k} ranaway {r.choice([0, -1, -10])}")
            elif roll < 0.93:
                s.say(f"stat {k} 3 {r.choice([1, 2, 5, 40])} 99")
            elif roll < 0.96:
                s.say(f"npcset {r.randrange(len(s.npcs))} level 3 {r.choice([1, 2, 5])}")
            else:
                s.native(0.3)
            s.ticks(5)
        s.say("tick 8")


def every(s):
    """Each mob spell from a caster with everything, at each NPC and at a player."""
    r = s.r
    k = r.randrange(s.n)
    s.rich(k)
    s.say(f"quest {k} 41 -1")
    for staff in (1217, 1218, 1216, 1000):
        s.say(f"inv {k} {staff} 1 0 1" if not s.tab else f"inv {k} {staff} 1 0 0")
    if s.tab:
        s.say(f"eq {k} 4 {r.choice([1217, 1218, 1216, 1000])} 1")
    spells = list(MOB_SPELLS)
    r.shuffle(spells)
    for spell in spells:
        s.say(f"set {k} lastcast -100000")
        if r.random() < 0.6:
            s.spell(k, "CAST_ON_NPC", spell, r.randrange(len(s.npcs)))
        else:
            s.spell(k, "PLAYER_CAST_PVP", spell, s.other(k))
        s.say(f"tick {r.choice([2, 3, 3, 4])}")


def ground_casts(s, conf, rounds):
    """Telekinetic Grab at items owned, others', the world's, ungrabbable and gone; the orbs and casts on scenery
    and boundaries in a populated world."""
    r = s.r
    grabbed = [10, 20, 1289, 1156, 980, 1264, 1093, 1039, 27, 400, 31, 1300, 77, 422, 1213, 723, 11]
    for _ in range(rounds):
        populated = 1 if r.random() < 0.4 else 0
        place = "safe" if populated else r.choice(["safe", "wild"])
        s.start(conf, place, populate=populated)
        for k in range(s.n):
            if r.random() < 0.7:
                s.rich(k)
            else:
                s.magic(k, r.choice([1, 32, 33, 60, 99]))
            if r.random() < 0.2:
                s.say(f"set {k} iron {r.choice([1, 2, 3, 4])}")
            if r.random() < 0.2:
                s.say(f"cache {k} cert_optout b 1")
            for _ in range(r.randint(0, 3)):
                s.runes(k, r.choice([16, 16, 29, 36, 38, 40]))
        s.say("dump")
        dropped = []
        for _ in range(r.randint(25, 45)):
            k = r.randrange(s.n)
            roll = r.random()
            s.ready(k)
            x, y = r.choice(s.spots)
            if roll < 0.3 or not dropped:
                owner = r.choice(["-"] + list(range(s.n)))
                item = r.choice(grabbed)
                amount = r.choice([1, 5, 300]) if item in STACKS else 1
                s.say(f"drop {item} {amount} {1 if r.random() < 0.1 else 0} {x} {y} {owner}")
                dropped.append((item, x, y))
            elif roll < 0.7:
                if r.random() < 0.85:
                    s.runes(k, 16)
                item, ix, iy = r.choice(dropped)
                if r.random() < 0.1:
                    item, ix, iy = r.choice(grabbed), x, y
                s.spell(k, "CAST_ON_GROUND_ITEM", 16 if r.random() < 0.9 else r.randrange(48), item, (ix, iy))
            elif roll < 0.85:
                spell = r.choice([29, 36, 38, 40])
                if r.random() < 0.85:
                    s.runes(k, spell)
                coord = r.choice([(117, 650), (124, 652), (118, 655), (128, 658), (123, 650), (120, 652), (x, y)])
                s.spell(k, r.choice(["CAST_ON_SCENERY", "CAST_ON_SCENERY", "CAST_ON_BOUNDARY"]), spell, 0, coord)
            elif roll < 0.93:
                px, py = r.choice(s.spots)
                s.say(f"place {k} {px + r.choice([0, 3, 7])} {py}")
            else:
                s.native(0.3)
            s.ticks(4)


def orbs(s, conf):
    """The orb spells at their obelisks and at each other's, with and without the orb and the runes."""
    r = s.r
    for _ in range(3):
        s.start(conf, "obelisks", players=4, populate=1, block=r.choice([0.0, 0.0, 0.3]))
        for k in range(4):
            if r.random() < 0.8:
                s.rich(k)
            else:
                s.magic(k, r.choice([1, 55, 59, 65]))
        s.say("dump")
        for _ in range(40):
            k = r.randrange(4)
            s.ready(k)
            spell = r.choice([29, 36, 38, 40])
            if r.random() < 0.85:
                s.runes(k, spell)
            x, y = OBELISKS[k] if r.random() < 0.85 else r.choice(OBELISKS)
            if r.random() < 0.1:
                x += 1
            s.spell(k, "CAST_ON_SCENERY", spell if r.random() < 0.9 else r.randrange(48), 0, (x, y))
            s.ticks(2)


def arm(s, k, kind=None):
    """A shooter's kit: a bow or crossbow with ammunition that fits or does not, or a thrown weapon."""
    r = s.r
    kind = kind or r.choice(["bow", "bow", "thrown", "none"])
    s.say(f"stat {k} 4 {r.choice([1, 40, 99])} 99")
    if kind == "bow":
        bow = r.choice(BOWS)
        s.wear(k, bow, slot=4)
        ammo = r.choice(ARROWS + BOLTS)
        if r.random() < 0.9:
            if r.random() < 0.6:
                fits = [a for a in ARROWS + BOLTS if (a in BOLTS) == (bow in (60, 59, 1453))]
                ammo = r.choice(fits[-6:])
            amount = r.choice([1, 3, 50, 50, 200])
            if s.tab:
                s.say(f"eq {k} 12 {ammo} {amount}")
            else:
                s.give(k, ammo, amount)
                if r.random() < 0.3:
                    s.give(k, r.choice(ARROWS + BOLTS), 2)
    elif kind == "thrown":
        thrown = r.choice(THROWN)
        s.wear(k, thrown, slot=4, amount=r.choice([1, 2, 30, 30, 100]))
    if r.random() < 0.25:
        s.wear(k, r.choice([1524, 1319]), slot=r.choice([8, 9]))


def ranged(s, conf, rounds):
    """Every bow, crossbow and thrown weapon with every ammunition at NPCs and players: out of ammunition, out of
    reach, in fights, at protected and at moving targets."""
    r = s.r
    for _ in range(rounds):
        place = r.choice(["wild", "wild", "wild", "safe", "deep"])
        s.start(conf, place, players=r.randint(3, 6), block=r.choice([0.0, 0.05]))
        for _ in range(r.randint(3, 6)):
            s.npc(r.choice(NPCS))
        for k in range(s.n):
            arm(s, k)
            if r.random() < 0.06:
                s.say(f"pray {k} 13 1")
        s.say("dump")
        for _ in range(r.randint(30, 55)):
            k = r.randrange(s.n)
            roll = r.random()
            if roll < 0.35:
                s.say(f"in {k} TargetMob NPC_ATTACK {s.index(len(s.npcs))}")
            elif roll < 0.65:
                target = s.other(k) if r.random() < 0.92 else s.index(0)
                s.say(f"in {k} TargetMob PLAYER_ATTACK {target}")
            elif roll < 0.72:
                x, y = r.choice(s.spots if r.random() < 0.7 else PLACES[r.choice(list(PLACES))])
                s.say(f"place {k} {x + r.choice([0, 0, 5, -8, 12])} {y + r.choice([0, 0, 4])}")
            elif roll < 0.735:
                target = f"n{r.randrange(len(s.npcs))}" if r.random() < 0.5 else f"p{s.other(k)}"
                s.say(f"fight p{k} {target}")
            elif roll < 0.81:
                s.say(f"stat {k} 3 {r.choice([1, 2, 5, 40])} 99")
            elif roll < 0.85:
                s.say(f"npcset {r.randrange(len(s.npcs))} level 3 {r.choice([1, 2, 5])}")
            elif roll < 0.89:
                s.say(f"set {k} ranaway {r.choice([0, -1, -10])}")
            elif roll < 0.92:
                s.say(f"pray {k} 13 {r.choice([0, 0, 0, 1])}")
            elif roll < 0.95:
                s.say(f"set {k} loggedin {r.choice([0, 1, 1])}")
            elif roll < 0.98:
                ammo = r.choice(ARROWS + BOLTS)
                if s.tab:
                    s.say(f"eq {k} 12 {ammo} {r.choice([1, 5])}")
                else:
                    s.give(k, ammo, r.choice([1, 5]))
            else:
                s.native(0.3)
            s.ticks(6)
        s.say("tick 8")


def pairings(s, conf):
    """Each bow and crossbow with each ammunition, and each thrown weapon, at an NPC and at a player."""
    r = s.r
    kinds = [(bow, ammo) for bow in BOWS for ammo in ARROWS + BOLTS] + [(thrown, None) for thrown in THROWN]
    r.shuffle(kinds)
    for at in range(0, len(kinds), 4):
        s.start(conf, "wild", players=5, block=0.0)
        s.npc(r.choice([19, 11, 46, 196, 202]), near=4)
        for k, (weapon, ammo) in enumerate(kinds[at:at + 4]):
            s.say(f"stat {k} 4 {r.choice([1, 60, 99])} 99")
            amount = r.choice([1, 2, 4])
            if ammo is None:
                s.wear(k, weapon, slot=4, amount=amount)
            else:
                s.wear(k, weapon, slot=4)
                if s.tab:
                    s.say(f"eq {k} 12 {ammo} {amount}")
                else:
                    s.give(k, ammo, amount)
        s.say("dump")
        for k in range(len(kinds[at:at + 4])):
            if r.random() < 0.5:
                s.say(f"in {k} TargetMob NPC_ATTACK 0")
            else:
                s.say(f"in {k} TargetMob PLAYER_ATTACK 4")
        s.say("tick 14")


def pack(s, k, worn=True):
    """What a player dies with: none, one, three, four or many items, stacks and notes among them, some worn."""
    r = s.r
    for _ in range(r.choice([0, 1, 2, 3, 3, 4, 4, 5, 8, 14, 30])):
        item = r.choice(CARRIED)
        noted = 1 if r.random() < 0.1 else 0
        amount = r.choice([1, 2, 5, 1000]) if item in STACKS or noted else 1
        if worn and r.random() < 0.2 and not noted:
            s.wear(k, item, amount=amount)
        else:
            s.give(k, item, amount, noted)
    if worn and s.tab and r.random() < 0.4:
        s.say(f"eq {k} 12 {r.choice([638, 190, 11])} {r.choice([1, 40])}")
    for _ in range(r.randint(0, 2)):
        s.say(f"bank {k} {r.choice([698, 699, 700, 701, 10])} 1")


def deaths(s, conf, rounds):
    """Players killed by NPCs, by players and by nothing: skulled and not, with Protect Items, as iron men, with
    gauntlets to return, poisoned, in fights, in parties of the dead and on tutorial island."""
    r = s.r
    for _ in range(rounds):
        place = r.choice(["wild", "wild", "wild", "safe", "deep", "tutorial"])
        s.start(conf, place, players=r.randint(3, 6))
        for _ in range(r.randint(2, 4)):
            s.npc(r.choice(NPCS + [822, 822] if place == "tutorial" else NPCS))
        for k in range(s.n):
            pack(s, k)
            if r.random() < 0.35:
                s.say(f"set {k} skull {r.choice([1200000, 60000])}")
            if r.random() < 0.3:
                s.say(f"pray {k} 8 1")
            if r.random() < 0.3:
                s.say(f"set {k} iron {r.choice([1, 2, 3, 3, 4])}")
            if r.random() < 0.3:
                s.say(f"quest {k} 23 -1")
            if r.random() < 0.4:
                s.say(f"cache {k} famcrest_gauntlets {r.choice(['i 0', 'i 1', 'i 2', 'i 3', 'i 7', 'i -1', 'b 1'])}")
            if r.random() < 0.1:
                s.say(f"set {k} group {r.choice([0, 1, 2, 10])}")
            if r.random() < 0.1:
                s.say(f"cache {k} death_location_x {r.choice(['i 130', 's 131', 'b 1'])}")
                if r.random() < 0.7:
                    s.say(f"cache {k} death_location_y i 640")
            if r.random() < 0.3:
                s.say(f"set {k} killtype {r.choice([0, 1, 2])}")
            for skill in range(7):
                if r.random() < 0.4:
                    s.say(f"stat {k} {skill} {r.randint(0, 50)} {r.choice([50, 99])}")
        s.say("dump")
        for _ in range(r.randint(8, 16)):
            k = r.randrange(s.n)
            roll = r.random()
            if roll < 0.2:
                s.say(f"kill p{k} n{r.randrange(len(s.npcs))}")
            elif roll < 0.55:
                s.say(f"kill p{k} p{s.other(k)}")
            elif roll < 0.65:
                s.say(f"kill p{k} -")
            elif roll < 0.75:
                target = f"n{r.randrange(len(s.npcs))}" if r.random() < 0.5 else f"p{s.other(k)}"
                s.say(f"fight p{k} {target}")
            elif roll < 0.8:
                s.say(f"set {k} loggedin {r.choice([0, 1])}")
            elif roll < 0.9:
                pack(s, k)
            else:
                x, y = r.choice(PLACES[r.choice(["wild", "deep", "safe", "tutorial"])])
                s.say(f"place {k} {x} {y}")
            s.ticks(7)
        s.say("tick 8")


def duel_deaths(s, conf, rounds, worn):
    """Deaths in a duel: the stake to the opponent, carried, short or gone, and the rest kept; `worn` has stakes and
    other items worn too."""
    r = s.r
    for _ in range(rounds):
        s.start(conf, r.choice(["safe", "wild"]), players=4)
        for k in range(s.n):
            pack(s, k, worn)
            if r.random() < 0.3:
                s.say(f"set {k} skull 1200000")
        for a, b in ((0, 1), (2, 3)):
            options = r.choice(["0000", "0100", "1111"])
            s.say(f"duel {a} {b} 1 {options}")
            if r.random() < 0.85:
                s.say(f"duel {b} {a} 1 {options}")
            for k in (a, b):
                for _ in range(r.randint(0, 4)):
                    item = r.choice(CARRIED)
                    amount = r.choice([1, 2, 5, 1000]) if item in STACKS else 1
                    s.say(f"stake {k} {item} {amount} 0")
                    if r.random() < 0.8:
                        s.give(k, item, amount * r.choice([1, 1, 2]))
                    elif worn and r.random() < 0.5:
                        s.wear(k, item, amount=amount)
        s.say("dump")
        if r.random() < 0.5:
            s.say("fight p0 p1")
            s.ticks(3)
        order = [0, 1, 2, 3]
        r.shuffle(order)
        for k in order[:3]:
            by = k ^ 1
            s.say(f"kill p{k} {r.choice([f'p{by}', f'p{by}', '-', 'n0' if s.npcs else '-'])}")
            s.ticks(7)
        s.say("tick 8")


def batches(s, conf):
    """A plugin's batch: begun, counted on and off its tile, stopped, with and without its bar."""
    r = s.r
    for _ in range(6):
        s.start(conf, "safe", players=3)
        for k in range(3):
            s.say(f"batch {k} new")
        for _ in range(40):
            k = r.randrange(3)
            roll = r.random()
            if roll < 0.15:
                s.say(f"batch {k} new")
                s.say(f"batch {k} init {r.choice([0, 1, 2, 3, 5, 28])}")
                if r.random() < 0.8:
                    s.say(f"batch {k} start")
            elif roll < 0.7:
                s.say(f"batch {k} update")
            elif roll < 0.76:
                s.say(f"batch {k} stop")
            elif roll < 0.82:
                x, y = r.choice(s.spots)
                s.say(f"batch {k} loc {x} {y}")
            elif roll < 0.9:
                x, y = s.spots[k]
                s.say(f"place {k} {x + r.choice([0, 0, 1, -1, 2])} {y + r.choice([0, 1, -1])}")
            else:
                s.say(f"batch {k} op {r.randint(0, 1)}")
            s.ticks(2)
        s.say("tick 5")


def cast_at(s, k, op, spell, target, ticks=3, coord=None):
    s.say(f"set {k} lastcast -100000")
    s.spell(k, op, spell, target, coord)
    s.say(f"tick {ticks}")


def magic_cases(s, conf):
    """The cases a draw seldom reaches, each set up outright."""
    r = s.r
    # Charge where its own object stands; the god spells in the arena to the hundredth cast and outside it; the
    # curses on one already cursed; Kolodion in his arena.
    s.start(conf, "arena", players=3, block=0.0)
    s.npc(713, near=0, by=(0, 0))
    s.npc(11, near=1, by=(0, 0))
    s.say("npcset 1 level 3 5000")
    for k in range(3):
        s.rich(k)
        s.say(f"stat {k} 3 99 99")
        for staff in (1217, 1218, 1216):
            s.say(f"inv {k} {staff} 1 0 {0 if s.tab else 1}")
    if s.tab:
        s.say("eq 0 4 1217 1")
        s.say("eq 1 4 1218 1")
        s.say("eq 2 4 1216 1")
    s.say("dump")
    cast_at(s, 0, "CAST_ON_SELF", 47, 0, 1)
    cast_at(s, 0, "CAST_ON_SELF", 47, 0, 3)
    cast_at(s, 0, "CAST_ON_LAND", 47, 0, 3)
    s.say("cache 0 Claws+of+Guthix_casts i 98")
    s.say("cache 1 Saradomin+strike_casts i 98")
    s.say("cache 2 Flames+of+Zamorak_casts i 98")
    for _ in range(3):
        cast_at(s, 0, "CAST_ON_NPC", 33, 1)
        cast_at(s, 1, "CAST_ON_NPC", 34, 1)
        cast_at(s, 2, "CAST_ON_NPC", 35, 1)
    for k, spell in ((0, 33), (1, 34), (2, 35)):
        cast_at(s, k, "PLAYER_CAST_PVP", spell, (k + 1) % 3)
        cast_at(s, k, "PLAYER_CAST_PVP", spell, (k + 1) % 3)
        cast_at(s, k, "CAST_ON_NPC", spell, 0)
    for spell in (1, 5, 9, 41, 44, 46, 1, 5, 9):
        cast_at(s, 0, "CAST_ON_NPC", spell, 1)
        cast_at(s, 1, "PLAYER_CAST_PVP", spell, 2)
    for k in range(3):
        x, y = SAFE[k]
        s.say(f"place {k} {x} {y}")
    s.say("npc 11 123 651 0")
    s.say("npcset 2 level 3 5000")
    for k, spell in ((0, 33), (1, 34), (2, 35)):
        cast_at(s, k, "CAST_ON_NPC", spell, 2)
        cast_at(s, k, "CAST_ON_SELF", 47, 0)
    # Salarin's strikes, Iban's staff and its charges, the magic cape, the chaos gauntlets' bolts, Crumble Undead.
    s.start(conf, "wild", players=3, block=0.0)
    s.npc(567, near=0, by=(0, 0))
    s.npc(11, near=1, by=(0, 0))
    s.npc(46, near=2, by=(0, 0))
    s.say("npcset 0 level 3 5000")
    s.say("npcset 1 level 3 5000")
    s.say("npcset 2 level 3 5000")
    for k in range(3):
        s.rich(k)
    s.say("dump")
    s.say("tick 3")
    plain = s.out[-1 - [line.startswith("native ") for line in reversed(s.out)].index(True)]
    s.say(plain + " pass:SPELL_NPC")
    for spell in (0, 2, 4, 6, 8, 0, 2, 4, 6):
        cast_at(s, 0, "CAST_ON_NPC", spell, 0)
    s.say("npcset 0 level 3 13")
    cast_at(s, 0, "CAST_ON_NPC", 6, 0, 5)
    s.say(plain)
    s.say("quest 1 41 -1")
    s.wear(1, 1000, slot=4)
    cast_at(s, 1, "CAST_ON_NPC", 25, 1)
    s.say("cache 1 Iban+blast_casts i 2")
    for _ in range(4):
        cast_at(s, 1, "CAST_ON_NPC", 25, 1)
    s.wear(2, 1382, slot=8)
    s.wear(2, 701, slot=9)
    s.say("cache 2 famcrest_gauntlets i 2")
    for _ in range(45):
        cast_at(s, 2, "CAST_ON_NPC", r.choice([8, 11, 14, 17, 19, 0, 32]), 2, 2)
    # Telekinetic Grab's refusals, each at its place.
    grabs = [
        ((495, 1410), 10, "-", 0), ((490, 3520), 10, "-", 0), ((122, 650), 1039, "-", 0), ((358, 3626), 10, "-", 0),
        ((100, 1430), 10, "-", 0), ((122, 650), 10, 3, 4), ((122, 650), 517, 3, 0), ((122, 650), 77, 3, 0),
        ((122, 650), 77, "-", 0), ((122, 650), 1264, "-", 0), ((122, 650), 1093, "-", 0), ((122, 650), 980, "-", 0),
    ]
    for (x, y), item, owner, iron in grabs:
        s.start(conf, "safe", players=4, block=0.0)
        s.say(f"watch {x} {y}")
        for k in range(3):
            s.say(f"place {k} {x + 1} {y + k}")
            s.rich(k)
        s.say("set 1 iron 1")
        s.say("cache 2 cert_optout b 1")
        if iron:
            s.say(f"set 3 iron {iron}")
        for _ in range(3):
            s.say(f"drop {item} 1 0 {x} {y} {owner}")
        s.say("dump")
        for k in range(3):
            cast_at(s, k, "CAST_ON_GROUND_ITEM", 16, item, 4, (x, y))
    # A player's kill in the wilderness, grabbed at by an iron man and by another.
    s.start(conf, "wild", players=4, block=0.0)
    for k in range(4):
        s.rich(k)
    s.say("set 2 iron 1")
    s.say("set 1 skull 1200000")
    s.give(1, 77)
    s.give(1, 400)
    s.say("dump")
    s.say("kill p1 p0")
    s.say("tick 2")
    x, y = WILD[1]
    cast_at(s, 2, "CAST_ON_GROUND_ITEM", 16, 77, 4, (x, y))
    cast_at(s, 3, "CAST_ON_GROUND_ITEM", 16, 400, 4, (x, y))
    cast_at(s, 0, "CAST_ON_GROUND_ITEM", 16, 77, 4, (x, y))
    # Superheat under the smithing cape, coal by the heap.
    s.start(conf, "safe", players=2, block=0.0)
    for k in range(2):
        s.rich(k)
        s.say(f"stat {k} 13 99 99")
        s.wear(k, 1383, slot=8)
        for _ in range(8):
            s.give(k, r.choice([151, 153, 154]))
        for _ in range(16):
            s.give(k, 155)
    s.say("dump")
    for _ in range(30):
        k = r.randrange(2)
        s.give(k, 151)
        for _ in range(4):
            s.give(k, 155)
        cast_at(s, k, "CAST_ON_INVENTORY_ITEM", 21, r.choice([13, 14, 15, 16, 18, 20]), 1)


def shots(s, k, kind, target, count, ticks=4):
    for _ in range(count):
        s.say(f"in {k} TargetMob {kind} {target}")
        s.say(f"tick {ticks}")


def ranged_cases(s, conf):
    """The ranged cape's second arrow, the ring of avarice with room and without, poisoned ammunition at an NPC and
    at a player, arrows on a crossbow and bolts on a bow."""
    r = s.r
    s.start(conf, "wild", players=5, block=0.0)
    s.npc(11, near=4, by=(0, 0))
    s.say("npcset 0 level 3 30000")
    s.say("stat 4 3 99 99")
    s.say("stat 4 4 99 99")
    kits = [(188, 11), (60, 190), (1454, 1450), (1453, 1452)]
    for k, (bow, ammo) in enumerate(kits):
        s.say(f"stat {k} 4 99 99")
        s.wear(k, bow, slot=4)
        if s.tab:
            s.say(f"eq {k} 12 {ammo} 500")
        else:
            s.give(k, ammo, 500)
    s.wear(0, 1524, slot=8)
    s.wear(1, 1319, slot=9)
    s.wear(2, 1319, slot=9)
    for _ in range(29):
        s.give(2, 1)
    s.wear(3, 1524, slot=8)
    s.say("dump")
    s.say("tick 3")
    for k in range(4):
        s.say(f"in {k} TargetMob NPC_ATTACK 0")
    s.say("tick 150")
    for k in range(4):
        s.say(f"in {k} TargetMob PLAYER_ATTACK 4")
    s.say("tick 60")
    # Thrown weapons, poisoned and not, with the ring.
    s.start(conf, "wild", players=5, block=0.0)
    s.npc(11, near=4, by=(0, 0))
    s.say("npcset 0 level 3 30000")
    s.say("stat 4 3 99 99")
    s.say("stat 4 4 99 99")
    for k, thrown in enumerate([1122, 1135, 1075, 1013]):
        s.say(f"stat {k} 4 99 99")
        s.wear(k, thrown, slot=4, amount=400)
    s.wear(1, 1319, slot=9)
    s.wear(2, 1319, slot=9)
    s.say("dump")
    s.say("tick 3")
    for k in range(4):
        s.say(f"in {k} TargetMob NPC_ATTACK 0")
    s.say("tick 200")
    for k in range(4):
        s.say(f"in {k} TargetMob PLAYER_ATTACK 4")
    s.say("tick 40")
    # The wrong ammunition for the weapon.
    s.start(conf, "wild", players=5, block=0.0)
    s.npc(11, near=4, by=(0, 0))
    for k, (bow, ammo) in enumerate([(60, 11), (188, 190), (188, 1450), (60, 1451)]):
        s.wear(k, bow, slot=4)
        if s.tab:
            s.say(f"eq {k} 12 {ammo} 5")
        else:
            s.give(k, ammo, 5)
    s.say("dump")
    s.say("tick 3")
    for k in range(4):
        s.say(f"in {k} TargetMob NPC_ATTACK 0")
    s.say("tick 8")


def smoke(s):
    s.start("uranium", "wild", players=3, block=0.0)
    s.npc(19, near=0, by=(0, 0))
    s.magic(0, 99)
    s.runes(0, 0)
    s.runes(0, 0)
    s.spell(0, "CAST_ON_NPC", 0, 0)
    s.say("tick 4")
    s.say("set 0 lastcast -100000")
    s.spell(0, "PLAYER_CAST_PVP", 0, 1)
    s.say("tick 4")
    s.say("inv 1 189 1 0 1")
    s.say("inv 1 11 5 0 0")
    s.say("in 1 TargetMob PLAYER_ATTACK 2")
    s.say("tick 8")
    s.say("inv 2 1 1 0 0")
    s.say("inv 2 10 50 0 0")
    s.say("kill p2 p1")
    s.say("tick 8")
    s.say("kill p0 n0")
    s.say("tick 8")


def scripts():
    yield "magic-smoke", lambda s: smoke(s)
    for conf in ("uranium", "cabbage", "retro"):
        yield f"magic-self-{conf}", lambda s, c=conf: self_casts(s, c, 10)
        yield f"magic-items-{conf}", lambda s, c=conf: item_casts(s, c, 10)
        yield f"magic-mobs-{conf}", lambda s, c=conf: mob_casts(s, c, 14)
        yield f"magic-ground-{conf}", lambda s, c=conf: ground_casts(s, c, 8)
        yield f"ranged-shots-{conf}", lambda s, c=conf: ranged(s, c, 14)
        yield f"death-kills-{conf}", lambda s, c=conf: deaths(s, c, 16)
    for conf in ("uranium", "cabbage"):
        yield f"magic-cases-{conf}", lambda s, c=conf: magic_cases(s, c)
        yield f"ranged-cases-{conf}", lambda s, c=conf: ranged_cases(s, c)
        yield f"batch-{conf}", lambda s, c=conf: batches(s, c)
        yield f"magic-orbs-{conf}", lambda s, c=conf: orbs(s, c)
        yield f"ranged-pairings-{conf}", lambda s, c=conf: pairings(s, c)
        yield f"death-duels-{conf}", lambda s, c=conf: duel_deaths(s, c, 14, False)
        yield f"death-duels-worn-{conf}", lambda s, c=conf: duel_deaths(s, c, 12, True)
    yield "death-kills-feed", lambda s: deaths(s, "feed", 8)


def main():
    directory, data_root = sys.argv[1], sys.argv[2]
    spells = spell_defs(data_root)
    for name, write in scripts():
        s = Script(name, spells)
        write(s)
        with open(f"{directory}/{name}.script", "w") as f:
            f.write("\n".join(s.out) + "\n")
        print(name, len(s.out))


if __name__ == "__main__":
    main()

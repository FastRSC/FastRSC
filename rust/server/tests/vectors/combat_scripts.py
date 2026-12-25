#!/usr/bin/env python3
"""Writes the combat scripts CombatVectors.java and tests/combat.rs run: `combat_scripts.py <directory>`."""
import random
import sys

SCRIPTED = [232, 196, 477, 293, 716, 718, 567, 343, 498, 66, 473, 292, 656, 421, 776, 201, 202, 203, 291]
ATTACKABLE = [0, 3, 4, 5, 6, 8, 11, 19, 21, 22, 23, 25, 29, 34, 35, 37, 40, 41, 43, 45, 46, 47, 50, 52, 53, 57, 60, 61,
              62, 63, 64, 65, 67, 68, 70, 74, 76, 78, 80, 86, 89, 93, 94, 99, 100, 102, 104, 114, 127, 135, 137, 158,
              184, 190, 195, 199, 200, 204, 237, 262, 263, 270, 271, 290, 294, 298, 299, 312, 344, 407, 409, 555, 584]
WEAPONS = [0, 66, 75, 93, 423, 593, 594, 52]
ARMOUR = [4, 15, 112, 401, 402, 404, 420]
POISONED = [559, 560, 563]
CABBAGE = "rsccabbage.conf"
URANIUM = "uranium.conf"


class Script:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.lines = []

    def add(self, *parts):
        self.lines.append(" ".join(str(p) for p in parts))

    def world(self, conf, *overrides):
        self.add("world", conf, 0, *overrides)

    def player(self, k, x, y, levels=None, hits=None):
        self.add("player", k, x, y)
        self.add("ip", f"p{k}", f"10.0.0.{k}")
        for skill in range(7):
            level = levels if levels is not None else self.r.choice([1, 5, 20, 40, 60, 99])
            if skill == 3:
                level = hits if hits is not None else max(level, 10)
            self.add("stat", f"p{k}", skill, level, level, level * level * 40)

    def gear(self, k, weapon=True, armour=True):
        if weapon and self.r.random() < 0.8:
            self.add("wear", f"p{k}", self.r.choice(WEAPONS))
        if armour:
            for item in self.r.sample(ARMOUR, self.r.randint(0, 3)):
                self.add("wear", f"p{k}", item)

    def write(self, directory, name):
        with open(f"{directory}/{name}.script", "w") as f:
            f.write("\n".join(self.lines) + "\n")


def formulas(conf, seed, *overrides):
    s = Script(seed)
    ids = SCRIPTED + ATTACKABLE
    for batch in range(6):
        s.world(conf, *overrides)
        for k in range(4):
            s.player(k, 120 + k, 650)
            s.gear(k)
            s.add("style", f"p{k}", s.r.randint(0, 3))
            for prayer in s.r.sample(range(14), s.r.randint(0, 4)):
                s.add("pray", f"p{k}", prayer, 1)
        npcs = s.r.sample(ids, 12)
        for i, npc in enumerate(npcs):
            s.add("npc", npc, 130 + 2 * i, 650, 0)
            s.add("retreats", f"n{i}")
        for k in range(4):
            for i in range(len(npcs)):
                s.add("melee", f"p{k}", f"n{i}", 30)
                s.add("melee", f"n{i}", f"p{k}", 30)
                bow, arrow = s.r.choice([(188, 11), (189, 11), (59, 190), (60, 11), (648, 638), (656, 723), (188, 646)])
                s.add("ranged", f"p{k}", bow, arrow, f"n{i}", s.r.randint(0, 1), 20)
            for other in range(4):
                if other != k:
                    s.add("melee", f"p{k}", f"p{other}", 20)
                    s.add("ranged", f"p{k}", 188, 11, f"p{other}", 0, 10)
    return s


def fights(conf, seed, *overrides):
    s = Script(seed)
    ids = SCRIPTED + s.r.sample(ATTACKABLE, 22)
    for npc in ids:
        for npc_first in (False, True):
            s.world(conf, *overrides)
            strong = s.r.random() < 0.7
            s.player(0, 120, 650, 70 if strong else None, 80 if strong else None)
            s.player(1, 121, 651, 50)
            s.gear(0)
            s.add("style", "p0", s.r.randint(0, 3))
            if s.r.random() < 0.3:
                s.add("pray", "p0", s.r.choice([8, 12, 13, 1, 4]), 1)
            if s.r.random() < 0.3:
                s.add("wear", "p0", 1314)
                s.add("cacheint", "p0", "ringofrecoil", s.r.randint(0, 39))
            if s.r.random() < 0.3:
                s.add("wear", "p0", 1317)
            if conf == CABBAGE and s.r.random() < 0.5:
                s.add("wear", "p0", s.r.choice(POISONED + [1374, 1381, 1519]))
            s.add("npc", npc, 120, 651, 2)
            if s.r.random() < 0.5:
                s.add("dmg", "n0", s.r.choice("mrg"), 501, s.r.randint(1, 40))
            if s.r.random() < 0.3:
                s.add("dmg", "n0", s.r.choice("mrg"), 9000 + s.r.randint(0, 5), s.r.randint(1, 40))
            if npc_first:
                s.add("fight", "n0", "p0")
            else:
                s.add("fight", "p0", "n0")
            s.add("tick", s.r.choice([25, 40, 60]), 1)
            s.add("ground")
            s.add("events")
            if s.r.random() < 0.5:
                s.add("fight", "p1", "n0")
                s.add("tick", 12, 1)
    return s


def players(conf, seed, *overrides):
    s = Script(seed)
    for case in range(24):
        s.world(conf, *overrides)
        wild = s.r.random() < 0.6
        y = 300 if wild else 650
        s.player(0, 120, y, s.r.choice([30, 60, 90]), s.r.choice([20, 50, 90]))
        s.player(1, 121, y, s.r.choice([30, 60, 90]), s.r.choice([20, 50, 90]))
        s.player(2, 124, y, 40)
        for k in (0, 1):
            s.gear(k)
            s.add("style", f"p{k}", s.r.randint(0, 3))
            if s.r.random() < 0.4:
                s.add("wear", f"p{k}", 1314)
            if s.r.random() < 0.4:
                s.add("wear", f"p{k}", 1317)
            if conf == CABBAGE and s.r.random() < 0.4:
                s.add("wear", f"p{k}", s.r.choice(POISONED))
        kind = case % 4
        if kind == 0:
            s.add("fight", "p0", "p1")
            s.add("tick", 40)
        elif kind == 1:
            s.add("duel", "p0", "p1")
            s.add("tick", 40)
        elif kind == 2:
            s.add("skull", "p0", "p1")
            s.add("skull", "p1", "p0")
            s.add("fire", "p2", "p0", s.r.randint(0, 30), s.r.choice([1, 2, 5]), 1)
            s.add("tick", 3)
            s.add("fire", "p2", "p1", 200, 2, 0)
            s.add("fire", "p2", "p1", 3, 2, 0)
            s.add("tick", 3)
            s.add("unskull", "p0")
            s.add("tick", 2)
        else:
            s.add("pdmg", "p0", 5)
            s.add("pdmg", "p0", 500)
            s.add("fight", "p1", "p2")
            s.add("tick", 6)
            s.add("reset", "p1")
            s.add("tick", 3)
        s.add("events")
    return s


def poison(conf, seed, *overrides):
    s = Script(seed)
    for case in range(6):
        s.world(conf, *overrides)
        s.player(0, 120, 650, 50, 60)
        s.player(1, 121, 650, 50, 12)
        s.add("npc", 19, 123, 650, 0)
        s.add("npc", s.r.choice([292, 656, 421, 776]), 120, 651, 1)
        s.add("npc", 195, 125, 650, 0)
        s.add("psn", "p0", s.r.choice([10, 38, 60, 100]))
        s.add("psn", "p1", s.r.choice([38, 60, 200]))
        s.add("psn", "n0", s.r.choice([20, 60]))
        s.add("psn", "n2", s.r.choice([20, 60, 120]))
        if case % 2:
            s.add("psn", "p0", 22)
            s.add("cacheint", "p0", "antidote_protect", 1)
        s.add("fight", "n1", "p0")
        s.add("tick", 140, 1)
        s.add("cure", "p0")
        s.add("kill", "n2", "-")
        s.add("tick", 40)
        s.add("events")
    return s


def breath(conf, seed, *overrides):
    s = Script(seed)
    dragons = [196, 201, 202, 203, 291, 477]
    for case in range(36):
        s.world(conf, *overrides)
        s.player(0, 120, 650, s.r.choice([40, 70, 99]), s.r.choice([40, 80, 99]))
        s.player(1, 122, 652, 60, 70)
        dragon = dragons[case % 6]
        if case % 3 != 0:
            s.add("wear", "p0", 420)
        if conf == CABBAGE and case % 4 == 1:
            for item in s.r.sample([1368, 1537, 1427, 1428, 1426], s.r.randint(1, 3)):
                s.add("wear", "p0", item)
        s.add("npc", dragon, 121, 650, 1)
        for _ in range(6):
            s.add("breath", "p0", "n0")
        s.add("breath", "p1", "n0")
        s.add("rng")
        if case % 2:
            s.add("fight", "p0", "n0")
        else:
            s.add("fight", "n0", "p0")
        s.add("tick", 30, 1)
        s.add("nrange", "n0", "p1")
        s.add("tick", 14, 1)
    return s


def projectiles(conf, seed, *overrides):
    s = Script(seed)
    for case in range(30):
        s.world(conf, *overrides)
        s.player(0, 120, 650, 60, 60)
        s.player(1, 121, 651, 60, 60)
        s.player(2, 140, 650, 60, 20)
        npc = s.r.choice(ATTACKABLE + SCRIPTED)
        s.add("npc", npc, 120, 651, 1)
        s.add("npc", s.r.choice(ATTACKABLE), 123, 650, 3)
        if case % 3 == 0:
            s.add("fight", "p0", "n0")
            s.add("tick", 2, 1)
        for _ in range(s.r.randint(1, 4)):
            caster = s.r.choice(["p1", "p2", "n1"])
            target = s.r.choice(["n0", "n1", "p0", "p2"])
            if caster != target:
                s.add("fire", caster, target, s.r.choice([0, 1, 3, 8, 30, 300]), s.r.choice([1, 2, 4, 5]),
                      s.r.randint(0, 1))
            s.add("tick", s.r.randint(1, 3), 1)
        s.add("nrange", "n1", s.r.choice(["p0", "p1", "p2"]))
        if case % 4 == 0:
            s.add("pray", "p0", 13, 1)
            s.add("pray", "p1", 13, 1)
        s.add("tick", 16, 1)
        s.add("ndmg", "n0", 3)
        s.add("ndmg", "n0", 9999)
        s.add("tick", 2)
        s.add("ground")
        s.add("events")
    return s


def experience(conf, seed, *overrides):
    s = Script(seed)
    for case in range(40):
        extra = []
        if case % 2:
            extra += ["want_party_xp_share=true",
                      "party_share_size_algorithm=" + s.r.choice(["linear", "exponential", "other"]),
                      "party_share_distance_algorithm=" + s.r.choice(["linear", "exponential", "other"]),
                      "party_share_infinite_range=" + s.r.choice(["true", "false"]),
                      "party_share_with_same_ip=" + s.r.choice(["true", "false"]),
                      "party_iron_man_can_share=" + s.r.choice(["true", "false"]),
                      "party_max_size_for_additional_xp=" + str(s.r.randint(1, 5)),
                      "party_additional_xp_percent_per_player=" + s.r.choice(["0.06", "0.5", "0.013"]),
                      "party_distance_percent_decrease=" + s.r.choice(["0.07", "0.2", "0.9"]),
                      "party_save_xp_for_skiller_percent=" + s.r.choice(["0.4", "0", "0.95"])]
        if case % 5 == 0:
            extra += ["want_experience_cap=" + s.r.choice(["true", "false"])]
        if case % 7 == 3:
            extra += ["want_fatigue=" + s.r.choice(["true", "false"])]
        if case % 11 == 5:
            extra += ["want_openpk_points=true"]
        s.world(conf, *overrides, *extra)
        count = s.r.randint(2, 5)
        for k in range(count):
            wild = s.r.random() < 0.2
            s.player(k, 120 + s.r.randint(0, 25), (300 if wild else 650) + s.r.randint(0, 25), s.r.choice([1, 30, 98]))
            if s.r.random() < 0.2:
                s.add("ip", f"p{k}", "10.0.0.0")
            if s.r.random() < 0.2:
                s.add("iron", f"p{k}", s.r.randint(1, 4))
            if s.r.random() < 0.15:
                s.add("fatigue", f"p{k}", s.r.choice([149000, 150000, 140000]))
            if s.r.random() < 0.1:
                s.add("cache", f"p{k}", "freezexp", 1)
            if s.r.random() < 0.1:
                s.add("cache", f"p{k}", "onexp_mode", 1)
            if conf == CABBAGE and s.r.random() < 0.4:
                s.add("wear", f"p{k}", 1511)
        if case % 2:
            s.add("party", *[f"p{k}" for k in range(count) if s.r.random() < 0.85])
        if case % 6 == 0:
            s.add("skull", "p0", "p1")
        for _ in range(14):
            k = s.r.randrange(count)
            kind = s.r.randrange(8)
            skill = s.r.choice([0, 1, 2, 3, 4, 5, 6, 7, 10, 12, 13, 15, 16, 17])
            if kind == 0:
                edge = s.r.choice([2147483600, 2147483647, -100, -294967396, 4294967000, 4294967295, 56000000,
                                   9223372036854775000, 13034400, 83, 0])
                s.add("stat", f"p{k}", skill, s.r.choice([1, 50, 98, 99]), s.r.choice([1, 50, 98, 99]), edge)
            elif kind == 1:
                s.add("setxp", f"p{k}", skill, s.r.choice([0, 83, 400, 13034431, 56000000, 2147483647, 4294967295,
                                                           -5, 9000000000]))
            elif kind == 2:
                s.add("setlevel", f"p{k}", skill, s.r.choice([-3, 0, 1, 55, 120]), s.r.randint(0, 1))
            elif kind == 3:
                s.add("xpd", f"p{k}", s.r.choice([0, 7, 150, 4000, 600000000]), *s.r.choice(
                    [(1, 1, 1, 1), (0, 0, 3, 1), (3, 0, 0, 1), (0, 3, 0, 1), (0, 0, 0, 1)]), s.r.randint(0, 1))
            else:
                s.add("xp", f"p{k}", skill, s.r.choice([0, 1, 3, 25, 400, 9000, 250000, 30000000, 2000000000, -40]),
                      s.r.randint(0, 1), s.r.randint(0, 1) if kind == 4 else 0)
            s.add("rng")
        s.add("state")
        s.add("events")
    return s


def quest_experience(conf, seed, *overrides):
    s = Script(seed)
    for case in range(12):
        extra = []
        if case % 3 == 1:
            extra += ["want_fatigue=" + s.r.choice(["true", "false"])]
        if case % 4 == 2:
            extra += ["skilling_exp_rate=" + s.r.choice(["1.5", "5.0"]), "combat_exp_rate=" + s.r.choice(["2.0", "5.0"])]
        s.world(conf, *overrides, *extra)
        count = s.r.randint(1, 3)
        for k in range(count):
            wild = s.r.random() < 0.3
            s.player(k, 120 + s.r.randint(0, 25), (300 if wild else 650) + s.r.randint(0, 25), s.r.choice([1, 30, 98]))
            if s.r.random() < 0.5:
                s.add("cache", f"p{k}", "freezexp", 1)
            if s.r.random() < 0.3:
                s.add("cache", f"p{k}", "onexp_mode", 1)
            if s.r.random() < 0.2:
                s.add("fatigue", f"p{k}", s.r.choice([149000, 150000]))
        if case % 5 == 0 and count > 1:
            s.add("skull", "p0", "p1")
        for _ in range(8):
            k = s.r.randrange(count)
            skill = s.r.choice([0, 3, 5, 7, 10, 12, 13, 15, 16, 17])
            s.add("xpq", f"p{k}", skill, s.r.choice([0, 1, 3, 7, 25, 450, 7500, 130000, 2000000000, -40]),
                  s.r.randint(0, 1))
            s.add("rng")
        s.add("state")
        s.add("events")
    return s


def deaths(conf, seed, last, *overrides):
    s = Script(seed)
    cabbage = conf == CABBAGE
    per = 24
    for start in range(0, last + 1, per):
        extra = []
        roll = s.r.random()
        if roll < 0.12:
            extra += ["ranged_gives_xp_hit=true"]
        elif roll < 0.2:
            extra += ["only_regular_bones=true", "only_basic_runes=true"]
        elif roll < 0.28:
            extra += ["member_world=false"]
        elif roll < 0.34:
            extra += ["restrict_item_id=" + str(s.r.choice([300, 1000]))]
        elif roll < 0.4 and not cabbage:
            extra += ["npc_kill_logging=true", "npc_kill_messages=true", "valuable_drop_messages=true",
                      "valuable_drop_ratio=0", "valuable_drop_extras=true"]
        s.world(conf, *overrides, *extra)
        s.player(0, 110, 640, 60)
        s.player(1, 111, 640, 60)
        s.player(2, 112, 640, 60)
        s.player(3, 113, 640, 60)
        s.add("offline", 3)
        s.add("style", "p1", 1)
        s.add("style", "p2", 3)
        s.add("cache", "p0", "npc_kc_messages", 1)
        if s.r.random() < 0.5:
            s.add("quest", "p1", 42, -1)
        if cabbage:
            s.add("wear", "p1", 1318)
            s.add("wear", "p2", s.r.choice([1319, 1315]))
            if s.r.random() < 0.6:
                s.add("inv", "p2", 10, 5, 0)
            crown = s.r.choice([1513, 1514])
            s.add("wear", "p0", crown)
            s.add("cacheint", "p0", "herbalistcrown", s.r.randint(0, 4))
            s.add("cacheint", "p0", "occultcrown", s.r.randint(0, 4))
            if s.r.random() < 0.5:
                s.add("cacheint", "p0", "bone_conf", s.r.randint(0, 7))
                s.add("cacheint", "p0", "herb_conf", s.r.randint(0, 7))
            if s.r.random() < 0.5:
                s.add("cache", "p1", "want_unholy_symbol_drops", s.r.randint(0, 1))
        index = 0
        for npc in range(start, min(start + per, last + 1)):
            copies = 6 if npc in (477, 196, 291, 201, 202) else 4
            for copy in range(copies):
                s.add("npc", npc, 100 + 2 * (npc - start), 600 + 2 * copy, 0)
                n = f"n{index}"
                index += 1
                kind = copy % 4
                if kind == 0:
                    s.add("kill", n, "p0")
                elif kind == 1:
                    s.add("dmg", n, "m", 501, s.r.randint(1, 30))
                    if s.r.random() < 0.5:
                        s.add("dmg", n, "r", 502, s.r.randint(1, 30))
                    s.add("kill", n, "p1")
                elif kind == 2:
                    tie = s.r.randint(1, 20)
                    hashes = s.r.sample([500, 501, 502, 503, 9001, 9002, -77, 1 << 40, 37 ** 6 + 5], s.r.randint(2, 5))
                    for h in hashes:
                        s.add("dmg", n, s.r.choice("mmrg"), h, tie if s.r.random() < 0.6 else s.r.randint(1, 25))
                    s.add("kill", n, s.r.choice(["p0", "p1", "p2"]))
                else:
                    s.add("dmg", n, s.r.choice("mrg"), s.r.choice([503, 9001, 2 * 37 ** 5]), 50)
                    s.add("kill", n, s.r.choice(["p2", "p3", "-", "n0"]))
                s.add("rng")
        s.add("ground")
        s.add("events")
        s.add("tick", 2)
        s.add("state")
    return s


def rares(conf, seed, *overrides):
    s = Script(seed)
    droppers = [477, 477, 477, 196, 291, 201, 202, 184, 190, 344, 270, 290, 555, 584, 199, 262, 104, 67, 158]
    for batch in range(30):
        s.world(conf, *overrides)
        for k in range(4):
            s.player(k, 110 + k, 640, 60)
        s.add("wear", "p0", 1318)
        s.add("wear", "p1", 1319)
        s.add("wear", "p2", 1319)
        s.add("wear", "p3", 1315)
        for item in s.r.sample([10, 11, 31, 33, 35, 38, 40, 41, 42, 46, 619, 825], 6):
            s.add("inv", "p1", item, 3, 0)
        if batch % 3 == 0:
            for _ in range(30):
                s.add("inv", "p2", 20, 1, 0)
        if batch % 2:
            s.add("quest", "p0", 42, -1)
        if batch % 5 == 0:
            s.add("cacheint", "p0", "bl_kbd_1346", s.r.choice([10, 500, 5000]))
        for i in range(40):
            s.add("npc", s.r.choice(droppers), 100 + 2 * (i % 20), 600 + 2 * (i // 20), 0)
            s.add("kill", f"n{i}", f"p{i % 4}")
            s.add("rng")
        s.add("ground")
        s.add("state")
    return s


def vacuum(conf, seed, *overrides):
    s = Script(seed)
    for case in range(24):
        s.world(conf, *overrides)
        s.player(0, 120, 650, 60, 70)
        s.player(1, 121, 651, 60, 70)
        s.add("npc", s.r.choice(ATTACKABLE + SCRIPTED), 120, 651, 1)
        s.add("npc", s.r.choice(ATTACKABLE), 122, 651, 1)
        if case % 2:
            s.add("fight", "p0", "n0")
        else:
            s.add("fight", "n0", "p0")
        s.add("fight", "p1", "n1")
        s.add("tick", s.r.randint(1, 5), 1)
        if case % 3 == 0:
            s.add("nstat", "n0", 3, 0)
        if case % 3 == 1:
            s.add("dmg", "n0", "r", 501, 60)
            s.add("nstat", "n0", 3, -4)
        s.add("stopfight", "n0")
        if case % 4 == 0:
            s.add("stopfight", "n1")
        s.add("tick", 6, case % 2)
        s.add("ground")
        s.add("events")
    return s


def attacks(conf, seed, *overrides):
    s = Script(seed)
    for case in range(30):
        s.world(conf, *overrides)
        wild = case % 3 == 0
        y = 300 if wild else 650
        s.player(0, 120, y, 60, 70)
        s.player(1, 121, y + 1, 60, 70)
        s.player(2, 222, 109, 60, 70)
        s.gear(0)
        s.add("npc", s.r.choice(ATTACKABLE + SCRIPTED + [1, 2, 7, 95]), 120, y + 1, 1)
        s.add("npc", s.r.choice(ATTACKABLE), 122, y, 1)
        s.add("attack", "p0", s.r.choice(["n0", "n0", "p1", "p2"]))
        if case % 4 == 0:
            s.add("attack", "p1", "n0")
        if case % 5 == 0:
            s.add("attack", "p0", "n1")
        s.add("tick", 20, 1)
        s.add("attack", "p1", s.r.choice(["n0", "n1", "p0"]))
        s.add("tick", 10, 1)
        s.add("events")
    return s


def main(directory):
    attacks(URANIUM, 22).write(directory, "combat-attacks-uranium")
    rares(CABBAGE, 19).write(directory, "combat-rares-cabbage")
    vacuum(URANIUM, 20).write(directory, "combat-vacuum-uranium")
    vacuum(CABBAGE, 21).write(directory, "combat-vacuum-cabbage")
    formulas(URANIUM, 1).write(directory, "combat-formulas-uranium")
    formulas(CABBAGE, 2).write(directory, "combat-formulas-cabbage")
    formulas(URANIUM, 3, "osrs_combat_melee=true", "osrs_combat_ranged=true").write(directory, "combat-formulas-osrs")
    formulas(URANIUM, 4, "retro_ranged_damage=true").write(directory, "combat-formulas-retro")
    fights(URANIUM, 5).write(directory, "combat-fights-uranium")
    fights(CABBAGE, 6).write(directory, "combat-fights-cabbage")
    players(URANIUM, 7).write(directory, "combat-players-uranium")
    players(CABBAGE, 8).write(directory, "combat-players-cabbage")
    poison(URANIUM, 9).write(directory, "combat-poison-uranium")
    poison(CABBAGE, 10).write(directory, "combat-poison-cabbage")
    breath(URANIUM, 11).write(directory, "combat-breath-uranium")
    breath(CABBAGE, 12).write(directory, "combat-breath-cabbage")
    projectiles(URANIUM, 13).write(directory, "combat-projectiles-uranium")
    projectiles(CABBAGE, 14).write(directory, "combat-projectiles-cabbage")
    experience(URANIUM, 15).write(directory, "combat-experience-uranium")
    experience(CABBAGE, 16).write(directory, "combat-experience-cabbage")
    quest_experience(URANIUM, 23).write(directory, "combat-quest-experience-uranium")
    quest_experience(CABBAGE, 24).write(directory, "combat-quest-experience-cabbage")
    deaths(URANIUM, 17, 793).write(directory, "combat-deaths-uranium")
    deaths(CABBAGE, 18, 835).write(directory, "combat-deaths-cabbage")


main(sys.argv[1])

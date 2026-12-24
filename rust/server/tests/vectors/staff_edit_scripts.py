#!/usr/bin/env python3
"""Writes the staff edit scripts StaffEditVectors.java runs and tests/staff_edits.rs replays: worlds of players at
Lumbridge, each holding items, levels, quest stages and cache keys the script knows, each given edits of every kind:
the well-formed ones on what it holds, beside the ones at a boundary and the ones refused (a slot that moved on, an
amount past the stack, a full container, an item nobody can wear, a level out of range, a tile off the map, a key
the user owns, a group without the capability, a target that outranks the issuer). Each edit is tried on the player's
row as a stored character's (`stored`), then made to the player (`edit`).

    python3 staff_edit_scripts.py <directory>

Every script is seeded by its name, so a run writes the same files."""

import json
import random
import sys
import zlib

SPOTS = [(122, 650), (123, 652), (125, 653), (121, 654), (126, 651), (124, 655), (122, 648), (127, 656)]
# Coins, arrows, weapons, shields, helmets, bodies, legs, gloves, boots, amulets, a two-hander, a rune sword, a
# woman's top, food, bones, logs, a tinderbox, a gnome ball, rune and dragon armour, capes and quest gear.
ITEMS = [10, 11, 0, 1, 28, 4, 2, 5, 6, 7, 8, 9, 15, 16, 17, 24, 45, 77, 75, 64, 308, 312, 18, 20, 14, 166, 981, 31, 13,
         401, 402, 112, 124, 593, 594, 795, 1278, 1288, 229, 183, 316, 522, 1213, 1214, 1215, 1216, 407, 420, 235]
STACKS = [10, 11, 31, 33, 38, 40, 42]
# What the script wields in an inventory: one a wield position.
WORN = [0, 4, 6, 8, 9, 15, 16, 17, 229, 183, 401, 402]
KEYS = ["tutorial", "death_location_x", "bank_pin", "invisible", "invulnerable", "mute_expires", "global_mute",
        "shadow_mute", "map_hidden", "setting_block_global", "a key", "k" * 64, "k" * 65, "", " ", "last_spell"]
CAPABILITIES = ["edit_items", "spawn_items", "edit_stats", "edit_location", "edit_quests", "edit_cache", "edit_fatigue"]


def hexed(text):
    return text.encode().hex() or "-"


def dumped(o):
    return hexed(json.dumps(o, separators=(",", ":"))) if not isinstance(o, str) else hexed(o)


class Held:
    """What the script gave a player; an edit made may have moved it on."""

    def __init__(self):
        self.inventory = []
        self.bank = []
        self.equipment = {}
        self.wielded = set()
        self.worn = []


def item_id(r):
    roll = r.random()
    if roll < 0.7:
        return r.choice(ITEMS + STACKS)
    if roll < 0.85:
        return r.randint(0, 1289)
    if roll < 0.95:
        return r.randint(1290, 1450)
    return r.choice([-1, 5000, 1 << 20])


def amount_of(r, expected):
    return r.choice([1] * 6 + [expected] * 8 + [max(1, expected - 1)] * 3 + [max(1, expected // 2)] * 3 + [expected + 1, 0, -1])


def slot_of(r, held, box, top):
    """A slot of the box and what the script put in it, or one nothing is in."""
    l = held.inventory if box == "inventory" else held.bank
    if box == "equipment":
        if held.equipment and r.random() < 0.8:
            slot = r.choice(sorted(held.equipment))
            item, amount = held.equipment[slot]
            return slot, item, False, amount
        return r.choice([0, 3, 11, 13, 14, -1]), r.choice(ITEMS), False, 1
    usable = min(len(l), top)
    if usable and r.random() < 0.85:
        slot = r.randrange(usable)
        item, amount, noted = l[slot]
        if r.random() < 0.08:
            item += 1
        if r.random() < 0.08:
            amount += r.choice([-1, 1])
        if r.random() < 0.05:
            noted = not noted
        return slot, item, noted, amount
    return r.choice([len(l), 30, 500, -1]), r.choice(ITEMS), False, r.choice([1, 5])


def edit(r, held, skills, tab, tops, batchable=True):
    """One edit as its JSON object, and the box and slot it reads, to keep later ones below it."""
    kind = r.choice(["remove", "remove", "spawn", "spawn", "move", "move", "drop", "equip", "equip", "unequip", "stat",
                     "xp", "location", "quest", "cache", "fatigue"] + (["batch"] if batchable else []))
    if kind == "remove":
        box = r.choice(["inventory", "inventory", "bank", "equipment"])
        slot, item, noted, expected = slot_of(r, held, box, tops.get(box, 1 << 30))
        tops[box] = min(tops.get(box, 1 << 30), max(slot, 0))
        return {"kind": kind, "from": box, "slot": slot, "item": item, "noted": noted, "expected": expected,
                "amount": amount_of(r, expected)}
    if kind == "spawn":
        item = item_id(r)
        return {"kind": kind, "to": r.choice(["inventory"] * 6 + ["bank"] * 6 + ["equipment"]), "item": item,
                "noted": r.random() < 0.15,
                "amount": r.choice([1] * 5 + [2, 5, 5, 31, 31, 1000, 1000, 2147483647, 0, -3]) if item in STACKS or r.random() < 0.4 else 1}
    if kind == "move":
        box = r.choice(["inventory", "bank"])
        slot, item, noted, expected = slot_of(r, held, box, tops.get(box, 1 << 30))
        tops[box] = min(tops.get(box, 1 << 30), max(slot, 0))
        to = "bank" if box == "inventory" else "inventory"
        if r.random() < 0.06:
            to = r.choice(["equipment", box])
        return {"kind": kind, "from": box, "slot": slot, "item": item, "noted": noted, "expected": expected,
                "amount": amount_of(r, expected), "to": to}
    if kind == "drop":
        slot, item, noted, expected = slot_of(r, held, "inventory", tops.get("inventory", 1 << 30))
        tops["inventory"] = min(tops.get("inventory", 1 << 30), max(slot, 0))
        return {"kind": kind, "slot": slot, "item": item, "noted": noted, "expected": expected,
                "amount": amount_of(r, expected)}
    if kind == "equip":
        slot, item, noted, expected = slot_of(r, held, "inventory", tops.get("inventory", 1 << 30))
        tops["inventory"] = min(tops.get("inventory", 1 << 30), max(slot, 0))
        o = {"kind": kind, "slot": slot, "item": item, "noted": noted, "expected": expected}
        if r.random() < 0.7:
            o["force"] = r.random() < 0.5
        return o
    if kind == "unequip":
        box = r.choice(["equipment", "inventory"] if tab else ["inventory"] * 8 + ["equipment", "bank"])
        slot, item, noted, expected = slot_of(r, held, box, tops.get(box, 1 << 30))
        if box == "inventory" and held.worn and r.random() < 0.8:
            slot = r.choice(held.worn)
            item, expected, noted = held.inventory[slot]
        return {"kind": kind, "from": box, "slot": slot, "item": item, "noted": noted, "expected": expected}
    if kind == "stat":
        max_ = r.choice([1, 2, 10, 40, 60, 98, 99, 99, 99, 100, 120, 135, 255, 256, 0, -1])
        return {"kind": kind, "skill": r.choice(list(range(skills)) + [skills, skills + 5, -1]),
                "current": r.choice([max_] * 6 + [1, 1, 0, 255, 256, max(1, max_ - 3), max(1, max_ - 3), max_ + 5]), "max": max_}
    if kind == "xp":
        return {"kind": kind, "skill": r.choice(list(range(skills)) + [skills, -1]),
                "xp": r.choice([0, 1, 83, 174, 1154, 13034431, 14391160, 200000000, 1073741823, 1073741824, 2147483647,
                                4294967295, 4294967296, (1 << 61) - 1, 1 << 61, -1, 12.0, 12.5, r.randint(0, 20000000)])}
    if kind == "location":
        x, y = r.choice(SPOTS + [(120, 420), (217, 449), (0, 0), (5000, 5000), (-1, 650), (122, 3000), (72, 1639),
                                 (122, 650 + 944), (122, 650 + 2832), (133, 213), (1, 1)])
        return {"kind": kind, "x": x, "y": y}
    if kind == "quest":
        return {"kind": kind, "quest": r.choice(list(range(0, 51)) + [51, 60, 200, -1]),
                "stage": r.choice([-1, -1, 0, 1, 2, 3, 5, 10, -2, 100, 2147483647])}
    if kind == "cache":
        o = {"kind": kind, "key": r.choice(KEYS + KEYS[:3] * 3 + KEYS[9:11] * 3)}
        roll = r.random()
        if roll < 0.25:
            return o
        if roll < 0.7:
            o["key"] = r.choice(KEYS[:3] + KEYS[9:11] + [KEYS[-1]])
            o["type"], o["value"] = r.choice([("int", "7"), ("int", "-2147483648"), ("long", "9000000000"),
                                              ("boolean", "true"), ("boolean", "false"), ("string", "text"),
                                              ("string", ""), ("long", "-1")])
            return o
        o["type"] = r.choice(["int", "string", "boolean", "long", "long", "int", "float", None])
        o["value"] = r.choice(["1", "0", "-5", "true", "false", "2147483648", "9223372036854775807",
                               "9223372036854775808", "text", "", "x" * 1000, "x" * 1001, " 7", "+7", "TRUE"])
        if o["type"] is None:
            del o["type"]
        return o
    if kind == "fatigue":
        return {"kind": kind, "percent": r.choice([0, 1, 50, 99, 100, 101, -1] + [r.randint(0, 100)] * 5)}
    inner = dict(tops)
    if r.random() < 0.6:
        edits = [good(r, held, skills, inner) for _ in range(r.choice([1, 2, 3, 4, 6]))]
    else:
        edits = [edit(r, held, skills, tab, inner, r.random() < 0.03) for _ in range(r.choice([1, 2, 2, 3, 4, 6]))]
    tops.update(inner)
    if r.random() < 0.03:
        edits = []
    return {"kind": "batch", "edits": edits}


def good(r, held, skills, tops):
    """An edit that is well formed and, on what the script gave the player, mostly made."""
    kind = r.choice(["spawn", "spawn", "stat", "xp", "location", "quest", "cache", "fatigue", "remove", "move"])
    if kind == "spawn":
        item = r.choice(ITEMS + STACKS)
        return {"kind": kind, "to": r.choice(["inventory", "bank"]), "item": item, "noted": False,
                "amount": r.choice([1, 5, 1000]) if item in STACKS else 1}
    if kind == "stat":
        max_ = r.choice([1, 10, 40, 60, 99])
        return {"kind": kind, "skill": r.randrange(skills), "current": r.choice([max_, max(1, max_ - 3), max_ + 5]),
                "max": max_}
    if kind == "xp":
        return {"kind": kind, "skill": r.randrange(skills), "xp": r.choice([0, 83, 1154, 13034431, 200000000])}
    if kind == "location":
        x, y = r.choice(SPOTS)
        return {"kind": kind, "x": x, "y": y}
    if kind == "quest":
        return {"kind": kind, "quest": r.randint(0, 50), "stage": r.choice([-1, 0, 1, 3])}
    if kind == "cache":
        type_, value = r.choice([("int", "7"), ("long", "9000000000"), ("boolean", "true"), ("string", "text")])
        return {"kind": kind, "key": r.choice(["tutorial", "bank_pin", "last_spell"]), "type": type_, "value": value}
    if kind == "fatigue":
        return {"kind": kind, "percent": r.randint(0, 100)}
    box = r.choice(["inventory", "bank"])
    l = held.inventory if box == "inventory" else held.bank
    usable = min(len(l), tops.get(box, 1 << 30))
    if not usable:
        return {"kind": "fatigue", "percent": r.randint(0, 100)}
    slot = r.randrange(usable)
    tops[box] = slot
    item, amount, noted = l[slot]
    o = {"kind": kind, "from": box, "slot": slot, "item": item, "noted": noted, "expected": amount,
         "amount": r.choice([1, amount])}
    if kind == "move":
        o["to"] = "bank" if box == "inventory" else "inventory"
    return o


# What is no edit: the JSON reader's refusals and the fields'.
BAD = ["", "[]", "{", "{\"kind\":\"remove\"}", "{\"kind\":\"spawn\",\"to\":\"chest\",\"item\":1,\"amount\":1}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":\"1\",\"amount\":1}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":1.5,\"amount\":1}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":1.0,\"amount\":1e0}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":4294967297,\"amount\":1}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":1,\"amount\":1,\"noted\":1}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":1,\"amount\":1,\"noted\":null}",
       "{\"kind\":\"spawn\",\"to\":\"bank\",\"item\":1,\"amount\":1,\"extra\":[1,{\"a\":null}]}",
       "{\"kind\":7}", "{\"kind\":null}", "{}", "{\"kind\":\"teleport\"}", "{\"kind\":\"batch\"}",
       "{\"kind\":\"batch\",\"edits\":{}}", "{\"kind\":\"batch\",\"edits\":[1]}",
       "{\"kind\":\"batch\",\"edits\":[{\"kind\":\"fatigue\",\"percent\":5},{\"kind\":\"nothing\"}]}",
       "{\"kind\":\"xp\",\"skill\":0,\"xp\":1e30}", "{\"kind\":\"xp\",\"skill\":0,\"xp\":9223372036854775808}",
       "{\"kind\":\"xp\",\"skill\":0,\"xp\":\"5\"}", "{\"kind\":\"cache\",\"key\":7}",
       "{\"kind\":\"cache\",\"key\":\"a\",\"value\":\"1\"}", "{\"kind\":\"cache\",\"key\":\"a\",\"type\":\"int\"}",
       "{\"kind\":\"cache\",\"key\":\"a\\u00e9\\ud83d\\ude00\\\"\\\\\\n\",\"type\":\"string\",\"value\":\"\\u0001\\t\\u00e9\"}",
       "{\"kind\":\"location\",\"x\":122,\"y\":650} trailing", "null", "7"]


def give(r, out, k, held, tab):
    for _ in range(r.choice([0, 3, 8, 12, 20, 30, 30])):
        if len(held.inventory) == 30:
            break
        item = r.choice(ITEMS + STACKS)
        amount = r.choice([1, 2, 50, 1000, 2147483647]) if item in STACKS else 1
        noted = item not in STACKS and r.random() < 0.1
        if noted:
            amount = r.choice([1, 7])
        wielded = item in WORN and not noted and r.random() < 0.3 and item not in held.wielded
        if wielded:
            held.wielded.add(item)
            held.worn.append(len(held.inventory))
        held.inventory.append((item, amount, noted))
        out.append(f"inv {k} {item} {amount} {int(noted)} {int(wielded)}")
    seen = set()
    for _ in range(r.choice([0, 2, 6, 15, 191, 192, 200])):
        item = r.randint(0, 1289) if len(seen) > 20 else r.choice(ITEMS + STACKS)
        if item in seen:
            continue
        seen.add(item)
        amount = r.choice([1, 2, 100, 2147483647, 2147483646])
        held.bank.append((item, amount, False))
        out.append(f"bank {k} {item} {amount}")
    if tab:
        for slot, item in r.sample([(0, 108), (1, 4), (3, 124), (4, 0), (2, 6), (5, 16), (6, 17), (7, 8), (8, 9),
                                    (9, 229), (10, 183), (11, 11)], r.choice([0, 0, 2, 5])):
            amount = 50 if item == 11 else 1
            held.equipment[slot] = (item, amount)
            out.append(f"eq {k} {slot} {item} {amount}")


def player(r, out, k, conf, skills, tab):
    x, y = SPOTS[k]
    version = r.choice([10009, 10009, 235, 203, 177] if tab else [235, 235, 10009, 203, 177, 115, 40])
    out.append(f"player {k} {x} {y} {version}")
    for skill in range(skills):
        if r.random() < 0.6:
            level = r.choice([1, 5, 20, 40, 60, 70, 99])
            out.append(f"stat {k} {skill} {r.randint(1, level)} {level}")
    held = Held()
    give(r, out, k, held, tab)
    for _ in range(r.choice([0, 0, 3, 10])):
        out.append(f"quest {k} {r.randint(0, 50)} {r.choice([-1, -1, 0, 1, 3])}")
    for key in r.sample(KEYS[:3] + KEYS[9:11], r.choice([0, 1, 3])):
        kind, value = r.choice([("i", "7"), ("b", "1"), ("l", "9000000000"), ("s", "74657874")])
        out.append(f"cache {k} {key.replace(' ', '_')} {kind} {value}")
    out.append(f"set {k} group {r.choice([10] * 12 + [8, 4, 3, 2, 1, 0])}")
    out.append(f"set {k} male {r.choice([0, 1])}")
    if r.random() < 0.2:
        out.append(f"set {k} iron {r.choice([1, 2, 3])}")
    if r.random() < 0.3:
        out.append(f"set {k} fatigue {r.choice([0, 75000, 150000])}")
    return held


def script(name, conf, skills, tab, worlds):
    r = random.Random(zlib.crc32(name.encode()))
    out = []
    for w in range(worlds):
        out.append(f"world {conf} 0")
        out.append("native")
        if r.random() < 0.3:
            out.append("staffrules " + " ".join(
                f"{c}={r.choice([0, 1, 2, 3, 8])}" for c in r.sample(CAPABILITIES, r.randint(1, 4))))
        helds = [player(r, out, k, conf, skills, tab) for k in range(r.randint(3, 8))]
        out.append("dump")
        if w == 0:
            for bad in BAD:
                out.append(f"stored 0 {hexed(bad)}")
        for k, held in enumerate(helds):
            tops = {}
            for _ in range(r.randint(4, 14)):
                e = edit(r, held, skills, tab, {})
                out.append(f"stored {k} {dumped(e)}")
            if r.random() < 0.25:
                out.append(f"set {k} busy 1")
            if r.random() < 0.25:
                out.append(f"banking {k} 1")
            for _ in range(r.randint(3, 9)):
                e = edit(r, held, skills, tab, tops)
                group = r.choice([0] * 10 + [1] * 8 + [2, 2, 3, 3, 4, 8, 10, -1])
                out.append(f"stored {k} {dumped(e)}")
                out.append(f"edit {k} {group} {r.choice([0, 0, 0, 1])} {dumped(e)}")
                if r.random() < 0.15:
                    out.append("tick")
            out.append(f"lab {k}")
        out.append("tick 2")
    return "\n".join(out) + "\n"


def main():
    directory = sys.argv[1]
    for name, conf, skills, tab, worlds in [("staff-edits-uranium", "default.conf", 18, False, 10),
                                            ("staff-edits-cabbage", "rsccabbage.conf", 20, True, 10)]:
        with open(f"{directory}/{name}.script", "w") as f:
            f.write(script(name, conf, skills, tab, worlds))


if __name__ == "__main__":
    main()

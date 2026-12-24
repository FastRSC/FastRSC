#!/usr/bin/env python3
"""Writes the fixture scripts PacketVectors.java runs and tests/packets.rs replays: `::testreset` and `::setcachekey`
given to players at Lumbridge, admins and not, with the test capability and without.

    python3 testsetup_scripts.py <directory>

corpus   the bodies of testsetup-corpus.txt, which the comparison recordings sent: one of each shape of keys, value
         types and cache keys, and a sample of the rest
edges    each key at the values a fixture may be given wrongly: another type, an entry too short, an id nothing has,
         a number past an int, the clean slate over a character that holds something of everything
json     text that is no JSON object, and JSON as org.json reads it where that differs from the standard

Every script is seeded by its name, so a run writes the same files."""

import json
import os
import random
import sys
import zlib

TRIGGERS = (
    "TALK_NPC OP_NPC OP_LOC OP_BOUND USE_LOC USE_BOUND USE_NPC USE_PLAYER TAKE_OBJ ATTACK_NPC ATTACK_PLAYER KILL_NPC "
    "ESCAPE_NPC WEAR_OBJ REMOVE_OBJ TIMED_EVENT PLAYER_RANGE_NPC PLAYER_RANGE_PLAYER SPELL_NPC OP_INV DROP_OBJ "
    "SPELL_INV SPELL_PLAYER SPELL_LOC USE_OBJ USE_INV CAT_GROWTH WINE_FERMENT"
)
CONFS = {"cabbage": "rsccabbage.conf", "uranium": "uranium.conf", "coleslaw": "rsccoleslaw.conf"}
# The custom client, 235, 203 and 177.
VERSIONS = [10009, 235, 10009, 177, 203]
SPOTS = [(122, 650), (123, 652), (125, 653), (121, 654), (126, 651)]
# Owner, admin, a player, owner, moderator.
GROUPS = [0, 1, 10, 0, 2]
# Coins, arrows, weapons, shields, helmets, bodies, legs, gloves, boots, amulets, a two-hander, a rune sword, food,
# bones, logs, a tinderbox, a sleeping bag, a members' item, runes.
ITEMS = [10, 11, 0, 1, 28, 4, 2, 5, 6, 7, 8, 9, 15, 16, 17, 24, 45, 77, 75, 64, 308, 312, 18, 20, 14, 166, 1263, 594, 33]
STACKS = {10, 11, 33}
WORN = [(0, 4), (1, 3), (28, 3), (4, 4), (5, 0), (6, 0), (7, 1), (8, 1), (9, 2), (15, 2), (16, 5), (17, 6), (24, 7)]
KEPT = ["bank_pin", "client_version", "tutorial", "setting_showroof", "want_nature_rune_protection", "show_npc_kc",
        "global_mute", "charge_remaining", "p_block_invites"]
GONE = ["invisible", "ana_cart", "killed_ogre", "barcrawl", "poisoned", "skull_remaining", "resumable_crossing",
        "settings", "wanted", "shown"]


def command(out, k, text):
    out.append(f"in {k} Command COMMAND {text.encode().hex() or '00'}")


def reset(out, k, body, ticks=2):
    """A body as JSON text, or a value to write as JSON."""
    command(out, k, "testreset " + (body if isinstance(body, str) else json.dumps(body, separators=(",", ":"))))
    out.append(f"tick {ticks}" if ticks != 1 else "tick")


def fill(r, out, k, poison=True):
    """Something of everything the clean slate takes: items carried and worn, a bank, a skull, poison, a mute, cache
    keys kept and not, quest stages, fatigue. True for a player it poisoned, whom `cured` cures before the poison's
    first hit: the death it could bring is not the fixtures'."""
    poisoned = False
    for _ in range(r.randint(0, 14)):
        item = r.choice(ITEMS)
        amount = r.choice([1, 2, 5, 1000]) if item in STACKS else 1
        out.append(f"inv {k} {item} {amount} {1 if r.random() < 0.1 else 0} 0")
    for item, slot in r.sample(WORN, r.randint(0, 5)):
        if r.random() < 0.5:
            out.append(f"inv {k} {item} 1 0 1")
        else:
            out.append(f"eq {k} {slot} {item} 1")
    for _ in range(r.randint(0, 6)):
        out.append(f"bank {k} {r.choice(ITEMS)} {r.choice([1, 7, 5000])}")
    if r.random() < 0.4:
        out.append(f"skull {k} {r.choice([1200000, 60000])}")
    if poison and r.random() < 0.4:
        out.append(f"poison {k} {r.randint(1, 60)}")
        poisoned = True
    if r.random() < 0.3:
        out.append(f"mute {k} {r.choice([-1, 0, 1750000999000])}")
    for key in r.sample(KEPT, r.randint(0, 4)) + r.sample(GONE, r.randint(0, 5)):
        kind = r.choice("bisl")
        value = {"b": r.randint(0, 1), "i": r.randint(-5, 5000), "s": b"text".hex(), "l": 1750000000000}[kind]
        out.append(f"cache {k} {key} {kind} {value}")
    for _ in range(r.randint(0, 5)):
        out.append(f"stage {k} {r.randint(0, 50)} {r.choice([-1, 0, 1, 2, 5])}")
    if r.random() < 0.5:
        out.append(f"set {k} fatigue {r.randint(0, 150000)}")
    for skill in range(7):
        if r.random() < 0.5:
            level = r.choice([1, 5, 20, 40, 60, 99])
            out.append(f"stat {k} {skill} {r.randint(0, level)} {level}")
    return poisoned


def cured(out, k, poisoned):
    if poisoned:
        out.append(f"cure {k}")


def start(r, out, conf, populate, capability=1, blocked=""):
    out.append(f"world {CONFS[conf]} {populate}")
    out.append(f"native {TRIGGERS} {blocked}".rstrip())
    out.append(f"testsetup {capability}")
    for k, (x, y) in enumerate(SPOTS):
        out.append(f"player {k} {x} {y} {VERSIONS[k]}")
        out.append(f"set {k} group {GROUPS[k]}")
    for x, y in SPOTS:
        out.append(f"watch {x} {y}")
    out.append("dump")


def cannon(r, out, k):
    """Cannon keys, with a cannon's scenery on their tile or not, or with a value that is no coordinate."""
    x, y = r.choice([(124, 648), (127, 649)])
    kind = r.choice(["cannon", "cannon", "other", "none", "text", "flag", "half"])
    if kind in ("cannon", "other"):
        out.append(f"scenery {r.choice([943, 946, 947, 948]) if kind == 'cannon' else 1} {x} {y} 0 0")
    if kind == "text":
        out.append(f"cache {k} cannon_x s {r.choice([b'124', b'x12', b''])  .hex() or '00'}")
    elif kind == "flag":
        out.append(f"cache {k} cannon_x b 1")
    else:
        out.append(f"cache {k} cannon_x i {x}")
    if kind != "half":
        out.append(f"cache {k} cannon_y i {y}")
    out.append(f"watch {x} {y}")


def corpus(conf, bodies):
    r = random.Random(zlib.crc32(f"testsetup-corpus-{conf}".encode()))
    out = []
    per_world = 60
    for at in range(0, len(bodies), per_world):
        start(r, out, conf, 1 if (at // per_world) % 3 == 0 else 0)
        for text in bodies[at:at + per_world]:
            k = r.choice([0, 0, 0, 0, 1, 1, 1, 3, 3, 3, 4, 2])
            poisoned = r.random() < 0.15 and fill(r, out, k)
            command(out, k, text)
            out.append("tick 2")
            # A body may have given the issuer a group out of the fixtures' reach.
            out.append(f"set {k} group {GROUPS[k]}")
            cured(out, k, poisoned)
        for k in range(len(SPOTS)):
            out.append(f"lab {k}")
        out.append("tick 100")
    out.append("labquests")
    return out


# What a key may be given: values of the right shape at their edges, then every other type.
ANY = [0, 1, -1, 7, 2147483647, -2147483648, 2147483648, 9999999999999, 1.5, -0.0, 1e300, "5", "x", "", " 12", True,
       False, None, [], [3], [[]], [[4]], {}, {"long": 7}, {"a": 1}]
VALUES = {
    "reset": [True, False, "false", 0, None, "true"],
    "tp": [[122, 650], [126, 655], [130, 640], [120, 1594], [122], [], [122, 650, 3], ["122", "650"], [1.9, 650.2],
           [0, 0], [50, 50], [-1, 650], [122, -1], [2303, 3775], [122, "y"], [None, 5], [[1], 2], "122,650"],
    "stats": [1, 2, 10, 50, 99, 100, 135, 142, 143, 144, 145, 200, 0, -1, -50, "50", "99 ", 50.9, 1e2],
    "skills": [{"attack": 60}, {"Attack": 5, "DEFENSE": 7, "hits": 3}, {"0": 40, "3": 1, "17": 9}, {"18": 5},
               {"19": 5, "20": 5}, {"25": 5}, {"-1": 5}, {"nope": 5}, {"": 5}, {"prayer": 0}, {"magic": -3},
               {"strength": 144}, {"ranged": "70"}, {"woodcut": 143}, {"woodcutting": 2}, {"fishing": None},
               {"cooking": [1]}, {"hits": 200, "attack": 144, "99": 144}, {"2147483648": 4}, {"0x1": 4}, {"+3": 12}],
    "xp": [{"attack": 0}, {"attack": 4000}, {"hits": 13034431}, {"magic": 2147483647}, {"strength": -1},
           {"defense": -2147483648}, {"3": 4616}, {"30": 1}, {"prayer": "832"}, {"prayer": 2147483648},
           {"agility": 1e12}, {"thieving": True}, {"0": 400, "1": 800, "2": 1600}],
    "cur": [{"attack": 1}, {"hits": 0}, {"hits": -9}, {"prayer": 99}, {"magic": 255}, {"40": 1}, {"ranged": "x"},
            {"strength": 120, "defense": 3}, {"3": 5, "5": 0}],
    "bank": [[[10, 500]], [[10, 2147483647], [10, 5]], [[10]], [[-1, 5]], [[10, 0]], [[10, -3]], [[99999, 2]], [[4]],
             [[4, 3], [4, 3], [1263, 1]], [[]], [5], [["10", "20"]], [[10, 1, 9]], [[10.7, 2.2]], [[None, 1]],
             [[i, 1] for i in range(60)], [[1500, 1], [2000, 1]]],
    "quests": [{"1": -1}, {"0": 3, "5": -1, "17": 2}, {"43": 10}, {"abc": 1}, {"": 1}, {"7": "x"}, {"7": "-1"},
               {"100": 1}, {"-4": 2}, {"2147483648": 1}, {"3": None}, {"9": 0}, {"1": -1, "2": -1, "4": -1, "6": -1},
               {str(i): -1 for i in range(51)}, {"12": 1.9}, {"033": 1}],
    "done": [[], [1], [0, 5], ["3"], [None]],
    "cache": [{"invisible": True, "invulnerable": False}, {"barcrawl": 3}, {"big": 2147483648}, {"neg": -2147483649},
              {"when": {"long": 1750000000000}}, {"when": {"long": 5}}, {"when": {"long": 1.9}},
              {"when": {"long": "5"}}, {"when": {"long": None}}, {"when": {"long": True}}, {"when": {"long": [1]}},
              {"when": {"long": {}}}, {"when": {"other": 5}}, {"when": {}}, {"text": "hello there"}, {"list": [1, "a"]},
              {"nothing": None}, {"real": 2.5}, {"real": 1e300}, {"real": -1e300}, {"bank_pin": 1234},
              {"a": 1, "b": 2, "c": True, "d": "x", "e": {"long": 9}, "f": 3.0, "g": [], "h": None},
              {"cannon_x": 124, "cannon_y": 648}, {"poisoned": 5}, {"setting_showroof": False}, {"": True}],
    "worn": [[[4, 1]], [[0, 1], [1, 1], [28, 1]], [[77, 1], [4, 1]], [[11, 500]], [[10, 5]], [[13]], [[99999]],
             [[-2]], [[4, 0]], [[5], [6], [7], [8], [9], [15], [16], [17], [24], [45]], [[312, 1]], [[594, 1]],
             [[1288, 1]], [[]], [4], [["4"]], [[75], [64], [308]], [[401], [402], [404]], [[4, 2], [4, 2]]],
    "inv": [[[10, 500]], [[4, 3]], [[4, 40]], [[10, 2147483647], [10, 9]], [[1263]], [[99999, 1]], [[-1, 1]],
            [[4, 0]], [[1500, 1]], [[]], [9], [["10", "3"]], [[33, 100], [31, 50], [14, 5]], [[14, 31], [10, 1]],
            [[1400, 1], [1401, 1]], [[10, 1.5]], [[594, 1], [2000, 1]]],
    "fatigue": [0, 1, 50, 100, 101, -1, 2147483647, "33", 33.9],
    "spawnNpc": [[[11]], [[11, 0]], [[3, 2, 0]], [[3, 2, 1]], [[95, 5, 10]], [[99999]], [[-1]], [[]], [7],
                 [["11", "1", "0"]], [[11, 1, -1]], [[11, 2147483647, 0]], [[0], [1], [2]]],
    "removeNpc": [[0], [1, 2], [3999], [4000], [-1], ["0"], [None], []],
    "removeNpcId": [[11], [3, 11], [99999], [-1], ["3"], []],
    "addScenery": [[[1]], [[1, 124, 648]], [[5, 127, 649]], [[99999, 124, 648]], [[1, 5000, 5000]], [[1, -1, 3]],
                   [[1, 124]], [[]], [3], [["1", "124", "648"]], [[943, 124, 648]], [[2, 122, 650], [3, 122, 650]]],
    "removeScenery": [[[124, 648]], [[127, 649]], [[122, 650]], [[0, 0]], [[-5, -5]], [[124]], [[]], [5],
                      [["124", "648"]], [[117, 650]], [[5000, 5000]]],
    "group": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, -1, -7, 255, "1", 1.9],
    "ack": ["a1", "", 7, 2147483648, 1.5, 1e21, -0.0, True, None, [1, "b", None], {"k": 1, "j": [2]}, "with space",
            "[x]"],
}


def edges(conf):
    r = random.Random(zlib.crc32(f"testsetup-edges-{conf}".encode()))
    out = []
    for key, values in VALUES.items():
        start(r, out, conf, 1 if key in ("removeNpc", "removeNpcId", "spawnNpc") else 0)
        if key == "group":
            # The fixture gives no group above the issuer's, and a player it has made no admin is out of its reach.
            for k in (0, 1, 4):
                for value in VALUES[key] + ANY:
                    reset(out, k, {"reset": False, "group": value, "ack": "g"})
                    out.append(f"set {k} group {GROUPS[k]}")
            for k in (0, 1):
                reset(out, k, {"group": 10})
                reset(out, k, {"group": 0})
            continue
        for value in values + ANY:
            k = r.choice([0, 0, 1, 3])
            poisoned = r.random() < 0.3 and fill(r, out, k)
            if key in ("reset", "cache") and r.random() < 0.5:
                cannon(r, out, k)
            if key in ("removeNpc", "removeNpcId") and r.random() < 0.4:
                reset(out, k, {"reset": False, "spawnNpc": [[r.choice([3, 11, 95]), 1, r.choice([0, 1, 10])]]})
            body = {key: value}
            if key != "reset" and r.random() < 0.6:
                body["reset"] = False
            if r.random() < 0.5:
                body["ack"] = f"e{len(out)}"
            reset(out, k, body, r.choice([1, 2, 2, 3]))
            cured(out, k, poisoned)
        out.append("tick 100")
        for k in range(len(SPOTS)):
            out.append(f"lab {k}")
    # The gates: a player who is no admin, the capability off, a plugin that blocks the command as well.
    for capability, blocked in ((1, ""), (0, ""), (1, "COMMAND")):
        start(r, out, conf, 0, capability, blocked)
        for k in range(len(SPOTS)):
            fill(r, out, k, False)
            reset(out, k, {"stats": 40, "inv": [[10, 5]], "ack": "gate"})
            command(out, k, "setcachekey one two")
            out.append("tick")
            command(out, k, "TestReset {\"reset\":false,\"fatigue\":10}")
            out.append("tick")
            command(out, k, "testresets {}")
            out.append("tick")
    # Several fixtures at once, and one behind another before a tick.
    start(r, out, conf, 0)
    for _ in range(40):
        for k in r.sample([0, 1, 3], r.randint(1, 3)):
            body = {key: r.choice(VALUES[key]) for key in r.sample(list(VALUES), r.randint(1, 6)) if key != "group"}
            command(out, k, "testreset " + json.dumps(body, separators=(",", ":")))
        out.append(f"tick {r.randint(1, 3)}")
    return out


TEXTS = [
    "", " ", "{}", "{ }", " {} ", "{", "}", "[1]", "x", "null", "{}}", "{} x", "{}{}", "{\"a\"}", "{\"a\":}",
    "{\"a\":", "{\"a\"", "{\"a", "{\"a\":1,}", "{\"a\":1 \"b\":2}", "{a:1}", "{'a':1}", "{\"a\":1}x",
    "{\"a\":1,\"a\":2}", "{\"ack\":1,\"ack\":2}", "{\"a\":\"\\u12\"}", "{\"a\":\"\\uzzzz\"}", "{\"a\":\"\\u0041\"}",
    "{\"ack\":\"\\u0041\\u00e9\\n\\t\\b\\f\\r\\\"\\\\\\/\\q\"}", "{\"ack\":\"\\u-001\"}", "{\"ack\":\"\\u+041\"}",
    "{\"a\":\"open", "{\"a\":\"open\\", "{\"a\":[1,2", "{\"a\":[1 2]}", "{\"a\":[1,]}", "{\"a\":[,1]}", "{\"a\":[}",
    "{\"a\":{\"b\":{\"c\":[[[{}]]]}}}", "{\"a\":{\"b\":1,\"b\":2}}", "{\"a\":[", "{\"a\":{", "{\"a\":,}", "{,}",
    "{\"a\":1,,\"b\":2}", "{\"a\"::1}", "{\"a\" : 1 , \"b\" : [ 1 , 2 ] }", "{\"a\":1;\"b\":2}", "{\"a\"=1}",
    "{\"a\":1}  ", "  {\"a\":1}", "{\"ack\":  \"two  spaces\"}", "{\"ack\":\"tab\there\"}", "{\"ack\":\"caf\u00e9 \u4e2d\"}",
    "{\"\u00e9\":1}", "{\"ack\":\"\U0001f600\"}", "{\"ack\":\"a\"}\u00a0", "\u00a0{\"ack\":\"a\"}",
    # Bare words and numbers as org.json reads them.
    "{\"ack\":TRUE}", "{\"ack\":False}", "{\"ack\":NULL}", "{\"ack\":bare}", "{\"ack\":bare word}", "{\"ack\":-}",
    "{\"ack\":-0}", "{\"ack\":0}", "{\"ack\":007}", "{\"ack\":+5}", "{\"ack\":1.}", "{\"ack\":.5}", "{\"ack\":-.5}",
    "{\"ack\":1e3}", "{\"ack\":1E-2}", "{\"ack\":1e}", "{\"ack\":0x10}", "{\"ack\":0x1.8p1}", "{\"ack\":1.5f}",
    "{\"ack\":1.5d}", "{\"ack\":2147483647}", "{\"ack\":2147483648}", "{\"ack\":-2147483648}", "{\"ack\":-2147483649}",
    "{\"ack\":9223372036854775807}", "{\"ack\":9223372036854775808}", "{\"ack\":1e400}", "{\"ack\":-1e400}",
    "{\"ack\":123456789.125}", "{\"ack\":0.001}", "{\"ack\":1.0E-5}", "{\"ack\":12345678.9}", "{\"ack\":1e7}",
    "{\"ack\":4.9e-324}", "{\"ack\":1.7976931348623157e308}", "{\"ack\":-Infinity}", "{\"ack\":-NaN}", "{\"ack\":1_000}",
    "{\"ack\":1-2}", "{\"ack\":\u0663}", "{\"ack\":-\u0663}", "{\"ack\":1\u0663}",
    # The same where a number is read.
    "{\"stats\":TRUE}", "{\"stats\":bare}", "{\"stats\":-0}", "{\"stats\":007}", "{\"stats\":+5}", "{\"stats\":5.}",
    "{\"stats\":1e1}", "{\"stats\":0x10}", "{\"stats\":0x1.8p1}", "{\"stats\":1.5f}", "{\"stats\":2147483648}",
    "{\"stats\":4294967306}", "{\"stats\":9223372036854775808}", "{\"stats\":1e400}", "{\"stats\":-1e400}",
    "{\"stats\":\u0663}", "{\"stats\":\"\u0663\u0660\"}", "{\"stats\":\"+7\"}", "{\"stats\":\"-0\"}",
    "{\"stats\":\" 7\"}", "{\"stats\":\"7.0\"}", "{\"stats\":\"\"}", "{\"stats\":null}", "{\"stats\":[5]}",
    "{\"stats\":{\"a\":5}}", "{\"fatigue\":5e1}", "{\"fatigue\":-0}", "{\"tp\":[122.9,650.9]}", "{\"tp\":[1e400,5]}",
    "{\"reset\":FALSE,\"inv\":[[10,5]]}", "{\"reset\":false,\"ack\":{\"b\":1,\"a\":2,\"c\":[1,{\"d\":null}]}}",
    "{\"reset\":false,\"cache\":{\"k\":bare,\"l\":-,\"m\":1e2,\"n\":-0,\"o\":0x10,\"p\":TRUE}}",
    "{\"reset\":false,\"cache\":{\"Aa\":1,\"BB\":2,\"AaAa\":3,\"BBBB\":4,\"AaBB\":5,\"BBAa\":6}}",
    "{\"reset\":false,\"cache\":{" + ",".join(f"\"key{i}\":{i}" for i in range(40)) + "}}",
    "{\"reset\":false,\"skills\":{" + ",".join(f"\"{i}\":{i + 1}" for i in range(18)) + "}}",
    "{\"reset\":false,\"quests\":{" + ",".join(f"\"{i}\":{i % 3 - 1}" for i in range(0, 60, 2)) + "}}",
]
KEYS = ["", "one", "one two three", "a  b", "bank_pin tutorial", "x" * 60, "caf\u00e9", "{\"a\":1}"]


def texts(conf):
    r = random.Random(zlib.crc32(f"testsetup-json-{conf}".encode()))
    out = []
    start(r, out, conf, 0)
    for text in TEXTS:
        k = r.choice([0, 1, 3])
        command(out, k, "testreset " + text if r.random() < 0.9 else "testreset  " + text + " ")
        out.append("tick 2")
    command(out, 0, "testreset")
    out.append("tick")
    for keys in KEYS:
        command(out, r.choice([0, 1, 3]), ("setcachekey " + keys).rstrip() if keys else "setcachekey")
        out.append("tick")
    for k in range(len(SPOTS)):
        out.append(f"lab {k}")
    return out


def main():
    directory = sys.argv[1]
    here = os.path.dirname(os.path.abspath(__file__))
    with open(os.path.join(here, "testsetup-corpus.txt"), encoding="utf-8") as f:
        bodies = [line.rstrip("\n") for line in f if line.strip()]
    for conf in CONFS:
        scripts = {"corpus": corpus(conf, bodies), "edges": edges(conf)}
        if conf != "coleslaw":
            scripts["json"] = texts(conf)
        for group, lines in scripts.items():
            name = f"testsetup-{group}-{conf}"
            with open(f"{directory}/{name}.script", "w", encoding="utf-8") as f:
                f.write("\n".join(lines) + "\n")
            print(name, len(lines))


if __name__ == "__main__":
    main()

"""Fakes for the world map's browser checks: one world feed (JSON lines).

The feed: players about Lumbridge walking, talking and fighting, NPCs with portraits (by the spawn indices of a bake of
the Coleslaw conf), a lone ground item and a pile, live scenery (a fire lit and burnt out south-west of the square and another in
the wilderness, and the baked doorframe north-east of the square closed and opened again, as the world feed's objects
and walls classes carry them), the watch's details (inventory and bank) sent a while after they are
asked for, and values that change width as they go (hits, combat, counts). The logins are the website's own (the web
module's E2eHost).

A crowd and a chat rate load the feed as a full stress world does: --crowd <n> players walking about Lumbridge (or
about the tiles --crowd-at <x>,<z>[;<x>,<z>…] names, the crowd shared out among them in turn, each in its own colours),
and --chat <lines/s> lines of every kind among them, each public line over its speaker's head as well.

A player logs out and in again as a check asks: POST /fake/away/<key> takes it out of the feed, DELETE puts it back.

usage: python3 -I fakes.py <feedPort> <world> <realm> <tickMs> [--crowd <n>] [--crowd-at <x>,<z>[;<x>,<z>…]]
       [--chat <lines/s>]
"""
import json
import os
import random
import secrets
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

feed_port, world, realm, tick_ms = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3], int(sys.argv[4])


def flag(name, default):
    return int(sys.argv[sys.argv.index(name) + 1]) if name in sys.argv else default


CROWD = flag("--crowd", 0)
CROWD_AT = [tuple(int(v) for v in at.split(",")) for at in sys.argv[sys.argv.index("--crowd-at") + 1].split(";")] \
    if "--crowd-at" in sys.argv else [(125, 645)]
CHAT_RATE = flag("--chat", 0)
COLUMNS = ["key", "id", "x", "z", "name", "dir", "inCombat", "hp", "maxHp", "combatLvl", "appearance", "skulled",
           "dmg", "dmgTick", "msg", "msgTick", "bubble", "bubbleTick", "flags", "group|amount", "noted", "worn"]
FLAGS = {"wilderness": 1, "optedOut": 2, "hiddenStaff": 4, "dialogue": 8, "named": 16, "publicItem": 32}
LOOK = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0"
LOOK2 = "1,2,3,0,0,0,0,0,0,0,0,0|5,3,9,1"
# key, name, x, z, look, worn
PLAYERS = [
    [0, "Owner", 122, 648, LOOK, "0:5:1,3:1277:1,4:117:1"],
    [1, "Near", 126, 650, LOOK2, None],
    [2, "Far", 160, 660, LOOK2, None],
    [3, "Bystander", 128, 646, LOOK, "3:1289:1"],
    [4, "Second", 119, 652, LOOK2, None],
]
# The crowd: keys from 100, about Lumbridge's square, each a step a tick in a random direction.
CROWD_KEY = 100
for c in range(CROWD):
    at = CROWD_AT[c % len(CROWD_AT)]
    n = c // len(CROWD_AT)
    PLAYERS.append([CROWD_KEY + c, f"Crowd{c}", at[0] - 15 + n % 30, at[1] - 15 + (n // 30) % 30,
                    f"1,2,3,0,0,0,0,0,0,0,0,0|{c % 10},{c * 3 % 15},{c * 7 % 15},{c % 5}", None])
WORDS = ("selling lobbies buying rune ess anyone up for barrows trade me nice weather lol gz on 99 where is the "
         "bank wc lvls free stuff pls follow me to varrock ty").split()
KINDS = ("public", "public", "public", "global", "private", "clan")
# key (the spawn's index, as the bake numbers them), id, name, x, z, combat; the first fights on and off
NPCS = [
    [1361, 11, "Man", 124, 644, 2],
    [1355, 23, "Giant Spider", 118, 642, 27],
    [1365, 11, "Man", 126, 655, 2],
    [3641, 799, "Ironman", 119, 650, 3],
    # A row of sprites and texts of every size, for the card to stay one width across: tiny, huge, a long examine, a
    # long name.
    [365, 29, "Rat", 118, 639, 2],
    [329, 3, "Chicken", 116, 639, 3],
    [2822, 477, "King Black Dragon", 120, 639, 276],
    [102, 61, "Giant", 124, 639, 37],
    [2090, 700, "Al Shabim", 128, 639, 0],
    [2696, 361, "The Fire warrior of lesarkus", 134, 639, 69],
]
# key, item id, x, z, amount; keys 1-3 share a tile, a pile
GROUND = [
    [0, 10, 127, 652, 25],
    [1, 20, 121, 646, 1],
    [2, 10, 121, 646, 1234],
    [3, 526, 121, 646, 1],
]
LINES = [
    ("public", "Near", 1, None, "hello Owner"),
    ("public", "Far", 2, None, "selling lobbies 123 gp"),
    ("public", "Owner", 0, None, "hi there"),
    ("global", "Far", 2, None, "anyone up for barrows?"),
    ("private", "Far", 2, "Near", "psst, over here"),
    ("public", "Bystander", 3, None, "nice weather"),
    ("clan", "Far", 2, "Lobsters", "clan meeting at 8"),
    ("private", "Near", 1, "Owner", "you there?"),
]
HEARD = {"public": [0, 1, 3, 4], "global": [0, 1, 2, 3, 4], "private": [0, 1], "clan": [2]}
INV = {k: [[10, 1000 + 17 * k, 0], [1277, 1, 2 if k % 2 == 0 else 0], [373, 1, 0], [373, 1, 0], [546, 30, 1],
           [33, 120, 0], [197, 1, 0]] for k in range(8)}
BANK = {k: [[10, 250000 + k, 0], [117, 3, 0], [546, 1200, 0], [1289, 1, 0], [373, 85, 0], [33, 5000, 0],
            [638, 14, 0], [42, 900, 0], [526, 2, 0], [207, 31, 0]] + [[i, i % 7 + 1, 0] for i in range(300, 340)]
        for k in range(8)}
# How long the watch's details take, as a busy feed's do; FAKES_DETAILS_DELAY_S=0 answers a watch at once, between
# ticks, as a feed keeping every player's ready does.
DETAILS_DELAY_S = float(os.environ.get("FAKES_DETAILS_DELAY_S", "0.6"))
readers = {}
lock = threading.Lock()
# The players logged out (POST /fake/away/<key>): left out of every reader's ticks until put back.
AWAY = set()


def crowd_line(rng):
    """A line of a crowd's kind, of one to twenty words: some long enough to wrap in the chat box."""
    return " ".join(rng.choice(WORDS) for _ in range(rng.randint(1, 20)))


def player_row(p, step):
    key, name, x, z, look, worn = p
    fighting = key == 3 and step % 10 < 5
    hp = 10 if key != 3 else 10 - (step % 10)
    return [key, 0, x, z, name, 4, 1 if fighting else None, hp, 10 if key != 3 else 10, 3 + key * 31, look, None,
            None, None, None, None, None, None, None, 10, None, worn]


def npc_row(n, step):
    key, nid, name, x, z, lvl = n
    first = key == NPCS[0][0]
    fighting = first and step % 8 < 4
    hp = 7 if not first else 7 - (step % 8)
    return [key, nid, x, z, name, 2, 1 if fighting else None, hp, 7, lvl, None, None, None, None, None, None, None,
            None, None]


def item_row(g):
    key, iid, x, z, amount = g
    return [key, iid, x, z, None, None, None, None, None, None, None, None, None, None, None, None, None, None, 32,
            amount]


# The live scenery's cycle, in ticks: a fire burns for the first half of it, and the door stands closed for its
# second half. Fires are id 97 (one in the wilderness, which the public is not sent); the door's edge, a diagonal one
# no other check uses, holds the bake's doorframe (1, standing open) and goes to a closed door (2) and back.
SCENERY_TICKS = 12
FIRE = (97, "fire")
FIRES = [(110, 660, False), (221, 301, True)]
DOOR_EDGE = (132, 641, 2)
DOOR = (2, "Door")


def object_key(x, z, d):
    """BotLiveEncoder.objectKey: the feed's key of a scenery or boundary row."""
    return ((x & 0x1FFF) << 16) | ((z & 0x1FFF) << 3) | (d & 7)


def scenery_row(iid, name, x, z, d, wild):
    return [object_key(x, z, d), iid, x, z, name, d] + ([None] * 12 + [1] if wild else [])


def fires_row():
    return [scenery_row(FIRE[0], FIRE[1], x, z, 0, wild) for x, z, wild in FIRES]


def door_row():
    x, z, d = DOOR_EDGE
    return scenery_row(DOOR[0], DOOR[1], x, z, d, False)


def scenery_at(step):
    """The rows standing at `step` of the cycle: the fires in its first half, the closed door in its second."""
    lit = step % SCENERY_TICKS < SCENERY_TICKS // 2
    return (fires_row() if lit else []), ([] if lit else [door_row()])


def details(keys):
    return [{"key": k, "name": PLAYERS[k][1], "inv": INV[k], "bank": BANK[k]} for k in sorted(keys)
            if k < 5]


class Feed(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_POST(self):
        self.away(True)

    def do_DELETE(self):
        self.away(False)

    def away(self, out):
        key = self.path.removeprefix("/fake/away/")
        if key == self.path or not key.isdigit():
            self.send_error(404)
            return
        with lock:
            (AWAY.add if out else AWAY.discard)(int(key))
        self.send_response(204)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_PUT(self):
        if self.path != "/v1/feed/watch":
            self.send_error(404)
            return
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0))) or b"{}")
        with lock:
            r = readers.get(body.get("reader"))
            if r is None:
                code = 404
            else:
                r["want"] = set(body.get("players", []))
                r["asked"] = time.time()
                code = 204
        self.send_response(code)
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_GET(self):
        if not self.path.startswith("/v1/feed"):
            self.send_error(404)
            return
        rid = secrets.token_hex(16)
        me = {"want": set(), "sent": set(), "asked": 0, "away": set()}
        with lock:
            readers[rid] = me
        self.send_response(200)
        self.send_header("Content-Type", "application/x-ndjson")
        self.send_header("Feed-Reader", rid)
        self.send_header("Connection", "close")
        self.end_headers()
        tick = int(time.time() * 1000 // tick_ms)

        def send(e, d):
            self.wfile.write((json.dumps({"e": e, "d": d}) + "\n").encode())
            self.wfile.flush()

        try:
            send("hello", {"world": world, "realm": realm, "name": str(world), "interval": 1, "tickMs": tick_ms,
                           "columns": COLUMNS, "flags": FLAGS})
            objects, walls = scenery_at(0)
            with lock:
                me["away"] = set(AWAY)
            send("tick", {"tick": tick, "full": True,
                          "players": {"u": [player_row(p, 0) for p in PLAYERS if p[0] not in me["away"]]},
                          "npcs": {"u": [npc_row(n, 0) for n in NPCS]}, "ground": {"u": [item_row(g) for g in GROUND]},
                          "objects": {"u": objects}, "walls": {"u": walls}})
            step = 0
            n = 0
            rng = random.Random(world)
            owed = 0.0
            next_tick = time.time() + tick_ms / 1000
            while True:
                if DETAILS_DELAY_S == 0:
                    time.sleep(0.002)
                    with lock:
                        new = me["want"] - me["sent"]
                        me["sent"] = set(me["want"])
                    if new:
                        send("details", {"tick": tick, "players": details(new)})
                    if time.time() < next_tick:
                        continue
                else:
                    time.sleep(max(0.0, next_tick - time.time()))
                next_tick += tick_ms / 1000
                tick += 1
                step += 1
                d = {"tick": tick, "ticks": [[tick, 2000 + (tick % 7) * 900, 0, 1200 + (tick % 5) * 300, 5]]}
                # Owner paces two tiles east and back; Near walks a longer line.
                PLAYERS[0][2] = 122 + (step // 3) % 2
                PLAYERS[1][2] = 126 + (step // 2) % 4
                # Changes as the feed sends them: [key, column, value] (COLUMNS' order).
                b = player_row(PLAYERS[3], step)
                c = npc_row(NPCS[0], step)
                d["players"] = {"p": [[0, 2, PLAYERS[0][2]], [1, 2, PLAYERS[1][2]], [3, 6, b[6]], [3, 7, b[7]]]}
                d["npcs"] = {"p": [[c[0], 6, c[6]], [c[0], 7, c[7]]]}
                if step % (SCENERY_TICKS // 2) == 0:
                    objects, walls = scenery_at(step)
                    gone_objects = [r[0] for r in fires_row()] if not objects else []
                    gone_walls = [door_row()[0]] if not walls else []
                    d["objects"] = {"u": objects} if objects else {"r": gone_objects}
                    d["walls"] = {"u": walls} if walls else {"r": gone_walls}
                if tick % 2 == 0:
                    k, f, i, t, m = LINES[n % len(LINES)]
                    n += 1
                    line = {"k": k, "f": f, "i": i, "m": m, "h": HEARD[k]}
                    if t:
                        line["t"] = t
                    d["chat"] = [line]
                crowd = PLAYERS[5:]
                for c in crowd:
                    at = CROWD_AT[(c[0] - CROWD_KEY) % len(CROWD_AT)]
                    c[2] = min(at[0] + 15, max(at[0] - 25, c[2] + rng.choice((-1, 0, 1))))
                    c[3] = min(at[1] + 20, max(at[1] - 20, c[3] + rng.choice((-1, 0, 1))))
                    d["players"]["p"] += [[c[0], 2, c[2]], [c[0], 3, c[3]]]
                owed += CHAT_RATE * tick_ms / 1000
                while crowd and owed >= 1:
                    owed -= 1
                    c = rng.choice(crowd)
                    k = rng.choice(KINDS)
                    m = crowd_line(rng)
                    line = {"k": k, "f": c[1], "i": c[0], "m": m, "h": [c[0]]}
                    if k == "private":
                        line["t"] = rng.choice(crowd)[1]
                    elif k == "clan":
                        line["t"] = "Lobsters"
                    d.setdefault("chat", []).append(line)
                    if k == "public":
                        d["players"]["p"] += [[c[0], 14, m], [c[0], 15, tick]]
                with lock:
                    away = set(AWAY)
                left, back = away - me["away"], me["away"] - away
                me["away"] = away
                d["players"]["p"] = [c for c in d["players"]["p"] if c[0] not in away]
                if left:
                    d["players"]["r"] = sorted(left)
                if back:
                    d["players"]["u"] = [player_row(p, step) for p in PLAYERS if p[0] in back]
                send("tick", d)
                with lock:
                    due = time.time() - me["asked"] >= DETAILS_DELAY_S
                    new = me["want"] - me["sent"] if due else set()
                    if due:
                        me["sent"] = set(me["want"])
                if new:
                    send("details", {"tick": tick, "players": details(new)})
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            with lock:
                readers.pop(rid, None)

    def log_message(self, *a):
        pass


ThreadingHTTPServer(("127.0.0.1", feed_port), Feed).serve_forever()

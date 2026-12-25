#!/usr/bin/env python3
"""Writes seeds/server_public/, seeds/server_internal/ and rust/daemon/fuzz/seeds/world_packets/ from the Java-written
vectors of rust/ (README.md). A seed of an umbrella is its input: its first byte the target's place in the umbrella
(src/targets/mod.rs), the rest the target's. The vectors are synthetic: no recording's bytes, so no player's chat or
name, are among them.

    python3 -I rust/server/fuzz/seeds.py
"""

import gzip
import hashlib
import json
import os
import shutil
import struct
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
RUST = os.path.dirname(os.path.dirname(HERE))
REPO = os.path.dirname(RUST)

PUBLIC = ["client_decoders", "login_requests", "websocket", "proxy_header", "bot_link", "map_frames", "map_token"]
INTERNAL = ["engine_link", "hosted_memory", "world_wire", "map_json", "social_wire", "importer", "admin_json",
            "admin_http", "data_files", "java_regex"]
FAMILIES = ["CUSTOM", "R38", "R69", "R115", "R140", "R177", "R196", "R198", "R199", "R201", "R202", "R203", "R235"]

seeds = {}


def add(target, body):
    seeds.setdefault(target, []).append(bytes(list(body)))


def unhex(s):
    return b"" if s in ("-", "\"\"") else bytes.fromhex(s)


def lines(path, opener=open):
    with opener(path, "rt", encoding="utf-8") as f:
        return f.read().splitlines()


def client_decoders():
    for i, fam in enumerate(FAMILIES):
        seen = set()
        for line in lines(os.path.join(RUST, f"server/tests/vectors/protocol/inbound-{fam}.tsv.gz"), gzip.open):
            op, flags, length, payload, result = line.split("\t")[:5]
            payload = unhex(payload)
            klass = (int(op), result.split("(")[0].split(":")[0])
            if klass in seen or len(seen) >= 24:
                continue
            seen.add(klass)
            add("client_decoders", [i, int(flags), int(op), 1 if int(length) == len(payload) + 1 else 0] + list(payload))
    hosted = len(FAMILIES)
    seen = set()
    for line in lines(os.path.join(RUST, "server/tests/vectors/hosted/commands.txt.gz"), gzip.open):
        f = line.split("\t")
        if f[0] != "decode" or f[1] in seen or len(seen) >= 24:
            continue
        seen.add(f[1])
        add("client_decoders", [hosted, int(f[2]) & 31, int(f[1]) & 0xFF, 0] + list(unhex(f[3])))


def login_requests():
    picked = {}
    for line in lines(os.path.join(RUST, "server/tests/vectors/login_requests.txt")):
        if " => " not in line:
            continue
        f, result = line.split(" => ")[0].split(" "), line.split(" => ")[1]
        klass = (f[0], "none" if result == "~" else "throws" if result == "throws" else "read")
        if f[0] not in ("login", "authreg", "recovery", "register") or picked.get(klass, 0) >= 12:
            continue
        picked[klass] = picked.get(klass, 0) + 1
        if f[0] == "login":
            add("login_requests", [0, 0] + list(unhex(f[2])))
        elif f[0] == "register":
            add("login_requests", [1, 0] + list(unhex(f[2])))
        elif f[0] == "authreg":
            add("login_requests", [2, 0] + list(struct.pack(">Hi", int(f[1]) & 0xFFFF, int(f[2]))) + list(unhex(f[4])))
        else:
            add("login_requests", [3, 0] + list(struct.pack(">i", int(f[1]))) + list(unhex(f[2])))


def ws_frame(opcode, payload, mask=b"\x01\x02\x03\x04", fin=True):
    head = bytes([(0x80 if fin else 0) | opcode])
    n = len(payload)
    if n < 126:
        head += bytes([0x80 | n])
    elif n < 65536:
        head += bytes([0x80 | 126]) + struct.pack(">H", n)
    else:
        head += bytes([0x80 | 127]) + struct.pack(">Q", n)
    return head + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(payload))


def deflated(b):
    c = zlib.compressobj(6, zlib.DEFLATED, -15)
    return (c.compress(b) + c.flush(zlib.Z_SYNC_FLUSH))[:-4]


def websocket():
    game = bytes([0, 3, 0, 1, 2]) * 3
    frames = [
        ws_frame(2, game),
        ws_frame(2, game[:4], fin=False) + ws_frame(0, game[4:]),
        ws_frame(9, b"ping") + ws_frame(2, game),
        ws_frame(1, b"hello"),
        ws_frame(8, struct.pack(">H", 1000) + b"bye"),
        ws_frame(2, b"x" * 300),
        ws_frame(10, b""),
    ]
    for how in (0, 4):
        for mode in (0, 2, 6):
            for i, fr in enumerate(frames):
                add("websocket", [mode, how | (8 if i % 2 else 0), i] + list(fr))
    # permessage-deflate: RSV1 set and the payload deflated.
    z = deflated(game)
    for how in (1, 3, 5):
        add("websocket", [2, how, 0] + list(bytes([0xC2, 0x80 | len(z)]) + b"\0\0\0\0" + z))
    for line in lines(os.path.join(RUST, "net/tests/vectors/upgrades.txt"))[:40]:
        f = line.split("\t")
        if f[0] == "upgrade" and len(f) > 7:
            add("websocket", [int(f[4]) & 15, 0x80, 0] + list(unhex(f[7])))


def proxy_header():
    for line in lines(os.path.join(RUST, "net/tests/vectors/proxy.txt")):
        f = line.split("\t")
        if f[0] == "proxy" and len(f) > 1:
            add("proxy_header", [0] + list(unhex(f[1])))
            if len(f) > 2 and f[2] == "proxied":
                add("proxy_header", [7] + list(unhex(f[1]) + b"\x00\x0dGET /"))


def uv(v):
    out = bytearray()
    while True:
        b = v & 0x7F
        v >>= 7
        if v:
            out.append(b | 0x80)
        else:
            out.append(b)
            return bytes(out)


def control(kind, body=b""):
    return uv(kind * 2 + 1) + uv(len(body)) + body


def data(channel, body):
    return uv(channel * 2) + uv(len(body)) + body


def bot_link():
    open_ = control(2, uv(1) + uv(1) + uv(10009) + uv(5) + b"alice" + struct.pack(">q", 7) + uv(0))
    add("bot_link", [0, 255] + list(control(7, uv(42)) + control(6, uv(1) + uv(1)) + control(8, uv(0))))
    add("bot_link", [0, 255] + list(open_ + data(1, bytes([0, 3, 0, 0, 0])) + control(4, uv(1))))
    add("bot_link", [0, 3] + list(open_ + control(9, uv(3) + uv(2) + b"no")))
    add("bot_link", [1, 255] + list(b"FRBT\x02" + control(0, uv(4) + b"fuzz" + uv(20) + b"Abcdefghij0123456789")))
    add("bot_link", [2, 255] + list(control(7, uv(1))))
    add("bot_link", [4, 255] + list(open_ + control(4, uv(9))))


def map_frames():
    add("map_frames", [0, 1, 0])
    add("map_frames", [0, 5, 0, 1, 2, 3, 4, 0, 2, 9, 9])
    add("map_frames", [0, 3, 235, 0, 7])


def map_token():
    for line in lines(os.path.join(RUST, "map/tests/vectors/token-vectors.txt")):
        f = line.split("\t")
        if f[0] == "verify":
            add("map_token", f[1].encode())


def engine_link():
    vectors = {}
    for line in lines(os.path.join(REPO, "server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt")):
        if line.startswith("#") or "\t" not in line:
            continue
        name, h = line.split("\t", 1)
        vectors[name] = unhex(h)
    for name in ("open", "interests", "commands", "take", "every-command", "close", "memory", "status",
                 "memory-answer"):
        if name in vectors:
            add("engine_link", [2, 0] + list(vectors[name]))
            add("engine_link", [10, 3] + list(vectors[name]))
            add("engine_link", [2 | 4, 0] + list(vectors.get("hello", b"")) + list(vectors[name]))


def hosted_memory():
    add("hosted_memory", [0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 7])
    add("hosted_memory", [1] + list(struct.pack(">q", 3)) + list(b"memory"))
    msg = struct.pack(">IBB", 1, 0, 0) + struct.pack(">H", 5) + b"hello" + struct.pack(">H", 3) + b"Bob"
    add("hosted_memory", [2] + list(struct.pack(">HB", len(msg) + 3, 1) + msg))
    add("hosted_memory", [3] + list(b"x" * 5000))


def world_wire():
    stream, n = [], 0
    for line in lines(os.path.join(RUST, "map/tests/vectors/world-wire.txt")):
        head = line.split(" ")
        if head[0] == "stream" and stream:
            add("world_wire", b"".join(stream))
            stream, n = [], n + 1
            if n >= 60:
                return
        elif head[0] == "=":
            b = unhex(head[1])
            stream.append(struct.pack(">H", len(b)) + b)
        elif head[0] == "raw":
            b = unhex(head[1])
            stream.append(struct.pack(">H", len(b)) + b)


def map_json():
    for line in lines(os.path.join(RUST, "map/tests/vectors/json-vectors.txt")):
        f = line.split("\t")
        if f[0] == "read" and "\\" not in f[1]:
            add("map_json", f[1].encode())


def social_wire():
    kinds = ["clan", "invite", "note", "staff", "presence", "account", "mapyield", "mapsession", "noticeto", "notice",
             "auction"]
    for line in lines(os.path.join(RUST, "backbone/tests/wire/vectors.tsv")):
        f = line.split("\t")
        if f[0] in ("vector", "decode", "refused") and f[1] in kinds:
            add("social_wire", [kinds.index(f[1])] + list(unhex(f[3])))
            if f[1] == "notice":
                add("social_wire", [kinds.index("noticeto")] + list(unhex(f[3])))


def zip_of(entries):
    out, central = bytearray(), bytearray()
    for name, body in entries:
        crc = zlib.crc32(body)
        n = name.encode()
        local = struct.pack("<IHHHHHIIIHH", 0x04034B50, 20, 0, 0, 0, 0, crc, len(body), len(body), len(n), 0)
        central += struct.pack("<IHHHHHHIIIHHHHHII", 0x02014B50, 20, 20, 0, 0, 0, 0, crc, len(body), len(body),
                               len(n), 0, 0, 0, 0, 0, len(out)) + n
        out += local + n + body
    end = struct.pack("<IHHHHIIH", 0x06054B50, 0, 0, len(entries), len(entries), len(central), len(out), 0)
    return bytes(out + central + end)


def importer():
    add("importer", [0] + list(zip_of([("data.zip.gpg", b"\x90\x0d\x03\x00\x08\x01" + b"\x00" * 16)])))
    add("importer", [0] + list(zip_of([("metadata.txt", b"a=1\n")])))
    inv = bytes([0, 1, 0, 0, 0xFF, 0, 10, 0, 0, 0, 0, 5])
    add("importer", [len(inv) << 1 | 1] + list(inv + bytes([0, 0, 2, 0xFF])))


def admin_json():
    for s in ['{"user":"alice","id":7,"realm":"r","limit":10,"after":null}', '[1,2.5,-3e9,"x\\u00e9",true,false]',
              '{"a":{"b":[{"c":"d"}]}}', '"\\ud83d\\ude00"', '9223372036854775808']:
        add("admin_json", s.encode())


def admin_http():
    for r in [b"GET /v1/users?limit=5 HTTP/1.1\r\nHost: x\r\n\r\n",
              b"POST /v1/users HTTP/1.1\r\nContent-Length: 13\r\n\r\n{\"user\":\"a\"}\n",
              b"POST /v1/import HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n",
              b"GET / HTTP/1.1\r\nConnection: keep-alive\r\n\r\nGET /2 HTTP/1.1\r\n\r\n"]:
        add("admin_http", r)


def data_files():
    add("data_files", [0] + list(b"a=1\nb : two\\\n  three\n#c\n!d\n\\u0041=x\n"))
    add("data_files", [1] + list(b'<?xml version="1.0"?><list><item id="1" name="x">t<![CDATA[y]]></item><!-- c --></list>'))
    add("data_files", [2] + list(b'{"items":[{"id":1,"name":"Bronze"}],"n":2147483648,"b":true,"s":"x"}'))
    add("data_files", [3] + list(gzip.compress(b"hello gzip " * 20)))
    add("data_files", [4 + 16] + list(bytes.fromhex("425a68393141592653594eece836000001018000400220002100828259bb98b6c4")))
    add("data_files", [5] + list(zlib.compress(b"inflate me " * 30)[2:-4]))
    add("data_files", [6] + list(zip_of([("a.txt", b"one"), ("b/c.dat", b"\x00\x01")])))
    stored = b"\x00\x01" + b"\x00" * 8 + b"payload"
    add("data_files", [7] + list(struct.pack(">I", len(stored))[1:] * 2 + stored))
    add("data_files", [8] + list(b"server_name: Fuzz\nworld_number: 1\nmax_players: 20\nserver_port: 43594\n"))


def java_regex():
    for p, t in [("@...@|~...~", "@ran@hello ~123~"), ("(?<![0-9]|[0-9]\\.)(?:\\d{1,3}\\.){3}\\d{1,3}", "ip 1.2.3.4"),
                 ("[^=,\\da-zA-Z\\s]|(?<!,)\\s", "a, b c=d"), ("(a+)+b", "aaaaaaaaaaaaaaaac"), ("x*", "yyy"),
                 ("(?i)caf\\u00e9", "CAF\u00c9"), ("\\p{Alpha}+(?=\\d)", "abc1")]:
        add("java_regex", p.encode() + b"\xff" + t.encode())


def world_packets():
    """rust/daemon/fuzz's target: per family, the packets its decoder reads into a record, a few to a seed with ticks between,
    the players given coins and a bronze dagger first."""
    out = os.path.join(RUST, "daemon", "fuzz", "seeds", "world_packets")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    count = 0
    for i, fam in enumerate(FAMILIES):
        frames = []
        seen = set()
        for line in lines(os.path.join(RUST, f"server/tests/vectors/protocol/inbound-{fam}.tsv.gz"), gzip.open):
            op, flags, length, payload, result = line.split("\t")[:5]
            payload = unhex(payload)
            if result == "null" or result.startswith("!") or len(payload) > 255 or int(op) in seen:
                continue
            seen.add(int(op))
            frames.append((int(op), payload))
        for n in range(0, len(frames), 6):
            b = [i % 3, i, i, n // 6 % 4, 2, 0, 10, 99, 2, 0, 62, 0, 0x82, 0, 10, 99, 1]
            for j, (op, payload) in enumerate(frames[n:n + 6]):
                b += [0 if j % 2 == 0 else 0x80, op, len(payload)] + list(payload)
                if j % 2 == 1:
                    b.append(1)
            b = bytes(b)
            with open(os.path.join(out, hashlib.sha1(b).hexdigest()[:16]), "wb") as f:
                f.write(b)
            count += 1
    print(f"world_packets: {count}")


def write():
    for umbrella, names in (("server_public", PUBLIC), ("server_internal", INTERNAL)):
        out = os.path.join(HERE, "seeds", umbrella)
        shutil.rmtree(out, ignore_errors=True)
        os.makedirs(out)
        for i, name in enumerate(names):
            got = seeds.get(name, [])
            if not got:
                sys.exit(f"no seeds for {name}")
            for body in got:
                b = bytes([i]) + body
                with open(os.path.join(out, f"{name}-{hashlib.sha1(b).hexdigest()[:16]}"), "wb") as f:
                    f.write(b)
            print(f"{umbrella}/{name}: {len(got)}")


for make in (client_decoders, login_requests, websocket, proxy_header, bot_link, map_frames, map_token, engine_link,
             hosted_memory, world_wire, map_json, social_wire, importer, admin_json, admin_http, data_files,
             java_regex):
    make()
write()
world_packets()

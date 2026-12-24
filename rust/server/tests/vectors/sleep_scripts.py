#!/usr/bin/env python3
"""Writes the sleep scripts SleepVectors.java and tests/sleep.rs run: `sleep_scripts.py <directory>` writes
sleep-pure.script, sleep-unpainted.script, sleep-prerendered.script and sleep-generated.script there, the same
each time."""

import random
import sys

CUSTOM = 10009
VERSIONS = [CUSTOM, 235, 233, 203, 202, 201, 199, 198, 196, 177, 140, 115, 69, 38]
WORDS = ["a", "sleep", "Hello", "ZZZZZZZZZZZZ", "straße", "ǆemal", "naïve", "ab cd", "x" * 30, "", "İstanbul", "ﬁsh"]


def hx(text):
    data = text.encode("utf-8") if isinstance(text, str) else text
    return data.hex() if data else "-"


def pure(r):
    out = ["world uranium.conf"]
    for seed in range(60):
        out.append(f"seed {r.randrange(-2**63, 2**63)}")
        for _ in range(6):
            owner = r.choice([0, 1, 500, 501, -1, r.randrange(-2**63, 2**63)])
            out.append(f"index {owner} {r.choice([1, 2, 3, 7, 100, 6561, 65536, 2**31 - 2])} {r.randrange(1, 12)}")
            out.append(f"draw {owner} {hx(r.choice(WORDS))} {r.choice([1, 1, 2, 3, 16, 0])}")
            out.append(f"letter {r.choice(['plain', 'noisy'])} {owner} {hx(r.choice(WORDS))} {r.randrange(0, 4)} "
                       f"{r.randrange(0, 3)}")
        out.append(f"sizes {r.choice([0, 1, 2, 5, 40])}")
        out.append("rng")
    for seed in range(1400):
        out.append(f"encode {r.randrange(-2**40, 2**40)} {seed % 7}")
    for _ in range(1500):
        kind = r.randrange(6)
        row0 = []
        while sum(row0) < 255:
            row0.append(min(r.choice([0, 1, 2, 5, 30, 200, 255]), 255 - sum(row0)) if kind != 1 else r.randrange(256))
        rows = []
        for _ in range(39):
            if r.randrange(3) == 0:
                rows.append([255])
                continue
            row, x = [], 0
            while x < 255:
                run = min(r.choice([0, 1, 3, 17, 100, 254]), 255 - x) if kind != 2 else r.randrange(256)
                row.append(run)
                x += run + 1
            rows.append(row)
        data = bytes(row0 + [b for row in rows for b in row])
        if kind == 3:
            data = data[: r.randrange(len(data) + 1)]
        if kind == 4:
            data = bytes(r.randrange(256) for _ in range(r.randrange(0, 400)))
        if kind == 5:
            data += bytes(r.randrange(256) for _ in range(r.randrange(0, 5)))
        out.append(f"decode {hx(data)}")
    out.append("rle 0 0 0 0")
    for i in range(1200):
        w = r.choice([1, 2, 100, 253, 254, 255, 256, 259, 260, r.randrange(1, 261)])
        h = r.choice([1, 2, 39, 40, 41, 45, r.randrange(1, 46)])
        out.append(f"rle {w} {h} {r.randrange(-2**40, 2**40)} {i % 4}")
    lists = [b"", b"\n", b"abc", b"abc\n", b"abc\r\n", b"abc\n\n", b"abc\r", b"abc\r\r\n", b"\r\nabc", b"abc\nABC\n",
             b"Abc\ndef\nabC", b"ab\n", b"abcdefghijklm\n", b"abcdefghijkl\n", b"abc def\n", b" \n", b"\t\n",
             b"abc\n\x01\x7f\x1fq\n", "abc\nstraße\n".encode(), b"abc\n\xff\xfe\n", b"abc\n\xc0\x80\n",
             b"abc\n\xed\xa0\x80\n", b"abc\n" + b"q" * 39 + b"\n", b"abc\n" + b"q" * 40 + b"\n",
             b"abc\n" + b"q" * 41 + b"\n", ("abc\n" + "é" * 45 + "\n").encode(), ("abc\n" + "q" * 38 + "😀😀\n").encode(),
             "abc\n\u3000\n".encode(), "abc\n\u00a0\n".encode(), "abc\n\u2028\n".encode(), b"abc\x00\n",
             b"abc\n" * 2, b"abcd\nefgh\r\nijkl\rmnop\n"]
    letters = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"
    for _ in range(500):
        lines = []
        for _ in range(r.randrange(1, 12)):
            n = r.choice([3, 4, 5, 8, 12, 12, 2, 13]) if r.randrange(12) == 0 else r.randrange(3, 13)
            word = "".join(r.choice(letters[:6] + letters[26:30]) if r.randrange(4) == 0 else r.choice(letters)
                           for _ in range(n))
            if r.randrange(40) == 0:
                word = r.choice(["", " ", "ab1", "a-b", "é" * 4, word + " ", "\t" + word])
            lines.append(word)
        lists.append(r.choice(["\n", "\n", "\r\n"]).join(lines).encode() + r.choice([b"", b"\n", b"\r\n"]))
    many = []
    for i in range(100_001):
        many.append("".join(chr(97 + (i // 26 ** k) % 26) for k in range(4)))
    lists.append("\n".join(many).encode())
    lists.append("\n".join(many[:100_000]).encode()[:60] + b"\n")
    for data in lists:
        out.append(f"list {hx(data)}")
    keys = {
        "sleepword_strategy": ["colourful", "plain", "noisy", "PLAIN", " Noisy ", "asleep", "x", "", "  ", "COLOURFUL"],
        "sleepword_authentic_strategy": ["asleep", "plain", "noisy", "NOISY", "colourful", "Colourful", "y", ""],
        "sleepword_words": ["words.txt", " /abs/words ", "", "a b"],
        "sleepword_check_generated": ["true", "false", "TRUE", " False ", "yes", "1", ""],
        "sleepword_cache": ["cache", " c/d ", ""],
        "sleepword_cache_variants": ["1", "64", "65", "0", "-1", "8", "x", "+3", " 7 ", "2147483648", ""],
        "sleepword_cache_files": ["1", "0", "-5", "100000", "nine", "12", ""],
        "sleepword_interval_ticks": ["0", "2", "-1", "50", "1.5", "0x10", ""],
        "unrelated": ["1"],
    }
    out.append("settings")
    for key, values in keys.items():
        for v in values:
            out.append(f"settings {key}={hx(v)}")
    for _ in range(600):
        chosen = r.sample(sorted(keys), r.randrange(1, 6))
        out.append("settings " + " ".join(f"{k}={hx(r.choice(keys[k][:4] if r.randrange(3) else keys[k]))}"
                                           for k in chosen))
    parts = ["sleep_", "sleep", "_", "foo", "bar", "!INCORRECT!", "!SUDDENLY-AWOKE!", "!ACCEPTANY!", ".png", ".jpg",
             "1", "x", "Z", "__", "word", "-null-", "é", "a b"]
    for _ in range(700):
        names = set()
        for _ in range(r.randrange(0, 7)):
            name = "".join(r.choice(parts) for _ in range(r.randrange(1, 6)))
            if r.randrange(25) == 0:
                name = r.choice(["a", "ab", "abc", "abcd", "sleep_", "_____", "sleep_a"])
            names.add(name)
        out.append(" ".join(["names", str(r.randrange(2))] + [hx(n) for n in sorted(names)]))
    return out


WRONG = ["wrong", "-null-", "-NULL-", " -null- ", "", "asleep", "ASLEEP", " asleep\t", "x" * 80, "-null", "né"]


def steps(r, out, players, queues, count):
    """`count` steps of sleepers' doings; `queues` is how many (prerendered, special) words a queue may hold."""
    for _ in range(count):
        k = r.choice(players)
        roll = r.randrange(100)
        if roll < 14:
            out.append(f"enter {k}")
        elif roll < 22:
            out.append(f"bed {k} {r.randrange(2)}")
        elif roll < 42:
            out.append(f"word {k} {hx(r.choice(WRONG))}")
        elif roll < 56:
            out.append(f"right {k} {r.choice([0, 0, 0, 1, 2, 3])}")
        elif roll < 80:
            out.append(f"tick {r.choice([1, 1, 1, 2, 3, 5, 9])}")
        elif roll < 83:
            out.append(f"wake {k} {r.randrange(2)} {r.randrange(2)}")
        elif roll < 85:
            out.append(f"resend {k}")
        elif roll < 87:
            out.append(f"logout {k}")
        elif roll < 90:
            out.append(f"fatigue {k} {r.choice([0, 1, 8399, 8400, 42000, 100000, 150000])}")
        elif roll < 92:
            out.append(f"tutorial {k} {r.choice([85, 85, 84, 86])}")
        elif roll < 93:
            out.append(f"tries {k} {r.choice([0, 2, 3, 5, 6, 40])}")
        elif roll < 94:
            out.append(f"removed {k} {r.randrange(2)}")
        elif roll < 95:
            out.append(f"seed {r.randrange(1000)}")
        elif queues is not None:
            pre, special = queues
            kinds = ["none", "empty"] + ["p"] * (2 if pre else 0) + ["s"] * (4 if special else 0)
            kind = r.choice(kinds)
            if kind == "p":
                out.append(f"queue {k} p {r.randrange(pre)}")
            elif kind == "s":
                out.append(f"queue {k} s {r.randrange(special)}")
            else:
                out.append(f"queue {k} {kind}")
        else:
            out.append("tick 1")


def add_players(r, out, versions):
    players = list(range(len(versions)))
    for k, version in enumerate(versions):
        out.append(f"player {k} {version} {r.choice([10, 10, 10, 0, 1, 2, 3, 4, 8])}")
        out.append(f"fatigue {k} {r.choice([0, 5000, 100000, 150000])}")
    return players


def unpainted(r):
    out = []
    worlds = [
        ("uranium.conf", [], []),
        ("uranium.conf", ["warn_excessive_captcha_failure=true"], ["sleepword_check_generated=true"]),
        ("uranium.conf", ["warn_excessive_captcha_failure=true"], ["sleepword_interval_ticks=0"]),
        ("uranium.conf", [], ["sleepword_interval_ticks=5", "sleepword_check_generated=true"]),
        ("rsccabbage.conf", [], []),
        ("rsccabbage.conf", ["want_openpk_points=true"], ["sleepword_check_generated=true"]),
        ("rsccabbage.conf", ["want_fatigue=true", "warn_excessive_captcha_failure=true"],
         ["sleepword_check_generated=true", "sleepword_interval_ticks=1"]),
        ("default.conf", ["warn_excessive_captcha_failure=true"], ["sleepword_check_generated=true"]),
        ("authentic-live.conf", [], ["sleepword_check_generated=true", "sleepword_interval_ticks=3"]),
        ("uranium.conf", ["game_tick=430", "warn_excessive_captcha_failure=true"], []),
    ]
    for i, (conf, overrides, keys) in enumerate(worlds * 2):
        out.append(" ".join(["world", conf] + overrides))
        for refused in (["sleepword_strategy=plain"], ["sleepword_authentic_strategy=noisy"], ["sleepword_cache=c"],
                        ["sleepword_cache_variants=0"]):
            if i == 0:
                out.append("sleep unpainted " + " ".join(f"{k}={hx(v)}" for k, v in (p.split("=") for p in refused)))
        out.append(" ".join(["sleep", "unpainted"] + [f"{k}={hx(v)}" for k, v in (p.split("=") for p in keys)]))
        versions = [CUSTOM, 235] + r.sample(VERSIONS, 6) if i % 2 else VERSIONS[:8]
        players = add_players(r, out, versions)
        steps(r, out, players, None, 420)
    return out


NAMES = ["sleep_alpha_1.png", "sleep_bravo_22.png", "sleep_!INCORRECT!_3.png", "sleep_charlie_x_y.png", "delta.png",
         "sleep_!SUDDENLY-AWOKE!_9.png", "sleep_Echo_0.png", "sleepyfoxtrot.gif", "sleep__5.png", "sleep_-null-_1.png"]
SPECIAL = ["sleep_!ACCEPTANY!_1.png", "sleep_golf_2.png", "sleep_hotel!ACCEPTANY!x_3.png", "india.png",
           "sleep_!INCORRECT!_7.png"]


def prerendered(r):
    out = []
    worlds = [
        ("uranium.conf", ["warn_excessive_captcha_failure=true"], 10, 5, [], None),
        ("uranium.conf", [], 3, 0, ["sleepword_check_generated=true"], None),
        ("uranium.conf", [], 1, 2, ["sleepword_interval_ticks=0"], None),
        ("rsccabbage.conf", [], 6, 5, [], None),
        ("uranium.conf", ["load_special_prerendered_sleepwords=false"], 4, 5, [], None),
        # No prerendered word: a custom client's unqueued word is painted, so only authentic clients sleep here.
        ("uranium.conf", ["warn_excessive_captcha_failure=true"], 0, 5, [], "authentic"),
        ("uranium.conf", ["load_prerendered_sleepwords=false"], 10, 5, ["sleepword_check_generated=true"], "authentic"),
        ("rsccabbage.conf", ["want_fatigue=true"], 0, 3, ["sleepword_interval_ticks=4"], "authentic"),
        ("uranium.conf", [], 0, 0, ["sleepword_check_generated=true"], "authentic"),
        ("uranium.conf", ["load_prerendered_sleepwords=false", "load_special_prerendered_sleepwords=false"], 5, 5, [],
         "authentic"),
    ]
    for i, (conf, overrides, pre, special, keys, only) in enumerate(worlds * 2):
        out.append(" ".join(["world", conf] + overrides))
        names = r.sample(NAMES, pre) + r.sample(SPECIAL, special)
        out.append(" ".join(["sleep", "captcha", str(pre), str(special)] + [hx(n) for n in names]
                            + [f"{k}={hx(v)}" for k, v in (p.split("=") for p in keys)]))
        authentic = [v for v in VERSIONS if v != CUSTOM]
        versions = r.sample(authentic, 8) if only else [CUSTOM, CUSTOM, 235] + r.sample(authentic, 5)
        players = add_players(r, out, versions)
        loaded_pre = 0 if "load_prerendered_sleepwords=false" in overrides else pre
        loaded_special = 0 if "load_special_prerendered_sleepwords=false" in overrides else special
        steps(r, out, players, (loaded_pre, loaded_special), 420)
    return out


def generated(r):
    out = []
    settings = [
        [],
        ["sleepword_strategy=plain"],
        ["sleepword_strategy=noisy"],
        ["sleepword_authentic_strategy=plain"],
        ["sleepword_authentic_strategy=noisy", "sleepword_strategy=plain"],
        ["sleepword_cache=kept"],
        ["sleepword_cache=kept", "sleepword_cache_variants=3", "sleepword_strategy=noisy",
         "sleepword_authentic_strategy=plain"],
        ["sleepword_words=mine.txt"],
        ["sleepword_words=mine.txt", "sleepword_strategy=noisy", "sleepword_authentic_strategy=noisy",
         "sleepword_check_generated=true"],
        ["sleepword_cache=kept", "sleepword_cache_variants=64", "sleepword_cache_files=2"],
    ]
    out.append("world uranium.conf")
    out.append("player 0 10009 10")
    out.append("player 1 235 10")
    out.append("player 2 10009 10")
    out.append("player 3 177 10")
    out.append("player 4 69 10")
    for keys in settings:
        out.append(" ".join(["sleep", "captcha", "0", "0"] + [f"{k}={hx(v)}" for k, v in (p.split("=") for p in keys)]))
        for _ in range(8):
            out.append(f"seed {r.randrange(-2**63, 2**63)}")
            for _ in range(12):
                out.append(f"gen {r.randrange(5)}")
    return out


def main():
    directory = sys.argv[1]
    for name, make in (("pure", pure), ("unpainted", unpainted), ("prerendered", prerendered),
                       ("generated", generated)):
        with open(f"{directory}/sleep-{name}.script", "w", encoding="utf-8") as f:
            f.write("\n".join(make(random.Random(f"sleep-{name}"))) + "\n")


if __name__ == "__main__":
    main()
